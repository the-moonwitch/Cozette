mod common;

use std::collections::BTreeSet;

use common::{assert_blames, assert_mentions, expected, glyph};
use cozette_core::GlyphMap;
use cozette_verify::{Expected, Problem, verify_psf};

const A: [u8; 13] = [0, 0, 0, 0, 0, 0, 0, 0, 0xA8, 0x70, 0, 0, 0];
const HOOK: [u8; 13] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x04, 0];

fn psf(glyphs: &[[u8; 13]], unicode: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x72, 0xB5, 0x4A, 0x86];
    for field in [0, 32, 1, glyphs.len() as u32, 13, 13, 6] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(glyphs.as_flattened());
    bytes.extend(unicode);
    bytes
}

/// A blank glyph shared by space and no-break space, "A", and U+0191.
fn good() -> Vec<u8> {
    psf(&[[0; 13], A, HOOK], b" \xC2\xA0\xFFA\xFF\xC6\x91\xFF")
}

fn wanted() -> Expected {
    let glyphs: GlyphMap = [
        (0x20, glyph(6, &[])),
        (
            0x41,
            glyph(6, &[(0, 1), (2, 1), (4, 1), (1, 0), (2, 0), (3, 0)]),
        ),
        (0x42, glyph(6, &[(0, 0)])),
        (0xA0, glyph(6, &[])),
        (0x191, glyph(6, &[(5, -2), (-1, -3)])),
    ]
    .into();
    expected(glyphs)
}

fn verify(bytes: &[u8], clipped: &[u32]) -> Vec<Problem> {
    let subset = BTreeSet::from([0x20, 0x41, 0xA0, 0x191]);
    verify_psf(
        bytes,
        &wanted(),
        &subset,
        &clipped.iter().copied().collect(),
    )
}

#[test]
fn good_font_passes() {
    assert_eq!(verify(&good(), &[0x191]), []);
}

#[test]
fn only_declared_glyphs_may_be_clipped() {
    assert_blames(&verify(&good(), &[]), 0x191, "clipped ink");
    // Being on the list doesn't excuse ink that would have fit.
    let mut bytes = good();
    bytes[32 + 2 * 13 + 11] = 0;
    assert_blames(&verify(&bytes, &[0x191]), 0x191, "lost ink inside the cell");
}

#[test]
fn glyph_mistakes_are_blamed_on_the_glyph() {
    let with_row = |row| {
        let mut bytes = good();
        bytes[32 + 13 + 9] = row;
        verify(&bytes, &[0x191])
    };
    assert_blames(&with_row(0x60), 0x41, "lost pixel");
    assert_blames(&with_row(0x78), 0x41, "gained pixel");
    assert_blames(&with_row(0x71), 0x41, "padding");

    let glyphs = [[0; 13], A, HOOK];
    let missing = psf(&glyphs, b" \xC2\xA0\xFF\xFF\xC6\x91\xFF");
    assert_blames(&verify(&missing, &[0x191]), 0x41, "missing glyph");
    let extra = psf(&glyphs, b" \xC2\xA0\xFFAB\xFF\xC6\x91\xFF");
    assert_blames(&verify(&extra, &[0x191]), 0x42, "extra glyph");
    let twice = psf(&glyphs, b" \xC2\xA0A\xFFA\xFF\xC6\x91\xFF");
    assert_blames(&verify(&twice, &[0x191]), 0x41, "glyph mapped twice");

    let mut wide = wanted();
    let a = glyph(12, &wide.glyphs[&0x41].pixels().collect::<Vec<_>>());
    wide.glyphs.insert(0x41, a);
    let subset = BTreeSet::from([0x20, 0x41, 0xA0, 0x191]);
    let problems = verify_psf(&good(), &wide, &subset, &[0x191].into());
    assert_blames(&problems, 0x41, "wrong advance");
}

#[test]
fn file_mistakes_are_noticed() {
    let mut truncated = good();
    truncated.pop();
    assert_mentions(&verify(&truncated, &[0x191]), "unterminated");
    let short = psf(&[[0; 13], A, HOOK], b" \xFFA\xFF");
    assert_mentions(&verify(&short, &[0x191]), "entries");
    let mut wide = good();
    wide[28] = 8;
    assert_mentions(&verify(&wide, &[0x191]), "cell size");
}
