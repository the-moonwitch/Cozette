//! Builds fonts where every pixel of the drawings is a block of several.

use std::path::Path;

use cozette_core::{Font, Format, GlyphSet, PsfSubset, Recipe, source};
use cozette_verify::{Problem, verify_bdf, verify_otb, verify_psf};

const FORMATS: [Format; 3] = [Format::Otb, Format::Bdf, Format::Psf];

/// ASCII, and the blocks with the widest drawings and the ones that hang out the furthest.
fn drawings() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folders = [
        "glyphs/0000-basic-latin",
        "glyphs/0300-combining-diacritical-marks",
        "glyphs/2500-box-drawing",
        "glyphs/1FA70-symbols-and-pictographs-extended-a",
        "variants/bold/0000-basic-latin",
    ];
    let files = source::load(&root, &folders).unwrap();
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}

fn subset() -> PsfSubset {
    PsfSubset::parse("20-7E\n2500-257F\nclip 34\nclip 71\nclip 2500-257F").unwrap()
}

fn recipe(format: Format, bold: bool, scale: u32) -> Recipe {
    Recipe {
        bold,
        scale,
        ..Recipe::new(format)
    }
}

fn font(recipe: &Recipe, set: &GlyphSet) -> Font {
    recipe.fonts(set).unwrap().remove(0)
}

fn verify(format: Format, bytes: &[u8], expected: &Font) -> Vec<Problem> {
    match format {
        Format::Otb => verify_otb(bytes, expected),
        Format::Bdf => verify_bdf(bytes, expected),
        Format::Psf => {
            let subset = subset();
            verify_psf(bytes, expected, subset.codepoints(), subset.clipped())
        }
        _ => unreachable!(),
    }
}

#[test]
fn scaled_fonts_have_the_right_pixels_up_to_the_largest_scale() {
    let set = drawings();
    for format in FORMATS {
        for scale in [3, 4, format.max_scale().into()] {
            for bold in [false, true] {
                if bold && format == Format::Psf {
                    continue;
                }
                let recipe = recipe(format, bold, scale);
                let bytes = recipe.build(&set, &subset()).unwrap();
                assert_eq!(
                    verify(format, &bytes, &font(&recipe, &set)),
                    [],
                    "{recipe:?}"
                );
            }
        }
    }
}

#[test]
fn every_pixel_becomes_a_block_in_bold_too() {
    let set = drawings();
    for bold in [false, true] {
        let small = font(&recipe(Format::Otb, bold, 1), &set);
        for scale in 2..=Format::Otb.max_scale() {
            let large = font(&recipe(Format::Otb, bold, scale.into()), &set);
            assert!(small.glyphs.keys().eq(large.glyphs.keys()));
            let side = i32::from(scale);
            for (codepoint, glyph) in &small.glyphs {
                let scaled = &large.glyphs[codepoint];
                assert_eq!(scaled.advance(), glyph.advance() * scale);
                let mut blocks: Vec<_> = (glyph.pixels())
                    .flat_map(|(x, y)| {
                        (0..side * side).map(move |i| (x * side + i % side, y * side + i / side))
                    })
                    .collect();
                let mut pixels: Vec<_> = scaled.pixels().collect();
                blocks.sort_unstable();
                pixels.sort_unstable();
                assert_eq!(pixels, blocks, "U+{codepoint:04X} at {scale}");
            }
        }
    }
}

#[test]
fn a_different_scale_or_one_wrong_pixel_is_noticed() {
    let set = drawings();
    for format in FORMATS {
        let [three, four] = [3, 4].map(|scale| recipe(format, false, scale));
        let mut bytes = three.build(&set, &subset()).unwrap();
        assert_ne!(verify(format, &bytes, &font(&four, &set)), []);

        // One bit of a glyph, which is a ninth of a pixel in its drawing.
        let expected = font(&three, &set);
        let at = match format {
            Format::Psf => 32 + 0x41 * 39 * 3 + 20 * 3,
            Format::Bdf => {
                let text = std::str::from_utf8(&bytes).unwrap();
                let glyph = text.find("STARTCHAR uni0041\n").unwrap();
                glyph + text[glyph..].find("BITMAP\n").unwrap() + "BITMAP\n".len()
            }
            _ => {
                // The last byte of the last glyph in EBDT.
                let record = bytes[12..].chunks(16).find(|r| &r[..4] == b"EBDT").unwrap();
                let field =
                    |at: usize| u32::from_be_bytes(record[at..at + 4].try_into().unwrap()) as usize;
                field(8) + field(12) - 1
            }
        };
        match format {
            Format::Bdf => bytes[at] = if bytes[at] == b'0' { b'1' } else { b'0' },
            _ => bytes[at] ^= 0x80,
        }
        let problems = verify(format, &bytes, &expected);
        assert!(
            problems
                .iter()
                .any(|problem| problem.message.contains("pixel(s)")),
            "{format:?}: {problems:?}"
        );
    }
}
