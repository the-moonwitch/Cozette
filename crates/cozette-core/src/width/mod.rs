//! How much room a terminal gives each character.
//!
//! Terminals decide this themselves and ignore what the font says, and they don't all agree.
//! Cozette follows Ghostty.

mod ghostty;

fn lookup(codepoint: u32) -> (u8, bool) {
    let after = ghostty::RUNS.partition_point(|&(first, ..)| first <= codepoint);
    let (_, cells, symbol) = ghostty::RUNS[after - 1];
    (cells, symbol)
}

/// How many cells a character takes up, or `None` for control characters, which are never drawn,
/// and for values that aren't characters.
pub fn cells(codepoint: u32) -> Option<u8> {
    let c = char::from_u32(codepoint)?;
    (!c.is_control()).then(|| lookup(codepoint).0)
}

/// How many cells wide a character can be drawn. Empty if it never is.
///
/// Symbols like ① take up one cell, but Ghostty lets them reach into the next one when there's a
/// space after them, and shrinks them when there isn't, so both widths work. Anything else has to
/// fit the cells it takes up.
pub fn drawn_cells(codepoint: u32) -> &'static [u8] {
    match (cells(codepoint), lookup(codepoint).1) {
        (None, _) => &[],
        (Some(0), _) => &[0],
        (Some(1), true) => &[1, 2],
        (Some(1), false) => &[1],
        (Some(_), _) => &[2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_ghostty() {
        for (c, takes_up, drawn) in [
            ('A', Some(1), &[1][..]),
            ('\u{301}', Some(0), &[0]),
            ('①', Some(1), &[1, 2]),
            ('☁', Some(1), &[1, 2]),
            ('\u{E0A0}', Some(1), &[1, 2]),
            ('\u{1FA00}', Some(1), &[1]),
            ('☰', Some(2), &[2]),
            ('あ', Some(2), &[2]),
            ('\n', None, &[]),
        ] {
            assert_eq!(cells(c.into()), takes_up, "{c:?}");
            assert_eq!(drawn_cells(c.into()), drawn, "{c:?}");
        }
        assert_eq!(cells(0xD800), None);
    }
}
