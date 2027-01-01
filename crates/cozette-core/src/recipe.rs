//! What someone wants their Cozette to be like, and how to build it.
//!
//! The command line tool and the website read the same recipes through this code, so the same
//! recipe gives the same file from either.

use std::{collections::BTreeMap, fmt::Write as _};

use serde::Deserialize;
use unicode_properties::{EmojiStatus, UnicodeEmoji};

use crate::{Font, Format, Glyph, GlyphMap, GlyphSet, PsfSubset, font::Weight, format};

const LAST_CODEPOINT: u32 = char::MAX as u32;

/// The variant with drawings for bold fonts. Bold uses it by itself, so nobody has to pick it.
pub const BOLD: &str = "bold";

/// Emoji to Unicode, but prompts and terminal programs use them as plain text symbols, so leaving
/// out emoji keeps them.
const TEXT_AFTER_ALL: [char; 7] = ['⚡', '◽', '◾', '⚪', '⚫', '⬛', '⬜'];

/// One font file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub format: Format,
    /// `None` is the name a release would use.
    #[serde(default)]
    pub family: Option<String>,
    /// Take glyphs from the [`BOLD`] variant, and smear the ones it doesn't have. Not for
    /// [`Format::Ttc`], which always has both weights.
    #[serde(default)]
    pub bold: bool,
    /// Draw every pixel as a 2x2 block.
    #[serde(default)]
    pub doubled: bool,
    /// Variants to take glyphs from. The last one that draws a character wins.
    #[serde(default)]
    pub alternates: Vec<String>,
    /// Draw characters like `->` as one shape.
    #[serde(default)]
    pub ligatures: bool,
    /// Inclusive codepoint ranges to keep. `None` keeps everything.
    #[serde(default)]
    pub ranges: Option<Vec<(u32, u32)>>,
    #[serde(default = "yes")]
    pub emoji: bool,
    #[serde(default = "yes")]
    pub icons: bool,
}

/// Whether a variant has bold drawings: [`BOLD`] itself, or ones for another variant, like
/// `slashed-zero-bold`. Bold fonts use them by themselves, so they aren't alternates.
fn is_bold(variant: &str) -> bool {
    variant == BOLD || variant.ends_with("-bold")
}

fn yes() -> bool {
    true
}

/// Characters a recipe can leave out in one go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Emoji,
    Icons,
}

impl Group {
    pub fn of(codepoint: u32) -> Option<Self> {
        let c = char::from_u32(codepoint)?;
        if matches!(codepoint, 0xE000..=0xF8FF | 0xF_0000..) {
            return Some(Self::Icons);
        }
        if TEXT_AFTER_ALL.contains(&c) {
            return None;
        }
        let emoji = match c.emoji_status() {
            // Unicode says these are colorful pictures unless something asks for text.
            EmojiStatus::EmojiPresentation
            | EmojiStatus::EmojiPresentationAndModifierBase
            | EmojiStatus::EmojiPresentationAndEmojiComponent
            | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent => true,
            // And these are text unless something asks for a picture. From here on that's 🌶 and
            // 🖥, which nobody thinks of as text. Before it, it's digits, arrows, ™ and ☀.
            EmojiStatus::EmojiOther
            | EmojiStatus::EmojiModifierBase
            | EmojiStatus::EmojiOtherAndEmojiComponent => codepoint >= 0x1F300,
            _ => false,
        };
        emoji.then_some(Self::Emoji)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Emoji => "emoji",
            Self::Icons => "icons",
        }
    }
}

