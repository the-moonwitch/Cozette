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

/// How far a letter reaches above the baseline, in pixels. `None` if the font doesn't have it.
pub fn ink_height(font: &Font, letter: char) -> Option<i16> {
    let glyph = font.glyphs.get(&u32::from(letter))?;
    (!glyph.is_blank()).then(|| i16::from(glyph.top()) + 1)
}
