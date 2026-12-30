//! Facts that more than one writer needs.

use crate::Font;

/// The underline is one source pixel thick and leaves one blank row under the baseline, so it
/// lands inside the cell without touching letters that have no descender.
pub const UNDERLINE_GAP: u8 = 1;
pub const UNDERLINE_THICKNESS: u8 = 1;

/// The Adobe Glyph List's algorithmic names, which readers can turn back into codepoints.
pub fn glyph_name(codepoint: u32) -> String {
    if codepoint <= 0xFFFF {
        format!("uni{codepoint:04X}")
    } else {
        format!("u{codepoint:X}")
    }
}

/// The name of the glyph that stands in for one character of a ligature. Readers ignore what comes
/// after the first dot, so copying text out of a PDF still gives the characters.
pub fn ligature_part_name(text: &[u32], index: usize) -> String {
    let all: Vec<_> = text.iter().map(|&c| glyph_name(c)).collect();
    format!("{}.{}.{index}", all[index], all.join("_"))
}

/// How far a letter reaches above the baseline, in pixels. `None` if the font doesn't have it.
pub fn ink_height(font: &Font, letter: char) -> Option<i16> {
    let glyph = font.glyphs.get(&u32::from(letter))?;
    (!glyph.is_blank()).then(|| i16::from(glyph.top()) + 1)
}