impl Recipe {
    /// The whole font in `format`, the way a release has it.
    pub fn new(format: Format) -> Self {
        Self {
            format,
            family: None,
            bold: false,
            doubled: false,
            alternates: Vec::new(),
            ligatures: false,
            ranges: None,
            emoji: true,
            icons: true,
        }
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("can't read the recipe: {e}"))
    }

    pub fn build(&self, set: &GlyphSet, console: &PsfSubset) -> Result<Vec<u8>, String> {
        // Bold ink ends one pixel further right, which for nearly every letter is the next cell.
        if self.format == Format::Psf && self.bold {
            return Err(
                "console fonts (psf) can't be bold, because bold letters are wider than \
                        the console's cells"
                    .into(),
            );
        }
        if self.format == Format::Ttc && self.bold {
            return Err("ttc files always have both regular and bold, so leave out bold".into());
        }
        if self.doubled && self.format.is_vector() {
            return Err(format!(
                "{} fonts work at any size, so they can't be doubled; otb, bdf and psf can",
                self.format.extension()
            ));
        }
        if self.ligatures && !self.format.has_ligatures() {
            return Err(format!(
                "{} fonts can't have ligatures; otb, ttf, ttc, otf and woff2 can",
                self.format.extension()
            ));
        }
        let fonts = self.fonts(set)?;
        if self.format == Format::Psf {
            let listed = console.codepoints();
            if !(fonts.iter())
                .flat_map(|font| font.glyphs.keys())
                .any(|codepoint| listed.contains(codepoint))
            {
                return Err("console fonts (psf) only have room for the characters in \
                            psf-subset.txt, and this recipe leaves all of them out"
                    .into());
            }
        }
        format::build(&fonts, self.format, console)
    }

    /// Everything that goes into the file: one font, or for [`Format::Ttc`] one for each weight.
    pub fn fonts(&self, set: &GlyphSet) -> Result<Vec<Font>, String> {
        if self.format != Format::Ttc {
            return Ok(vec![self.font(set)?]);
        }
        let weight = |bold| {
            let recipe = Self {
                bold,
                ..self.clone()
            };
            recipe.font(set)
        };
        Ok(vec![weight(false)?, weight(true)?])
    }

    /// The glyphs and names of one weight.
    fn font(&self, set: &GlyphSet) -> Result<Font, String> {
        self.check_ranges()?;
        let alternates = self
            .alternates
            .iter()
            .map(|name| {
                let found = set.variants.get(name).filter(|_| !is_bold(name));
                found.ok_or_else(|| {
                    let names = set.variants.keys().map(String::as_str);
                    let known: Vec<_> = names.filter(|name| !is_bold(name)).collect();
                    format!(
                        "there's no alternate called {name:?}; there is {}",
                        known.join(", ")
                    )
                })
            })
            .collect::<Result<Vec<&GlyphMap>, String>>()?;
        let drawn_bold = |name: &str| set.variants.get(name).filter(|_| self.bold);
        let bold_alternates =
            (self.alternates.iter()).map(|name| drawn_bold(&format!("{name}-bold")));
        // Each with whether it's already bold, best one first.
        let mut drawings: Vec<(&GlyphMap, bool)> = (alternates.into_iter().zip(bold_alternates))
            .rev()
            .flat_map(|(plain, bold)| {
                bold.map(|bold| (bold, true))
                    .into_iter()
                    .chain([(plain, false)])
            })
            .collect();
        drawings.extend(drawn_bold(BOLD).map(|bold| (bold, true)));

        let mut glyphs = GlyphMap::new();
        for (&codepoint, base) in &set.base {
            if !self.keeps(codepoint) {
                continue;
            }
            let (glyph, is_bold) = (drawings.iter())
                .find_map(|&(glyphs, is_bold)| Some((glyphs.get(&codepoint)?, is_bold)))
                .unwrap_or((base, false));
            let smear = self.bold && !is_bold;
            self.check_size(codepoint, glyph, smear)?;
            let glyph = if smear {
                glyph.emboldened()
            } else {
                glyph.clone()
            };
            glyphs.insert(codepoint, glyph);
        }
        if glyphs.is_empty() {
            return Err(
                "this recipe leaves every character out, so there's nothing to build".into(),
            );
        }

        let font = Font {
            weight: if self.bold {
                Weight::Bold
            } else {
                Weight::Regular
            },
            ligatures: self.cut_ligatures(set, &glyphs),
            ..Font::new(self.family(), glyphs)
        };
        // Bold comes first so that a doubled bold is the bold one at twice the size.
        Ok(if self.doubled { font.doubled() } else { font })
    }

    /// The ligatures whose characters are all in the font, in pieces of one cell.
    fn cut_ligatures(&self, set: &GlyphSet, glyphs: &GlyphMap) -> BTreeMap<Vec<u32>, Vec<Glyph>> {
        (set.ligatures.iter())
            .filter(|_| self.ligatures)
            .filter(|(text, _)| text.iter().all(|codepoint| glyphs.contains_key(codepoint)))
            .map(|(text, glyph)| {
                let count = text.len() as u8;
                let parts = if self.bold {
                    glyph.emboldened().split(count)
                } else {
                    glyph.split(count)
                };
                (text.clone(), parts)
            })
            .collect()
    }

    fn family(&self) -> &str {
        match &self.family {
            Some(family) => family.trim(),
            None if self.format.is_vector() => "CozetteVector",
            None if self.doubled => "CozetteHiDpi",
            None => "Cozette",
        }
    }

    /// What the file is called when nobody picks a name. Only meant for recipes that build.
    pub fn file_name(&self) -> String {
        let (stem, doubled, bold) = match &self.family {
            Some(family) => (family.replace(' ', ""), "HiDpi", "Bold"),
            None if self.format.is_vector() => ("CozetteVector".into(), "", "Bold"),
            None => ("cozette".into(), "_hidpi", "_bold"),
        };
        // The family can have it in its name already.
        let named = stem.ends_with(doubled);
        let doubled = if self.doubled && !named { doubled } else { "" };
        let bold = if self.bold { bold } else { "" };
        format!("{stem}{doubled}{bold}.{}", self.format.extension())
    }

    /// The command that builds the same file from a checkout of the repo.
    pub fn command(&self) -> String {
        let mut out = format!(
            "cargo run --release -- build --format {}",
            self.format.extension()
        );
        if let Some(family) = &self.family {
            write!(out, " --family {}", quoted(family)).unwrap();
        }
        for (given, flag) in [(self.bold, " --bold"), (self.doubled, " --double")] {
            if given {
                out.push_str(flag);
            }
        }
        for name in &self.alternates {
            write!(out, " --alternate {}", quoted(name)).unwrap();
        }
        if self.ligatures {
            out.push_str(" --ligatures");
        }
        if let Some(ranges) = &self.ranges {
            let ranges: Vec<_> = ranges
                .iter()
                .map(|(first, last)| format!("{first:04X}-{last:04X}"))
                .collect();
            write!(out, " --ranges {}", quoted(&ranges.join(","))).unwrap();
        }
        for (kept, flag) in [(self.emoji, " --no-emoji"), (self.icons, " --no-icons")] {
            if !kept {
                out.push_str(flag);
            }
        }
        out
    }

    fn keeps(&self, codepoint: u32) -> bool {
        let in_range = |&(first, last): &(u32, u32)| (first..=last).contains(&codepoint);
        self.ranges
            .as_ref()
            .is_none_or(|ranges| ranges.iter().any(in_range))
            && match Group::of(codepoint) {
                Some(Group::Emoji) => self.emoji,
                Some(Group::Icons) => self.icons,
                None => true,
            }
    }

    fn check_ranges(&self) -> Result<(), String> {
        for &(first, last) in self.ranges.iter().flatten() {
            if first > last {
                return Err(format!(
                    "the range {first:04X}-{last:04X} is backwards; put the smaller number first"
                ));
            }
            if last > LAST_CODEPOINT {
                return Err(format!(
                    "the range {first:04X}-{last:04X} goes past the last character there is, \
                     {LAST_CODEPOINT:X}"
                ));
            }
        }
        Ok(())
    }

    /// Cozette's own glyphs are far from these limits, but drawings from the website's editor can
    /// be anything.
    fn check_size(&self, codepoint: u32, glyph: &Glyph, smear: bool) -> Result<(), String> {
        // Coordinates that still fit an `i8` after doubling, with a row to spare.
        const REACH: i32 = 64;

        let widest = if self.doubled { 16 } else { Glyph::MAX_WIDTH } - usize::from(smear);
        let width = usize::from(glyph.width());
        if width > widest {
            let style = match (smear, self.doubled) {
                (false, false) => "",
                (true, false) => "in bold ",
                (false, true) => "when doubled ",
                (true, true) => "in doubled bold ",
            };
            return Err(format!(
                "the drawing for U+{codepoint:04X} is {width} pixels wide, but {style}it can only \
                 be {widest}"
            ));
        }
        let (left, top) = (i32::from(glyph.left()), i32::from(glyph.top()));
        let bottom = top - glyph.height() as i32;
        if left < -REACH
            || left + width as i32 >= REACH
            || bottom < -REACH
            || top >= REACH - 1
            || i32::from(glyph.advance()) >= REACH
        {
            return Err(format!(
                "the drawing for U+{codepoint:04X} reaches too far from its cell"
            ));
        }
        Ok(())
    }
}

