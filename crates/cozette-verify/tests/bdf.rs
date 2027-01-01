mod common;

use common::{assert_blames, assert_mentions, expected, glyph};
use cozette_core::Font;
use cozette_verify::{Problem, verify_bdf};

const FONT: &str = r#"STARTFONT 2.1
COMMENT written by hand
FONT -samhain-Cozette-Medium-R-Normal--13-120-75-75-P-60-ISO10646-1
SIZE 12 75 75
FONTBOUNDINGBOX 13 13 -1 -3
STARTPROPERTIES 5
FAMILY_NAME "Cozette"
WEIGHT_NAME "Medium"
FONT_ASCENT 10
FONT_DESCENT 3
COPYRIGHT "a ""quoted"" word"
ENDPROPERTIES
CHARS 4
STARTCHAR space
ENCODING 32
SWIDTH 480 0
DWIDTH 6 0
BBX 0 0 0 0
BITMAP
ENDCHAR
STARTCHAR A
ENCODING 65
SWIDTH 480 0
DWIDTH 6 0
BBX 5 2 0 0
BITMAP
A8
70
ENDCHAR
STARTCHAR uni0191
ENCODING 401
SWIDTH 480 0
DWIDTH 6 0
BBX 7 2 -1 -3
BITMAP
02
80
ENDCHAR
STARTCHAR u1F600
ENCODING 128512
SWIDTH 960 0
DWIDTH 12 0
BBX 12 1 0 9
BITMAP
8010
ENDCHAR
ENDFONT
"#;

fn wanted() -> Font {
    expected(
        [
            (0x20, glyph(6, &[])),
            (
                0x41,
                glyph(6, &[(0, 1), (2, 1), (4, 1), (1, 0), (2, 0), (3, 0)]),
            ),
            (0x191, glyph(6, &[(5, -2), (-1, -3)])),
            (0x1F600, glyph(12, &[(0, 9), (11, 9)])),
        ]
        .into(),
    )
}

#[track_caller]
fn verify_with(from: &str, to: &str) -> Vec<Problem> {
    assert!(FONT.contains(from));
    verify_bdf(FONT.replacen(from, to, 1).as_bytes(), &wanted())
}

#[test]
fn good_font_passes() {
    assert_eq!(verify_bdf(FONT.as_bytes(), &wanted()), []);
    assert_eq!(
        verify_with("BBX 0 0 0 0\nBITMAP\n", "BBX 1 1 0 0\nBITMAP\n00\n"),
        []
    );
}

#[test]
fn glyph_mistakes_are_blamed_on_the_glyph() {
    for (what, from, to) in [
        ("lost pixel", "A8\n70", "A8\n60"),
        ("gained pixel", "A8\n70", "A8\n78"),
        ("shifted glyph", "BBX 5 2 0 0", "BBX 5 2 0 1"),
        ("wrong advance", "DWIDTH 6 0\nBBX 5", "DWIDTH 7 0\nBBX 5"),
        ("missing glyph", "ENCODING 65", "ENCODING -1"),
        ("padding", "A8\n70", "A8\n71"),
        ("missing row", "A8\n70", "A8"),
        ("long row", "A8\n70", "A8\n7000"),
        ("bad hex", "A8\n70", "A8\n7G"),
    ] {
        assert_blames(&verify_with(from, to), 0x41, what);
    }
    let problems = verify_with("BOX 13 13 -1", "BOX 13 13 0");
    assert_blames(&problems, 0x191, "glyph outside the font's box");
    let extra = "STARTCHAR B\nENCODING 66\nDWIDTH 6 0\nBBX 1 1 0 0\nBITMAP\n80\nENDCHAR\nENDFONT";
    let text = FONT.replace("ENDFONT", extra).replace("CHARS 4", "CHARS 5");
    assert_blames(&verify_bdf(text.as_bytes(), &wanted()), 0x42, "extra glyph");
}

#[test]
fn header_mistakes_are_noticed() {
    for (from, to, about) in [
        ("CHARS 4", "CHARS 5", "CHARS"),
        ("PROPERTIES 5", "PROPERTIES 6", "STARTPROPERTIES"),
        (
            "FAMILY_NAME \"Cozette\"",
            "FAMILY_NAME \"Other\"",
            "FAMILY_NAME",
        ),
        (
            "WEIGHT_NAME \"Medium\"",
            "WEIGHT_NAME \"Bold\"",
            "WEIGHT_NAME",
        ),
        ("-Cozette-Medium", "-Cozette-Bold", "XLFD boldness"),
        ("FONT_DESCENT 3", "FONT_DESCENT 4", "FONT_DESCENT"),
        ("-75-P-", "-75-M-", "XLFD spacing"),
        ("ENDFONT\n", "", "ends early"),
    ] {
        assert_mentions(&verify_with(from, to), about);
    }
}
