mod common;

use std::path::Path;

use common::{assert_blames, assert_mentions, expected, glyph};
use cozette_core::{Font, Format, GlyphSet, PsfSubset, Recipe, source};
use cozette_verify::{Problem, verify_flf};

/// Space, A, a wide letter, a shade and a line. Everything else that's required is empty.
fn file() -> String {
    let mut text = String::from("flf2a$ 4 3 6 -1 2 0 2 4\nCozette Regular\n\n");
    let empty = "@\n@\n@\n@@\n";
    for codepoint in 32..=126 + 7 {
        text += match codepoint {
            32 => "$$$@\n$$$@\n$$$@\n$$$@@\n",
            65 => "   @\n   @\n▀▝ @\n   @@\n",
            _ => empty,
        };
    }
    text += "0x0000\n█  @\n   @\n   @\n   @@\n";
    text += "0x00E6\n    @\n    @\n▖  ▗@\n    @@\n";
    text += "0x2502\n ▐ @\n ▐ @\n ▐ @\n ▐ @@\n";
    text += "0x2592\n▚▚▚@\n▚▚▚@\n▚▚▚@\n▚▚▚@@\n";
    text
}

fn wanted() -> Font {
    let line: Vec<_> = (-3..10).map(|y| (3, y)).collect();
    let shade = (-3..10).flat_map(|y: i32| (0..6).map(move |x| (x, y)));
    // ▚ starts with its top left pixel at the top of a line.
    let shade: Vec<_> = shade
        .filter(|&(x, y)| (x + y.div_euclid(2)) % 2 != 0)
        .collect();
    expected(
        [
            (
                0,
                glyph(
                    6,
                    &[
                        (0, 11),
                        (1, 11),
                        (0, 10),
                        (1, 10),
                        (0, 9),
                        (1, 9),
                        (0, 8),
                        (1, 8),
                    ],
                ),
            ),
            (7, glyph(6, &[(0, 0)])),
            (32, glyph(6, &[])),
            (
                65,
                glyph(6, &[(0, 3), (1, 3), (0, 2), (1, 2), (3, 3), (3, 2)]),
            ),
            (0xE6, glyph(6, &[(-1, 1), (-1, 0), (6, 1), (6, 0)])),
            (0x2502, glyph(6, &line)),
            (0x2592, glyph(6, &shade)),
        ]
        .into(),
    )
}

fn verify(text: &str) -> Vec<Problem> {
    verify_flf(text.as_bytes(), &wanted())
}

#[track_caller]
fn replaced(old: &str, new: &str) -> Vec<Problem> {
    let text = file();
    assert_eq!(text.matches(old).count(), 1, "{old}");
    verify(&text.replace(old, new))
}

#[test]
fn good_font_passes() {
    assert_eq!(verify(&file()), []);
}

#[test]
fn glyph_mistakes_are_blamed_on_the_glyph() {
    assert_blames(&replaced("▀▝ @", "▀▘ @"), 65, "moved pixels");
    assert_blames(&replaced("▀▝ @", "▘▝ @"), 65, "lost pixels");
    assert_blames(&replaced("▀▝ @", "▀▝▗@"), 65, "gained pixels");
    assert_blames(&replaced("▀▝ @", "▀▝@"), 65, "uneven lines");
    assert_blames(&replaced("▀▝ @", "▀▝$@"), 65, "a hardblank between pixels");
    assert_blames(&replaced("▀▝ @", "▀▝x@"), 65, "not a block");
    assert_mentions(&replaced("0x2502", "0x2503"), "U+2502: missing");
    // Only the filling above the cell.
    let gap = file().replacen("▐ @", "▗ @", 1);
    assert_blames(&verify(&gap), 0x2502, "a gap between lines");
    let gap = file().replacen("▚▚▚@", "▗▗▗@", 1);
    assert_blames(&verify(&gap), 0x2592, "a gap between shades");
    let soft = file().replace("$$$@", "   @");
    assert_blames(&verify(&soft), 32, "a space that can vanish");
    let filled = file().replacen("@\n@\n@\n@@\n", "█@\n█@\n█@\n█@@\n", 1);
    assert_blames(&verify(&filled), 33, "an unexpected character");

    let header = "2 0 2 4\n";
    let more = file().replace(header, "2 0 2 5\n");
    let bell = format!("{more}0x0007\n   @\n   @\n▖  @\n   @@\n");
    assert_blames(&verify(&bell), 7, "a control character");
    let twice = format!("{more}0x0041\n   @\n   @\n▀▝ @\n   @@\n");
    assert_blames(&verify(&twice), 65, "a second A");
}

