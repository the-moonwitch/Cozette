//! Builds fonts from the real drawings of ASCII and every ligature.

use std::{fs, path::Path};

use cozette_core::{Format, Glyph, GlyphSet, PsfSubset, Recipe, font::Weight, source};
use cozette_verify::{Expected, Problem, verify_otb, verify_otf, verify_ttf, verify_woff2};

const FORMATS: [Format; 4] = [Format::Otb, Format::Ttf, Format::Otf, Format::Woff2];

fn drawings() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for folder in ["glyphs/0000-basic-latin", "ligatures"] {
        for entry in fs::read_dir(root.join(folder)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{folder}/{name}");
            let text = fs::read_to_string(root.join(&path)).unwrap();
            files.push((path, text));
        }
    }
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}

fn recipe(format: Format) -> Recipe {
    Recipe {
        ligatures: true,
        ..Recipe::new(format)
    }
}

fn build(recipe: &Recipe, set: &GlyphSet) -> (Vec<u8>, Expected) {
    let font = recipe.font(set).unwrap();
    let bytes = recipe.build(set, &PsfSubset::default()).unwrap();
    let expected = Expected {
        family: font.family,
        bold: font.weight == Weight::Bold,
        scale: font.scale,
        glyphs: font.glyphs,
        ligatures: font.ligatures,
    };
    (bytes, expected)
}

fn verify(format: Format, bytes: &[u8], expected: &Expected) -> Vec<Problem> {
    match format {
        Format::Otb => verify_otb(bytes, expected),
        Format::Ttf => verify_ttf(bytes, expected),
        Format::Otf => verify_otf(bytes, expected),
        Format::Woff2 => verify_woff2(bytes, expected),
        Format::Bdf | Format::Psf => unreachable!(),
    }
}

#[track_caller]
fn assert_mentions(problems: &[Problem], text: &str) {
    let found = problems.iter().any(|p| p.to_string().contains(text));
    assert!(found, "nothing about {text:?} in {problems:?}");
}

#[test]
fn every_ligature_works_in_every_format_and_style() {
    let set = drawings();
    assert!(set.ligatures.contains_key(&vec![0x2D, 0x3E]));
    for format in FORMATS {
        for (bold, doubled) in [(false, false), (true, false), (false, true), (true, true)] {
            let recipe = Recipe {
                bold,
                doubled,
                ..recipe(format)
            };
            let (bytes, expected) = build(&recipe, &set);
            assert_eq!(expected.ligatures.len(), set.ligatures.len());
            assert_eq!(verify(format, &bytes, &expected), [], "{recipe:?}");
        }
    }
}

#[test]
fn a_longer_ligature_goes_before_a_shorter_one() {
    let mut set = drawings();
    for length in [2, 3] {
        let ink: Vec<_> = (0..6 * length).map(|x| (x, length)).collect();
        let bar = Glyph::from_pixels(6 * length as u8, &ink).unwrap();
        set.ligatures.insert(vec![0x3D; length as usize], bar);
    }
    let (bytes, expected) = build(&recipe(Format::Ttf), &set);
    assert_eq!(verify_ttf(&bytes, &expected), []);
}

#[test]
fn a_wrong_pixel_in_a_ligature_is_noticed() {
    let set = drawings();
    for format in FORMATS {
        let (bytes, mut expected) = build(&recipe(format), &set);
        let parts = expected.ligatures.get_mut(&vec![0x2D, 0x3E]).unwrap();
        parts[1] = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let problems = verify(format, &bytes, &expected);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_mentions(&problems, "in ->, U+003E");
    }
}

#[test]
fn ligatures_have_to_be_there_exactly_when_they_should() {
    let set = drawings();
    for format in FORMATS {
        let (with, wants_some) = build(&recipe(format), &set);
        let (without, wants_none) = build(&Recipe::new(format), &set);
        assert_eq!(verify(format, &without, &wants_none), []);
        assert_mentions(&verify(format, &with, &wants_none), "GSUB");
        assert_mentions(
            &verify(format, &without, &wants_some),
            "-> doesn't become a ligature",
        );
    }
}

#[test]
fn pieces_of_longer_operators_have_to_stay_plain() {
    let (mut bytes, expected) = build(&recipe(Format::Ttf), &drawings());
    let u16_at = |bytes: &[u8], at| usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]));
    let record = 12
        + bytes[12..]
            .chunks(16)
            .position(|r| &r[..4] == b"GSUB")
            .unwrap()
            * 16;
    let gsub = u16_at(&bytes, record + 8) << 16 | u16_at(&bytes, record + 10);
    let list = gsub + u16_at(&bytes, gsub + 8);
    let rules = list + u16_at(&bytes, list + 2);
    // The first two rules of every three say when not to. This puts the third in their place.
    for index in 0..u16_at(&bytes, rules + 4) {
        let offset = |index| rules + 6 + 2 * index;
        let swaps = offset(index / 3 * 3 + 2);
        bytes.copy_within(swaps..swaps + 2, offset(index));
    }
    let problems = verify_ttf(&bytes, &expected);
    for run in ["<=>", "->>", "|=>", "!==", "==>"] {
        let found = problems
            .iter()
            .any(|p| p.message.starts_with(&format!("{run} changes")));
        assert!(found, "{run}");
    }
}
