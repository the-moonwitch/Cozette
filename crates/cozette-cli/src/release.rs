//! The files a release consists of, how to build them, and how to prove they're right.

use std::{collections::BTreeSet, fs, path::Path};

use cozette_core::{Font, Format, GlyphMap, PsfSubset, build, font::Weight};
use cozette_verify::{Expected, Problem};

struct Release {
    file: &'static str,
    format: Format,
    family: &'static str,
    style: Style,
}

#[derive(Clone, Copy)]
enum Style {
    Plain,
    Doubled,
    Bold,
}

const fn release(
    file: &'static str,
    format: Format,
    family: &'static str,
    style: Style,
) -> Release {
    Release {
        file,
        format,
        family,
        style,
    }
}

const RELEASES: [Release; 12] = [
    release("cozette.otb", Format::Otb, "Cozette", Style::Plain),
    release("cozette.bdf", Format::Bdf, "Cozette", Style::Plain),
    release("cozette.psf", Format::Psf, "Cozette", Style::Plain),
    release(
        "cozette_hidpi.otb",
        Format::Otb,
        "CozetteHiDpi",
        Style::Doubled,
    ),
    release(
        "cozette_hidpi.bdf",
        Format::Bdf,
        "CozetteHiDpi",
        Style::Doubled,
    ),
    release(
        "cozette_hidpi.psf",
        Format::Psf,
        "CozetteHiDpi",
        Style::Doubled,
    ),
    release(
        "CozetteVector.ttf",
        Format::Ttf,
        "CozetteVector",
        Style::Plain,
    ),
    release(
        "CozetteVector.otf",
        Format::Otf,
        "CozetteVector",
        Style::Plain,
    ),
    release(
        "CozetteVector.woff2",
        Format::Woff2,
        "CozetteVector",
        Style::Plain,
    ),
    release(
        "CozetteVectorBold.ttf",
        Format::Ttf,
        "CozetteVector",
        Style::Bold,
    ),
    release(
        "CozetteVectorBold.otf",
        Format::Otf,
        "CozetteVector",
        Style::Bold,
    ),
    release(
        "CozetteVectorBold.woff2",
        Format::Woff2,
        "CozetteVector",
        Style::Bold,
    ),
];

impl Release {
    fn font(&self, glyphs: &GlyphMap) -> Font {
        let font = Font::new(self.family, glyphs.clone());
        match self.style {
            Style::Plain => font,
            Style::Doubled => font.doubled(),
            Style::Bold => font.emboldened(),
        }
    }
}

pub fn build_all(glyphs: &GlyphMap, subset: &PsfSubset, out: &Path) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for release in &RELEASES {
        let path = out.join(release.file);
        let bytes = build(&release.font(glyphs), release.format, subset)
            .map_err(|e| format!("{}: {e}", release.file))?;
        fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{} ({} KB)", path.display(), bytes.len().div_ceil(1024));
    }
    Ok(())
}

/// Checks that `dir` holds exactly the release files and that each one matches `glyphs`.
pub fn verify_all(glyphs: &GlyphMap, subset: &PsfSubset, dir: &Path) -> Result<(), String> {
    const SHOWN: usize = 20;

    let mut failures = 0;
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        if !RELEASES.iter().any(|release| name == release.file) {
            println!("{}: not part of a release", name.display());
            failures += 1;
        }
    }
    for release in &RELEASES {
        let path = dir.join(release.file);
        let problems = match fs::read(&path) {
            Ok(bytes) => verify(release, &bytes, glyphs, subset),
            Err(error) => {
                println!("{}: {error}", release.file);
                failures += 1;
                continue;
            }
        };
        if problems.is_empty() {
            println!("{}: ok", release.file);
            continue;
        }
        failures += 1;
        println!("{}: {} problems", release.file, problems.len());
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

fn verify(release: &Release, bytes: &[u8], glyphs: &GlyphMap, subset: &PsfSubset) -> Vec<Problem> {
    let font = release.font(glyphs);
    let expected = Expected {
        bold: font.weight == Weight::Bold,
        family: font.family,
        scale: font.scale,
        glyphs: font.glyphs,
    };
    match release.format {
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
                .filter(|codepoint| glyphs.contains_key(codepoint))
                .collect();
            cozette_verify::verify_psf(bytes, &expected, &codepoints, subset.clipped())
        }
    }
}
