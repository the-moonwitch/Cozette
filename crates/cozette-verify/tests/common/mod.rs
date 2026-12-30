use cozette_core::{Glyph, GlyphMap};
use cozette_verify::{Expected, Problem};

pub fn glyph(advance: u8, pixels: &[(i32, i32)]) -> Glyph {
    Glyph::from_pixels(advance, pixels).unwrap()
}

pub fn expected(glyphs: GlyphMap) -> Expected {
    Expected {
        family: "Cozette".into(),
        bold: false,
        scale: 1,
        glyphs,
        ligatures: Default::default(),
    }
}

/// Asserts that there are problems, and that all of them are about one glyph.
#[track_caller]
pub fn assert_blames(problems: &[Problem], codepoint: u32, what: &str) {
    assert!(!problems.is_empty(), "{what} went unnoticed");
    for problem in problems {
        assert_eq!(problem.codepoint, Some(codepoint), "{what}: {problem}");
    }
}

#[track_caller]
pub fn assert_mentions(problems: &[Problem], text: &str) {
    assert!(
        problems.iter().any(|p| p.to_string().contains(text)),
        "nothing about {text:?} in {problems:?}"
    );
}
