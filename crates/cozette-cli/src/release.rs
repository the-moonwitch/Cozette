//! The files a release consists of, how to build them, and how to prove they're right.

use std::{collections::BTreeSet, fs, path::Path};

use cozette_core::{Format, GlyphSet, PsfSubset, Recipe, font::Weight};
use cozette_verify::{Expected, Problem};

use crate::output::save;

/// One recipe for each file.
fn recipes() -> impl Iterator<Item = Recipe> {
    const BITMAP: [Format; 3] = [Format::Otb, Format::Bdf, Format::Psf];
    const VECTOR: [Format; 3] = [Format::Ttf, Format::Otf, Format::Woff2];

    let doubled = BITMAP.map(|format| Recipe {
        doubled: true,
        ..Recipe::new(format)
    });
    let bold = VECTOR.map(|format| Recipe {
        bold: true,
        ..Recipe::new(format)
    });
    let plain = |formats: [Format; 3]| formats.map(Recipe::new);
    (plain(BITMAP).into_iter().chain(doubled)).chain(plain(VECTOR).into_iter().chain(bold))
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
    let font = recipe.font(glyphs)?;
    let expected = Expected {
        bold: font.weight == Weight::Bold,
        family: font.family,
        scale: font.scale,
        glyphs: font.glyphs,
        ligatures: font.ligatures,
    };
    Ok(match recipe.format {
        Format::Bdf => cozette_verify::verify_bdf(bytes, &expected),
        Format::Otb => cozette_verify::verify_otb(bytes, &expected),
        Format::Ttf => cozette_verify::verify_ttf(bytes, &expected),
        Format::Otf => cozette_verify::verify_otf(bytes, &expected),
        Format::Woff2 => cozette_verify::verify_woff2(bytes, &expected),
        Format::Psf => {
            let codepoints: BTreeSet<u32> = subset
                .codepoints()
                .iter()
                .copied()
                .filter(|codepoint| expected.glyphs.contains_key(codepoint))
                .collect();
            cozette_verify::verify_psf(bytes, &expected, &codepoints, subset.clipped())
        }
    })
}
