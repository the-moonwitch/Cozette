//! Checks that every glyph suits the room Ghostty gives it.

use std::collections::BTreeMap;

use cozette_core::{
    Glyph,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    source::{self, Place},
    width::drawn_cells,
};

use crate::sources::Sources;

pub const EXCEPTIONS: &str = "width-exceptions.txt";

/// How far ink can reach out of its cell on either side.
const OVERHANG: i32 = 1;

pub fn run(sources: &Sources, exceptions: &str) -> Result<(), String> {
    let found = lint(sources, &parse(exceptions)?)?;
    for problem in found.glyphs.iter().chain(&found.stale) {
        println!("{problem}");
    }
    let mut advice = Vec::new();
    if !found.glyphs.is_empty() {
        let what = match found.glyphs.len() {
            1 => "1 drawing doesn't fit the room that terminals give it".into(),
            n => format!("{n} drawings don't fit the room that terminals give them"),
        };
        advice.push(format!(
            "{what}. \"How wide should it be?\" in CONTRIBUTING.md explains how to fix that. if a \
             glyph really can't fit, add it to {EXCEPTIONS} and say why"
        ));
    }
    if !found.stale.is_empty() {
        advice.push(format!(
            "{EXCEPTIONS} lists {} too many. take the glyphs above that don't need it out of there",
            found.stale.len(),
        ));
    }
    if !advice.is_empty() {
        return Err(advice.join("\nerror: "));
    }
    println!("every glyph fits the room that terminals give it");
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Found {
    /// Drawings that don't fit and aren't excused.
    glyphs: Vec<String>,
    /// Excuses nothing needs.
    stale: Vec<String>,
}

/// `exceptions` are codepoints with the line they're on.
fn lint(sources: &Sources, exceptions: &BTreeMap<u32, usize>) -> Result<Found, String> {
    let mut files = BTreeMap::new();
    for (path, text) in sources.files() {
        // Ligatures have to fill their cells exactly to be read at all.
        let Place::Glyph { variant, codepoint } = source::locate(path)? else {
            continue;
        };
        let glyph = source::read(text).map_err(|e| format!("{path}: {e}"))?;
        files.insert((codepoint, variant), (path, glyph));
    }
    let mut found = Found::default();
    // Whether each exception in the font is needed by any drawing of that character.
    let mut needed = BTreeMap::new();
    for ((codepoint, variant), (path, glyph)) in &files {
        if variant.is_some() && !files.contains_key(&(*codepoint, None)) {
            (found.glyphs).push(format!(
                "{path}: there's no U+{codepoint:04X} in `glyphs`, so no font will have this one"
            ));
        }
        let problems = problems(*codepoint, glyph);
        if exceptions.contains_key(codepoint) {
            *needed.entry(codepoint).or_insert(false) |= !problems.is_empty();
        } else if !problems.is_empty() {
            (found.glyphs).push(format!("{path}: {}", problems.join(". also, ")));
        }
    }
    for (codepoint, line) in exceptions {
        let why = match needed.get(codepoint) {
            Some(true) => continue,
            Some(false) => "fits now, so it doesn't need an exception anymore",
            None => "isn't in the font, so it doesn't need an exception",
        };
        (found.stale).push(format!("{EXCEPTIONS} line {line}: U+{codepoint:04X} {why}"));
    }
    Ok(found)
}

/// What's wrong with a glyph's width, in words for someone who has never seen this before.
fn problems(codepoint: u32, glyph: &Glyph) -> Vec<String> {
    let cells = drawn_cells(codepoint);
    // Nothing ever draws control characters.
    let Some(&most) = cells.last() else {
        return Vec::new();
    };
    let cell = i32::from(CELL_WIDTH);
    let mut problems = Vec::new();

    let advance = glyph.advance();
    if !cells.iter().any(|cells| cells * CELL_WIDTH == advance) {
        let wanted = match cells {
            [0] => "it goes on top of the character before it and takes up no room of its own, so \
                    there should be nothing between the bars, and the ink goes to the left of them"
                .into(),
            [1, 2] => format!(
                "terminals give it 1 cell, or 2 when there's a space after it, so it should be \
                 {cell} or {}",
                2 * cell
            ),
            _ => format!(
                "terminals give it {}, so it should be {}",
                count(most.into(), "cell"),
                most * CELL_WIDTH
            ),
        };
        problems.push(format!(
            "the bars are {} apart, but {wanted}",
            count(advance.into(), "pixel")
        ));
    }

    // Marks are drawn over the cell before them.
    let (start, end, place) = match i32::from(most) * cell {
        0 => (-cell, 0, "the cell before it, where it's drawn"),
        room => (0, room, "its room"),
    };
    let left = i32::from(glyph.left());
    let right = left + i32::from(glyph.width());
    let over = [(start - left, "left"), (right - end, "right")];
    for (over, side) in over {
        if !glyph.is_blank() && over > OVERHANG {
            problems.push(format!(
                "the ink reaches {over} pixels past the {side} side of {place}, and only \
                 {OVERHANG} is fine"
            ));
        }
    }

    let (above, below) = (
        i32::from(glyph.top()) + 1 - i32::from(ASCENT),
        glyph.height() as i32 - i32::from(glyph.top()) - 1 - i32::from(DESCENT),
    );
    for (over, side) in [(above, "top"), (below, "bottom")] {
        if !glyph.is_blank() && over > 0 {
            problems.push(format!(
                "the ink reaches {} past the {side} of the line. a line has {ASCENT} rows down to \
                 the one with the `+`, and {DESCENT} below it",
                count(over as usize, "pixel")
            ));
        }
    }
    problems
}

fn count(n: usize, what: &str) -> String {
    let plural = if n == 1 { "" } else { "s" };
    format!("{n} {what}{plural}")
}

/// Reads the exceptions: a hex codepoint or inclusive `first-last` range on each line, then the
/// reason. Lines that start with `#` are comments.
fn parse(text: &str) -> Result<BTreeMap<u32, usize>, String> {
    let mut exceptions = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let fail = |what: &str| format!("{EXCEPTIONS} line {}: {what}", index + 1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (range, reason) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let codepoints = source::codepoints(range).map_err(fail)?;
        if reason.trim().is_empty() {
            return Err(fail(
                "say why this can't fit, after the codepoint and a space",
            ));
        }
        for codepoint in codepoints {
            if exceptions.insert(codepoint, index + 1).is_some() {
                return Err(fail(&format!("U+{codepoint:04X} is already listed")));
            }
        }
    }
    Ok(exceptions)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything wrong with a glyph that has ink from column `first` to `last`.
    fn problems(c: char, advance: u8, first: i32, last: i32) -> Vec<String> {
        let glyph = Glyph::from_pixels(advance, &[(first, 0), (last, 0)]).unwrap();
        super::problems(c.into(), &glyph)
    }

    #[test]
    fn ink_can_reach_one_pixel_out_of_the_room_there_is() {
        for (c, advance, first, last) in [
            ('A', 6, -1, 6),
            ('あ', 12, -1, 12),
            // Reaches into the space after it, whatever the bars say.
            ('①', 12, -1, 12),
            ('\u{E0A0}', 6, -1, 12),
            ('\u{301}', 0, -7, 0),
        ] {
            assert_eq!(problems(c, advance, first, last), [""; 0], "{c:?}");
            for (first, last, side) in [(first - 1, last, "left"), (first, last + 1, "right")] {
                let found = problems(c, advance, first, last);
                let [problem] = &found[..] else {
                    panic!("{c:?}: {found:?}");
                };
                let expected = format!("reaches 2 pixels past the {side}");
                assert!(problem.contains(&expected), "{c:?}: {problem}");
            }
        }
    }

    #[test]
    fn bars_have_to_match_the_cells() {
        for (c, advance, expected) in [
            ('A', 7, "1 cell, so it should be 6"),
            ('あ', 6, "2 cells, so it should be 12"),
            ('①', 9, "should be 6 or 12"),
            ('\u{301}', 6, "nothing between the bars"),
        ] {
            let blank = Glyph::from_pixels(advance, &[]).unwrap();
            let found = super::problems(c.into(), &blank);
            assert!(
                matches!(&found[..], [problem] if problem.contains(expected)),
                "{c:?}: {found:?}"
            );
        }
        // Drawn like a letter, a mark would end up next to the one it belongs to.
        assert_eq!(problems('\u{301}', 0, 1, 3).len(), 1);
        // Squeezing the bars together isn't enough to make a wide drawing fit.
        assert_eq!(problems('℡', 12, 1, 11).len(), 2);
        assert_eq!(problems('℡', 6, 1, 11).len(), 1);
        assert_eq!(problems('\t', 7, 0, 20), [""; 0]);
    }

    #[test]
    fn ink_has_to_stay_inside_the_line() {
        let problems = |rows: [i32; 2]| {
            let glyph = Glyph::from_pixels(6, &rows.map(|y| (0, y))).unwrap();
            super::problems('A'.into(), &glyph)
        };
        assert_eq!(problems([-3, 9]), [""; 0]);
        for (rows, expected) in [
            ([-3, 10], "1 pixel past the top"),
            ([-5, 9], "2 pixels past the bottom"),
        ] {
            let found = problems(rows);
            assert!(
                matches!(&found[..], [problem] if problem.contains(expected)),
                "{found:?}"
            );
        }
    }

    #[test]
    fn variants_need_a_glyph_to_replace() {
        let sources = Sources::from_files([("variants/alt/a/0041.txt", "+......+\n")]);
        let found = lint(&sources, &BTreeMap::new()).unwrap();
        assert!(found.glyphs[0].contains("there's no U+0041"), "{found:?}");
    }

    #[test]
    fn exceptions_have_to_be_needed_by_some_drawing() {
        let (fits, wide) = ("+......+\n", "+......+.#\n");
        let sources = Sources::from_files([
            ("glyphs/a/0041.txt", fits),
            ("variants/alt/a/0041.txt", wide),
            ("glyphs/a/0042.txt", fits),
            ("glyphs/a/0043.txt", wide),
        ]);
        let found = lint(&sources, &parse("# hi\n41-42 why not\n44 gone").unwrap()).unwrap();
        assert_eq!(found.glyphs.len(), 1);
        assert!(found.glyphs[0].starts_with("glyphs/a/0043.txt: the ink"));
        assert_eq!(
            found.stale,
            [
                "width-exceptions.txt line 2: U+0042 fits now, so it doesn't need an exception \
                 anymore",
                "width-exceptions.txt line 3: U+0044 isn't in the font, so it doesn't need an \
                 exception",
            ]
        );
    }

    #[test]
    fn mistakes_in_the_exceptions_are_reported() {
        for (text, expected) in [
            ("\n41", "line 2: say why"),
            ("41 \t", "line 1: say why"),
            ("zz because", "expected a codepoint"),
            ("42-41 because", "backwards"),
            (
                "41-43 because\n42 because",
                "line 2: U+0042 is already listed",
            ),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains(expected), "{text:?}: {error}");
        }
    }
}
