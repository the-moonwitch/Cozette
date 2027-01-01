//! `cozette build`: either a whole release or one font, described by flags or a recipe file.

use std::{fs, path::PathBuf};

use clap::{
    ArgGroup,
    builder::{PossibleValuesParser, TypedValueParser},
};
use cozette_core::{Format, GlyphSet, PsfSubset, Recipe};

use crate::{output::save, release};

#[derive(clap::Args)]
#[command(group(ArgGroup::new("what").required(true).args(["all", "recipe", "format"])))]
pub struct Args {
    /// Build every file of a release.
    #[arg(long)]
    all: bool,
    /// Build the font described in a recipe, a JSON file with the same options as below.
    #[arg(long, value_name = "FILE")]
    recipe: Option<PathBuf>,
    /// Where to save the font, or the folder for `--all`. If you leave it out, that's the font's
    /// usual file name or `dist`.
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,
    #[command(flatten)]
    flags: Flags,
}

/// A recipe, spelled out as flags.
#[derive(clap::Args)]
#[command(
    next_help_heading = "Recipe",
    group(
        ArgGroup::new("details")
            .multiple(true)
            .args([
                "family", "bold", "scale", "alternates", "ligatures", "ranges", "no_emoji",
                "no_icons",
            ])
            .conflicts_with_all(["all", "recipe"])
    )
)]
struct Flags {
    /// Build one font.
    #[arg(long, value_parser = formats())]
    format: Option<Format>,
    /// What the font is called in font menus.
    #[arg(long, allow_hyphen_values = true)]
    family: Option<String>,
    /// Make every stroke a pixel thicker. Not for psf, and ttc always has both weights.
    #[arg(long)]
    bold: bool,
    /// Draw every pixel as a block of N by N, for high resolution screens. Goes up to 9, and only
    /// works for otb, bdf, psf and flf. Above 2, psf needs Linux 6.3 and kbd 2.6 or newer. At even
    /// scales, flf works in terminal fonts without octants.
    #[arg(long, value_name = "N", default_value_t = 1)]
    scale: u32,
    /// Take glyphs from a folder in `variants`. Can be repeated.
    #[arg(long = "alternate", value_name = "NAME")]
    alternates: Vec<String>,
    /// Draw `->`, `=>`, `!=`, `<=` and `>=` as one shape. Not for bdf, psf and flf.
    #[arg(long)]
    ligatures: bool,
    /// Only keep these characters, as hex codepoints: `0000-024F,2500-257F`.
    #[arg(long, value_parser = parse_ranges, allow_hyphen_values = true)]
    ranges: Option<Ranges>,
    /// Leave out emoji. Arrows, digits and symbols that can also be emoji stay.
    #[arg(long)]
    no_emoji: bool,
    /// Leave out icons (all private use characters, powerline ones included).
    #[arg(long)]
    no_icons: bool,
}

/// Clap would take a bare `Vec` for a flag that can be repeated.
#[derive(Clone)]
struct Ranges(Vec<(u32, u32)>);

fn formats() -> impl TypedValueParser<Value = Format> {
    PossibleValuesParser::new(Format::ALL.map(Format::extension)).map(|name| {
        let named = |format: &Format| format.extension() == name;
        Format::ALL
            .into_iter()
            .find(named)
            .expect("only these names get through")
    })
}

fn parse_ranges(text: &str) -> Result<Ranges, String> {
    if text.trim().is_empty() {
        return Ok(Ranges(Vec::new()));
    }
    let codepoint = |text: &str| {
        let text = text.trim();
        let digits = text.strip_prefix("U+").unwrap_or(text);
        // `from_str_radix` would let a plus sign through.
        Some(digits)
            .filter(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .ok_or_else(|| {
                format!("{text:?} isn't a codepoint; write them in hex, like 2500-257F or 20AC")
            })
    };
    text.split(',')
        .map(|range| {
            let (first, last) = range.split_once('-').unwrap_or((range, range));
            Ok((codepoint(first)?, codepoint(last)?))
        })
        .collect::<Result<_, _>>()
        .map(Ranges)
}

impl Flags {
    fn recipe(self) -> Option<Recipe> {
        Some(Recipe {
            format: self.format?,
            family: self.family,
            bold: self.bold,
            scale: self.scale,
            alternates: self.alternates,
            ligatures: self.ligatures,
            ranges: self.ranges.map(|Ranges(ranges)| ranges),
            emoji: !self.no_emoji,
            icons: !self.no_icons,
        })
    }
}

pub fn run(args: Args, glyphs: &GlyphSet, subset: &PsfSubset) -> Result<(), String> {
    let recipe = match &args.recipe {
        Some(path) => {
            let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Some(Recipe::parse(&text)?)
        }
        None => args.flags.recipe(),
    };
    let Some(recipe) = recipe else {
        let out = args.out.unwrap_or_else(|| "dist".into());
        return release::build_all(glyphs, subset, &out);
    };
    let bytes = recipe.build(glyphs, subset)?;
    save(
        &args.out.unwrap_or_else(|| recipe.file_name().into()),
        &bytes,
    )
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[derive(clap::Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn parse(line: &[&str]) -> Result<Args, clap::Error> {
        Cli::try_parse_from([&["build"], line].concat()).map(|cli| cli.args)
    }

    #[test]
    fn ranges_can_be_written_the_ways_people_write_them() {
        let ranges = |text| parse_ranges(text).map(|Ranges(ranges)| ranges);
        assert_eq!(
            ranges("0-24f, U+2500-U+257F,20AC"),
            Ok(vec![(0, 0x24F), (0x2500, 0x257F), (0x20AC, 0x20AC)])
        );
        for text in ["zz", "41-", "-41", "41,,42", "41-42-43", "+41", "123456789"] {
            assert!(ranges(text).unwrap_err().contains("codepoint"), "{text}");
        }
    }

    #[test]
    fn a_build_is_a_release_or_a_recipe_file_or_flags() {
        assert!(parse(&["--all"]).is_ok());
        assert!(parse(&["--recipe", "a.json", "--out", "a.otb"]).is_ok());
        for mixed in [
            &[][..],
            &["--bold"],
            &["--all", "--bold"],
            &["--all", "--format", "otb"],
            &["--recipe", "a.json", "--format", "otb"],
            &["--recipe", "a.json", "--no-emoji"],
            &["--all", "--ligatures"],
            &["--all", "--scale", "2"],
            &["--recipe", "a.json", "--scale", "2"],
            &["--format", "otb", "--scale", "1.5"],
            &["--format", "exe"],
        ] {
            assert!(parse(mixed).is_err(), "{mixed:?}");
        }
    }

    #[test]
    fn a_recipes_own_command_means_the_same_recipe() {
        let recipe = Recipe::parse(
            r#"{"format":"woff2","family":"-My Font","bold":true,"scale":3,
                "alternates":["a","b"],"ligatures":true,"ranges":[[0,591],[9472,9599]],"emoji":false,"icons":false}"#,
        )
        .unwrap();
        for recipe in [recipe, Recipe::new(Format::Otb)] {
            let command = recipe.command();
            let (_, flags) = command.split_once("build ").unwrap();
            // Only the family is quoted here, and its space is the only one inside quotes.
            let flags = flags.replace("My Font", "My\u{A0}Font").replace('"', "");
            let words: Vec<_> = flags
                .split(' ')
                .map(|word| word.replace('\u{A0}', " "))
                .collect();
            let words: Vec<_> = words.iter().map(String::as_str).collect();
            assert_eq!(parse(&words).unwrap().flags.recipe(), Some(recipe));
        }
    }
}
