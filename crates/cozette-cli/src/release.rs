//! The files a release consists of, how to build them, and how to prove they're right.

use std::{fs, path::Path};

use cozette_core::{Format, GlyphSet, PsfSubset, Recipe};
use cozette_verify::Problem;

use crate::output::save;

/// One recipe for each file.
fn recipes() -> impl Iterator<Item = Recipe> {
    const BITMAP: [Format; 3] = [Format::Otb, Format::Bdf, Format::Psf];
    const VECTOR: [Format; 3] = [Format::Ttf, Format::Otf, Format::Woff2];

    let large = BITMAP.map(|format| Recipe {
        scale: 2,
        ..Recipe::new(format)
    });
    let bold = VECTOR.map(|format| Recipe {
        bold: true,
        ..Recipe::new(format)
    });
    let plain = |formats: [Format; 3]| formats.map(Recipe::new);
    (plain(BITMAP).into_iter().chain(large)).chain(plain(VECTOR).into_iter().chain(bold))
}

pub fn build_all(glyphs: &GlyphSet, subset: &PsfSubset, out: &Path) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for recipe in recipes() {
        let file = recipe.file_name();
        let bytes = (recipe.build(glyphs, subset)).map_err(|e| format!("{file}: {e}"))?;
        save(&out.join(file), &bytes)?;
    }
    Ok(())
}

/// Checks that `dir` holds exactly the release files and that each one matches `glyphs`.
pub fn verify_all(glyphs: &GlyphSet, subset: &PsfSubset, dir: &Path) -> Result<(), String> {
    const SHOWN: usize = 20;

    let mut failures = 0;
    let releases: Vec<_> = recipes()
        .map(|recipe| (recipe.file_name(), recipe))
        .collect();
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        if !releases.iter().any(|(file, _)| name == **file) {
            println!("{}: not part of a release", name.display());
            failures += 1;
        }
    }
    for (file, recipe) in &releases {
        let problems = match fs::read(dir.join(file)) {
            Ok(bytes) => verify(recipe, &bytes, glyphs, subset)?,
            Err(error) => {
                println!("{file}: {error}");
                failures += 1;
                continue;
            }
        };
        if problems.is_empty() {
            println!("{file}: ok");
            continue;
        }
        failures += 1;
        println!("{file}: {} problems", problems.len());
        for problem in problems.iter().take(SHOWN) {
            println!("  {problem}");
        }
        if problems.len() > SHOWN {
            println!("  and {} more", problems.len() - SHOWN);
        }
    }
    if failures > 0 {
        return Err(format!("{failures} files failed"));
    }
    Ok(())
}

fn verify(
    recipe: &Recipe,
    bytes: &[u8],
    glyphs: &GlyphSet,
    subset: &PsfSubset,
) -> Result<Vec<Problem>, String> {
    let fonts = recipe.fonts(glyphs)?;
    let expected = &fonts[0];
    Ok(match recipe.format {
        Format::Bdf => cozette_verify::verify_bdf(bytes, expected),
        Format::Otb => cozette_verify::verify_otb(bytes, expected),
        Format::Ttf => cozette_verify::verify_ttf(bytes, expected),
        Format::Ttc => cozette_verify::verify_ttc(bytes, &fonts),
        Format::Otf => cozette_verify::verify_otf(bytes, expected),
        Format::Woff2 => cozette_verify::verify_woff2(bytes, expected),
        Format::Flf => cozette_verify::verify_flf(bytes, expected),
        Format::Psf => {
            cozette_verify::verify_psf(bytes, expected, subset.codepoints(), subset.clipped())
        }
    })
}

#[cfg(test)]
mod tests {
    use cozette_core::Glyph;

    use super::*;

    /// Many tables can be empty or start in an unusual place then.
    #[test]
    fn a_font_can_have_a_single_character() {
        let glyph = |advance, ink: &[_]| Glyph::from_pixels(advance, ink).unwrap();
        let glyphs = GlyphSet {
            base: [
                (0x20, glyph(6, &[])),
                (0x2500, glyph(6, &[(0, 3), (5, 3)])),
                (0x1F600, glyph(12, &[(1, 0), (10, 7)])),
            ]
            .into(),
            ..GlyphSet::default()
        };
        for format in Format::ALL {
            for codepoint in [0x20, 0x2500, 0x1F600] {
                // Too wide for a console.
                if format == Format::Psf && codepoint == 0x1F600 {
                    continue;
                }
                let subset = PsfSubset::parse(&format!("{codepoint:04X}")).unwrap();
                let json = format!(
                    r#"{{"format":"{}","ranges":[[{codepoint},{codepoint}]]}}"#,
                    format.extension()
                );
                let recipe = Recipe::parse(&json).unwrap();
                let bytes = recipe.build(&glyphs, &subset).unwrap();
                let problems = verify(&recipe, &bytes, &glyphs, &subset).unwrap();
                assert!(problems.is_empty(), "{json}: {}", problems[0]);
            }
        }
    }
}
