use unicode_width::UnicodeWidthChar;

/// How many terminal cells Unicode gives a codepoint on its own, or `None` for control characters
/// and values that aren't characters. Ambiguous-width characters count as narrow.
pub fn cells(codepoint: u32) -> Option<u8> {
    char::from_u32(codepoint)?.width().map(|width| width as u8)
}