#[test]
fn file_mistakes_are_noticed() {
    for (old, new, problem) in [
        ("flf2a", "tlf2a", "signature"),
        ("flf2a$", "flf2a#", "Hardblank"),
        ("$ 4 3 6", "$ 4 3 7", "Max_Length"),
        ("$ 4 3 6", "$ 4 2 6", "pixel(s)"),
        ("$ 4 3 6", "$ 4 5 6", "baseline"),
        ("-1 2 0 2 4", "0 2 0 2 4", "Old_Layout"),
        ("-1 2 0 2 4", "-1 2 1 2 4", "Print_Direction"),
        ("-1 2 0 2 4", "-1 2 0 66 4", "full width"),
        ("-1 2 0 2 4", "-1 2 0 0 4", "lose pixels"),
        ("-1 2 0 2 4", "-1 2 0 1 4", "lose pixels"),
        ("-1 2 0 2 4", "-1 2 0 2 3", "Codetag_Count"),
        ("-1 2 0 2 4", "-1 2 0 2", "7 numbers"),
        ("-1 2 0 2 4", "-1 1 0 2 4", "not a readable"),
        ("Cozette Regular", "Cozette Bold", "first comment"),
        ("0x00E6", "-1", "code tag"),
        ("0x00E6", "0346", "code tag"),
        ("0x00E6", "0xD800", "code tag"),
        ("▀▝ @", "▀▝ @@", "should end"),
        ("▀▝ @", "▀▝ ", "should end"),
    ] {
        assert_mentions(&replaced(old, new), problem);
    }
    let text = file();
    assert_mentions(&verify(text.trim_end()), "doesn't end");
    assert_mentions(
        &verify(&text.replace("@@\n0x2592", "0x2592")),
        "not a readable",
    );
    let cut = text.strip_suffix("▚▚▚@@\n").unwrap();
    assert_mentions(&verify(cut), "ends early");
}

fn drawings() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = source::load(&root, &source::FOLDERS).unwrap();
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}

fn built(set: &GlyphSet, recipe: &Recipe) -> (String, Font) {
    let bytes = recipe.build(set, &PsfSubset::default()).unwrap();
    let font = recipe.fonts(set).unwrap().remove(0);
    assert_eq!(verify_flf(&bytes, &font), [], "{recipe:?}");
    (String::from_utf8(bytes).unwrap(), font)
}

#[test]
fn the_whole_font_has_the_right_pixels() {
    let set = drawings();
    for bold in [false, true] {
        for scale in [1, 2, 3] {
            built(
                &set,
                &Recipe {
                    bold,
                    scale,
                    ..Recipe::new(Format::Flf)
                },
            );
        }
    }
}

#[test]
fn ranges_leave_the_required_characters_empty() {
    let set = drawings();
    let mut recipe = Recipe::new(Format::Flf);
    for ranges in [
        vec![(0x41, 0x42)],
        vec![(0x2500, 0x257F)],
        vec![(0x1F600, 0x1F600)],
    ] {
        recipe.ranges = Some(ranges);
        built(&set, &recipe);
    }
}

#[test]
fn one_wrong_pixel_in_any_line_is_noticed() {
    let set = drawings();
    let recipe = Recipe {
        ranges: Some(vec![(0x20, 0x24F), (0x2580, 0x2588)]),
        ..Recipe::new(Format::Flf)
    };
    let (text, font) = built(&set, &recipe);
    for (at, _) in text.match_indices('█').step_by(7) {
        // ▇ isn't one of the blocks, and ▆ only lacks the top two pixels.
        let wrong = format!("{}▆{}", &text[..at], &text[at + '█'.len_utf8()..]);
        let problems = verify_flf(wrong.as_bytes(), &font);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_mentions(&problems, "missing pixel(s)");
    }
}

#[test]
fn drawings_that_leave_the_line_make_it_taller() {
    for (pixel, lines) in [((2, 12), "5 4"), ((2, 40), "12 11"), ((2, -5), "5 3")] {
        let font = Font::new(
            "Cozette",
            [
                (65, glyph(6, &[(2, 0), pixel])),
                (0x2502, glyph(6, &[(3, -3), (3, 9)])),
            ]
            .into(),
        );
        let bytes = cozette_core::build(
            std::slice::from_ref(&font),
            Format::Flf,
            &PsfSubset::default(),
        );
        let bytes = bytes.unwrap();
        assert_eq!(verify_flf(&bytes, &font), []);
        assert!(bytes.starts_with(format!("flf2a$ {lines} ").as_bytes()));
    }
}
