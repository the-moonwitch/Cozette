//! Proves that a built font file contains exactly the glyphs it should.
//!
//! Nothing here shares code with the writers in `cozette-core`: files are read with third-party
//! parsers, or with small readers written from the format's spec where no parser exposes what has
//! to be checked.

mod bdf;
mod ligature;
mod outline;
mod psf;
mod sfnt;
mod strike;

use std::{collections::BTreeMap, fmt};

use cozette_core::{Glyph, GlyphMap};

pub use bdf::verify_bdf;
pub use psf::verify_psf;
pub use sfnt::{verify_otb, verify_otf, verify_ttf, verify_woff2};

/// What a font file should contain.
#[derive(Clone, Debug)]
pub struct Expected {
    pub family: String,
    pub bold: bool,
    /// Pixels per source pixel. `glyphs` are already scaled.
    pub scale: u8,
    pub glyphs: GlyphMap,
    /// What to draw for several characters in a row, with one glyph for each of them. If there's
    /// nothing in here, the font may not have rules for it either.
    pub ligatures: BTreeMap<Vec<u32>, Vec<Glyph>>,
}

/// One way in which a font file differs from what was expected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The affected glyph, or `None` if the problem is with the file as a whole.
    pub codepoint: Option<u32>,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(codepoint) = self.codepoint {
            write!(f, "U+{codepoint:04X}: ")?;
        }
        f.write_str(&self.message)
    }
}

#[derive(Default)]
struct Report {
    problems: Vec<Problem>,
}

impl Report {
    fn file(&mut self, message: impl Into<String>) {
        self.problems.push(Problem {
            codepoint: None,
            message: message.into(),
        });
    }

    fn glyph(&mut self, codepoint: u32, message: impl Into<String>) {
        self.problems.push(Problem {
            codepoint: Some(codepoint),
            message: message.into(),
        });
    }

    /// Records a problem with the file unless `actual` is `expected`.
    fn check<T: PartialEq + fmt::Debug>(&mut self, what: &str, actual: T, expected: T) {
        if actual != expected {
            self.file(format!("{what} is {actual:?}, expected {expected:?}"));
        }
    }

    /// Pairs expected glyphs with the ones in the file, reporting any without a partner.
    fn pair<'a, T>(
        &mut self,
        expected: impl Iterator<Item = (u32, &'a Glyph)>,
        mut actual: BTreeMap<u32, T>,
    ) -> Vec<(u32, &'a Glyph, T)> {
        let mut pairs = Vec::new();
        for (codepoint, glyph) in expected {
            match actual.remove(&codepoint) {
                Some(found) => pairs.push((codepoint, glyph, found)),
                None => self.glyph(codepoint, "missing from the font"),
            }
        }
        for &codepoint in actual.keys() {
            self.glyph(codepoint, "in the font but not expected");
        }
        pairs
    }

    fn advance(&mut self, codepoint: u32, actual: i64, expected: i64) {
        if actual != expected {
            self.glyph(
                codepoint,
                format!("advance is {actual}, expected {expected}"),
            );
        }
    }

    /// Compares ink pixel by pixel. `actual` may be in any order, without repeats.
    fn ink(
        &mut self,
        codepoint: u32,
        mut actual: Vec<(i32, i32)>,
        expected: impl Iterator<Item = (i32, i32)>,
    ) {
        let mut expected: Vec<_> = expected.collect();
        actual.sort_unstable();
        expected.sort_unstable();
        if actual == expected {
            return;
        }
        let only_in = |a: &[(i32, i32)], b: &[(i32, i32)]| -> Vec<_> {
            a.iter()
                .filter(|pixel| b.binary_search(pixel).is_err())
                .copied()
                .collect()
        };
        let differences = [
            ("missing", only_in(&expected, &actual)),
            ("unexpected", only_in(&actual, &expected)),
        ];
        let message: Vec<_> = differences
            .iter()
            .filter(|(_, pixels)| !pixels.is_empty())
            .map(|(what, pixels)| describe(what, pixels))
            .collect();
        self.glyph(codepoint, message.join("; "));
    }
}

fn describe(what: &str, pixels: &[(i32, i32)]) -> String {
    const SHOWN: usize = 4;
    let mut text = format!("{} {what} pixel(s) at", pixels.len());
    for (x, y) in pixels.iter().take(SHOWN) {
        text.push_str(&format!(" ({x}, {y})"));
    }
    if pixels.len() > SHOWN {
        text.push_str(" ...");
    }
    text
}