/// `text` as one shell word. Family names can only be letters, digits and spaces, and double
/// quotes around those work in every shell, Windows ones included. Anything else is a mistake, but
/// it still shouldn't be able to run something when pasted.
fn quoted(text: &str) -> String {
    let all =
        |allowed: &str| (text.chars()).all(|c| c.is_ascii_alphanumeric() || allowed.contains(c));
    if !text.is_empty() && all("-_,") {
        text.into()
    } else if all(" -_,") {
        format!("\"{text}\"")
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(width: i32) -> Glyph {
        let ink: Vec<_> = (0..width).map(|x| (x, 0)).collect();
        Glyph::from_pixels(6, &ink).unwrap()
    }

    fn arrow() -> Glyph {
        Glyph::from_pixels(12, &[(4, 0), (5, 0), (6, 0), (10, 0)]).unwrap()
    }

    fn set() -> GlyphSet {
        GlyphSet {
            base: [0x31, 0x37, 0x41, 0x2192, 0xE0B0, 0x1F600]
                .map(|codepoint| (codepoint, dot(1)))
                .into(),
            variants: [
                ("a".into(), [(0x37, dot(2)), (0x1E0A7, dot(2))].into()),
                ("b".into(), [(0x37, dot(3))].into()),
                (BOLD.into(), [(0x37, dot(5)), (0x41, dot(5))].into()),
                ("b-bold".into(), [(0x37, dot(6))].into()),
            ]
            .into(),
            ligatures: [(vec![0x31, 0x37], arrow()), (vec![0x31, 0x2D], arrow())].into(),
        }
    }

    fn parse(json: &str) -> Recipe {
        Recipe::parse(json).unwrap()
    }

    fn error(json: &str) -> String {
        let subset = PsfSubset::parse("41").unwrap();
        parse(json).build(&set(), &subset).unwrap_err()
    }

    #[test]
    fn default_file_names_are_the_release_ones() {
        let name = |rest: &str| parse(&format!("{{\"format\":{rest}}}")).file_name();
        assert_eq!(name(r#""otb""#), "cozette.otb");
        assert_eq!(name(r#""psf","doubled":true"#), "cozette_hidpi.psf");
        assert_eq!(name(r#""woff2""#), "CozetteVector.woff2");
        assert_eq!(name(r#""ttf","bold":true"#), "CozetteVectorBold.ttf");
        assert_eq!(name(r#""ttc""#), "CozetteVector.ttc");
        assert_eq!(name(r#""otf","family":" My Font ""#), "MyFont.otf");
        assert_eq!(
            name(r#""otb","doubled":true,"family":"My HiDpi""#),
            "MyHiDpi.otb"
        );
    }

    #[test]
    fn alternates_replace_glyphs_but_never_add_any() {
        let font = |json| parse(json).font(&set()).unwrap().glyphs;
        let glyphs = font(r#"{"format":"otb","alternates":["b","a"]}"#);
        assert_eq!(glyphs[&0x37], dot(2));
        assert!(!glyphs.contains_key(&0x1E0A7));
        let glyphs = font(r#"{"format":"otb","alternates":["a"],"ranges":[[65,65]]}"#);
        assert_eq!(glyphs.into_keys().collect::<Vec<_>>(), [0x41]);
    }

    #[test]
    fn bold_drawings_win_over_the_smear_but_not_over_alternates() {
        let font = |json| parse(json).font(&set()).unwrap();
        let bold = font(r#"{"format":"otb","bold":true}"#);
        assert_eq!(bold.weight, Weight::Bold);
        let widths = |font: &Font| [0x31, 0x37, 0x41].map(|c| font.glyphs[&c].width());
        assert_eq!(widths(&bold), [2, 5, 5]);
        let mixed = font(r#"{"format":"otb","bold":true,"alternates":["a"]}"#);
        assert_eq!(widths(&mixed), [2, 3, 5]);
        // An alternate can have its own bold drawings, but the last alternate still wins.
        let own = font(r#"{"format":"otb","bold":true,"alternates":["a","b"]}"#);
        assert_eq!(widths(&own), [2, 6, 5]);
        let last = font(r#"{"format":"otb","bold":true,"alternates":["b","a"]}"#);
        assert_eq!(widths(&last), [2, 3, 5]);
        let regular = font(r#"{"format":"otb","alternates":["b"]}"#);
        assert_eq!(widths(&regular), [1, 3, 1]);
        assert_eq!(widths(&font(r#"{"format":"otb"}"#)), [1, 1, 1]);
    }

    #[test]
    fn ligatures_are_cut_after_everything_else_happened_to_them() {
        let ligatures = |json| parse(json).font(&set()).unwrap().ligatures;
        assert!(ligatures(r#"{"format":"otb"}"#).is_empty());
        // The other one needs a hyphen, which this font doesn't have.
        let plain = ligatures(r#"{"format":"otb","ligatures":true}"#);
        assert_eq!(plain, [(vec![0x31, 0x37], arrow().split(2))].into());
        let both = ligatures(r#"{"format":"otb","ligatures":true,"bold":true,"doubled":true}"#);
        let whole = arrow().emboldened().doubled();
        assert_eq!(both.into_values().next(), Some(whole.split(2)));
        let subset = r#"{"format":"otb","ligatures":true,"ranges":[[49,49]]}"#;
        assert!(ligatures(subset).is_empty());
    }

    #[test]
    fn dropping_a_group_keeps_everything_else() {
        let kept = |json| {
            let font = parse(json).font(&set()).unwrap();
            font.glyphs.into_keys().collect::<Vec<_>>()
        };
        assert_eq!(
            kept(r#"{"format":"otb","emoji":false}"#),
            [0x31, 0x37, 0x41, 0x2192, 0xE0B0]
        );
        assert_eq!(
            kept(r#"{"format":"otb","icons":false}"#),
            [0x31, 0x37, 0x41, 0x2192, 0x1F600]
        );
    }

    #[test]
    fn emoji_are_pictures_and_not_text_that_can_look_like_one() {
        for c in "😀🌶🖥🏽🇪✅❌✨⌛⭕🔲🃏🆗".chars() {
            assert_eq!(Group::of(c.into()), Some(Group::Emoji), "{c}");
        }
        for c in "#0©™→↔↩⌘☀☎✔❤▶★🅰🖎A⚡◽◾⚪⚫⬛⬜".chars() {
            assert_eq!(Group::of(c.into()), None, "{c}");
        }
        for codepoint in [0xE000, 0xF8FF, 0xF0000, 0x10FFFD] {
            assert_eq!(Group::of(codepoint), Some(Group::Icons));
        }
    }

    #[test]
    fn mistakes_are_explained() {
        for (json, expected) in [
            (
                r#"{"format":"otb","ranges":[[66,65]]}"#,
                "0042-0041 is backwards",
            ),
            (
                r#"{"format":"otb","ranges":[[0,1114112]]}"#,
                "past the last character",
            ),
            (r#"{"format":"otb","ranges":[]}"#, "nothing to build"),
            (r#"{"format":"otb","ranges":[[1,2]]}"#, "nothing to build"),
            (r#"{"format":"psf","ranges":[[49,49]]}"#, "psf-subset.txt"),
            (r#"{"format":"psf","bold":true}"#, "can't be bold"),
            (r#"{"format":"ttc","bold":true}"#, "always have both"),
            (r#"{"format":"psf","ligatures":true}"#, "psf fonts can't"),
            (r#"{"format":"bdf","ligatures":true}"#, "bdf fonts can't"),
            (r#"{"format":"otb","alternates":["c"]}"#, "there is a, b"),
            (r#"{"format":"otb","alternates":["bold"]}"#, "there is a, b"),
            (
                r#"{"format":"otb","alternates":["b-bold"]}"#,
                "there is a, b",
            ),
            (r#"{"format":"otb","family":"  "}"#, "needs a name"),
        ] {
            let error = error(json);
            assert!(error.contains(expected), "{json}: {error}");
        }
        assert!(Recipe::parse(r#"{"format":"otb","blod":true}"#).is_err());
        assert!(Recipe::parse("{}").is_err());
    }

    #[test]
    fn drawings_that_would_overflow_a_format_are_errors() {
        let build = |glyph: Glyph, bold, doubled| {
            let set = GlyphSet {
                base: [(0x41, glyph)].into(),
                ..GlyphSet::default()
            };
            let formats = Format::ALL.into_iter();
            formats
                // A ttc is two of the ttf files.
                .filter(|&format| format != Format::Ttc && !(bold && format == Format::Psf))
                .filter(|format| !(doubled && format.is_vector()))
                .map(|format| {
                    let recipe = Recipe {
                        bold,
                        doubled,
                        ..Recipe::new(format)
                    };
                    recipe.build(&set, &PsfSubset::parse("41\nclip 41").unwrap())
                })
                .collect::<Vec<_>>()
        };
        for (bold, doubled, widest) in [
            (false, false, 32),
            (true, false, 31),
            (false, true, 16),
            (true, true, 15),
        ] {
            assert!(build(dot(widest), bold, doubled).iter().all(Result::is_ok));
            if widest < 32 {
                let wider = build(dot(widest + 1), bold, doubled);
                assert!(wider.iter().all(Result::is_err));
            }
        }
        // The corners of what's allowed have to survive every format, and one step further has to
        // be refused.
        for ink in [[(-64, -63), (-40, 62)], [(63 - 24, -63), (62, 62)]] {
            let glyph = Glyph::from_pixels(63, &ink).unwrap();
            for result in build(glyph, false, false) {
                result.unwrap();
            }
        }
        for ink in [[(-64, -63), (-60, 62)], [(63 - 8, -63), (62, 62)]] {
            let glyph = Glyph::from_pixels(63, &ink).unwrap();
            for result in build(glyph, true, true) {
                result.unwrap();
            }
        }
        for ink in [(-65, 0), (64, 0), (0, 63), (0, -65)] {
            let glyph = Glyph::from_pixels(6, &[ink]).unwrap();
            assert!(
                build(glyph, false, false).iter().all(Result::is_err),
                "{ink:?}"
            );
        }
    }

    #[test]
    fn commands_only_quote_what_they_have_to() {
        let command = |json| {
            let command = parse(json).command();
            command.split_once("--format ").unwrap().1.to_owned()
        };
        assert_eq!(
            command(
                r#"{"format":"otb","family":"My Font","bold":true,"doubled":true,
                "alternates":["a"],"ligatures":true,"ranges":[[0,591],[128512,128512]],
                "emoji":false,"icons":false}"#
            ),
            "otb --family \"My Font\" --bold --double --alternate a --ligatures \
             --ranges 0000-024F,1F600-1F600 --no-emoji --no-icons"
        );
        assert_eq!(
            command(r#"{"format":"psf","family":"$(ls)'"}"#),
            r"psf --family '$(ls)'\'''"
        );
    }
}
