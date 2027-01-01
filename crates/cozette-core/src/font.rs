use std::collections::BTreeMap;

use crate::{Glyph, GlyphMap};

/// Rows above the baseline, at 1x.
pub const ASCENT: u8 = 10;
/// Rows below the baseline, at 1x.
pub const DESCENT: u8 = 3;
/// Width of one terminal cell, at 1x.
pub const CELL_WIDTH: u8 = 6;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// When Cozette was first published, as year, month and day.
pub const CREATED: (i64, i64, i64) = (2020, 2, 1);
/// When this version is released. It's written down rather than taken from the clock so that
/// builds are reproducible.
pub const RELEASED: (i64, i64, i64) = (2026, 12, 30);
pub const FOUNDRY: &str = "samhain";
pub const COPYRIGHT: &str = "(c) 2020-2026 Samhain <samhain@moonwit.ch> & contributors <https://github.com/the-moonwitch/Cozette/contributors>";
pub const URL: &str = "https://github.com/the-moonwitch/Cozette";
pub const LICENSE_URL: &str = "https://github.com/the-moonwitch/Cozette/blob/main/LICENSE";
pub const LICENSE: &str = include_str!("../../../LICENSE");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Bold,
}

/// A font ready to be written: every option has already been applied to the glyphs.
#[derive(Clone, Debug)]
pub struct Font {
    pub family: String,
    pub weight: Weight,
    /// Pixels per source pixel. Metrics scale with it; `glyphs` are already scaled.
    pub scale: u8,
    pub glyphs: GlyphMap,
    /// What to draw instead of several characters in a row: one glyph for each of them, so that
    /// everything stays in its own cell.
    pub ligatures: BTreeMap<Vec<u32>, Vec<Glyph>>,
}

/// What X programs expect instead of the control characters from U+0001 on: the special graphics
/// of the VT100 terminal. xterm takes its box drawing from there.
pub const VT100_GRAPHICS: [char; 31] = [
    '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─', '⎼',
    '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
];

impl Font {
    pub fn new(family: impl Into<String>, glyphs: GlyphMap) -> Self {
        Self {
            family: family.into(),
            weight: Weight::Regular,
            scale: 1,
            glyphs,
            ligatures: BTreeMap::new(),
        }
    }

    /// Every pixel becomes a block of `scale` by `scale`. See [`Glyph::scaled`] for what fits.
    pub fn scaled(&self, scale: u8) -> Self {
        let part = |glyph: &Glyph| glyph.scaled(scale);
        Self {
            family: self.family.clone(),
            weight: self.weight,
            scale: self.scale * scale,
            glyphs: self.glyphs.iter().map(|(&c, g)| (c, part(g))).collect(),
            ligatures: (self.ligatures.iter())
                .map(|(text, parts)| (text.clone(), parts.iter().map(part).collect()))
                .collect(),
        }
    }

    pub fn is_bold(&self) -> bool {
        self.weight == Weight::Bold
    }

    pub fn style(&self) -> &'static str {
        match self.weight {
            Weight::Regular => "Regular",
            Weight::Bold => "Bold",
        }
    }

    pub fn full_name(&self) -> String {
        format!("{} {}", self.family, self.style())
    }

    pub fn ascent(&self) -> u8 {
        ASCENT * self.scale
    }

    pub fn descent(&self) -> u8 {
        DESCENT * self.scale
    }

    pub fn cell_width(&self) -> u8 {
        CELL_WIDTH * self.scale
    }

    pub fn line_height(&self) -> u8 {
        self.ascent() + self.descent()
    }
}
