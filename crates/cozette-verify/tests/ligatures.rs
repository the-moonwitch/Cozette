//! Builds fonts from the real drawings of ASCII and every ligature.

use std::path::Path;

use cozette_core::{Font, Format, Glyph, GlyphSet, PsfSubset, Recipe, source};
use cozette_verify::{Problem, verify_otb, verify_otf, verify_ttc, verify_ttf, verify_woff2};

/// The ones with a single font in them.
const FORMATS: [Format; 4] = [Format::Otb, Format::Ttf, Format::Otf, Format::Woff2];

fn drawings() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = source::load(&root, &["glyphs/0000-basic-latin", "ligatures"]).unwrap();
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}

fn recipe(format: Format) -> Recipe {
    Recipe {
        ligatures: true,
        ..Recipe::new(format)
    }
}

fn build_all(recipe: &Recipe, set: &GlyphSet) -> (Vec<u8>, Vec<Font>) {
    let bytes = recipe.build(set, &PsfSubset::default()).unwrap();
    (bytes, recipe.fonts(set).unwrap())
}

fn build(recipe: &Recipe, set: &GlyphSet) -> (Vec<u8>, Font) {
    let (bytes, mut expected) = build_all(recipe, set);
    assert_eq!(expected.len(), 1);
    (bytes, expected.remove(0))
}

fn verify(format: Format, bytes: &[u8], expected: &Font) -> Vec<Problem> {
    match format {
        Format::Otb => verify_otb(bytes, expected),
        Format::Ttf => verify_ttf(bytes, expected),
        Format::Otf => verify_otf(bytes, expected),
        Format::Woff2 => verify_woff2(bytes, expected),
        Format::Bdf | Format::Psf | Format::Flf | Format::Ttc => unreachable!(),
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
        for (bold, scale) in [(false, 1), (true, 1), (false, 2), (true, 2), (true, 3)] {
            if scale != 1 && format.is_vector() {
                continue;
            }
            let recipe = Recipe {
                bold,
                scale,
                ..recipe(format)
            };
            let (bytes, expected) = build(&recipe, &set);
            assert_eq!(expected.ligatures.len(), set.ligatures.len());
            assert_eq!(verify(format, &bytes, &expected), [], "{recipe:?}");
        }
    }
}

#[test]
fn a_collection_has_both_weights_and_shares_what_is_the_same() {
    let set = drawings();
    let (bytes, expected) = build_all(&recipe(Format::Ttc), &set);
    assert_eq!(
        expected.iter().map(Font::is_bold).collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(verify_ttc(&bytes, &expected), []);
    let apart = [false, true].map(|bold| {
        let recipe = Recipe {
            bold,
            ..recipe(Format::Ttf)
        };
        build(&recipe, &set).0.len()
    });
    assert!(bytes.len() < apart.iter().sum());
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
