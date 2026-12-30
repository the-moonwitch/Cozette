//! Checks ligatures by shaping text the way programs do, with a port of HarfBuzz.

use std::collections::BTreeSet;

use cozette_core::Glyph;
use rustybuzz::UnicodeBuffer;
use ttf_parser::{Face, GlyphId};

use crate::{Expected, Report};

/// Characters that operators are made of. A ligature may not show up next to any of these. Kept
/// apart from the writer's list, so that a character lost there is noticed.
const OPERATORS: &str = "!#$%&*+-./:<=>?@\\^|~";

/// `check` compares the glyph that's drawn for a character of a ligature with its drawing.
pub fn check_ligatures(
    face: &Face,
    expected: &Expected,
    report: &mut Report,
    mut check: impl FnMut(&mut Report, u32, GlyphId, &Glyph),
) {
    let has_rules = face.raw_face().table(ttf_parser::Tag::from_bytes(b"GSUB"));
    if expected.ligatures.is_empty() {
        if has_rules.is_some() {
            report.file("there is a GSUB table, but the font shouldn't have ligatures");
        }
        return;
    }
    let shaper = rustybuzz::Face::from_face(face.clone());
    let shape = |text: &[char]| {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(&text.iter().collect::<String>());
        let shaped = rustybuzz::shape(&shaper, &[], buffer);
        let ids = shaped.glyph_infos().iter().map(|info| info.glyph_id as u16);
        ids.map(GlyphId).collect::<Vec<_>>()
    };
    let plain = |text: &[char]| -> Vec<GlyphId> {
        (text.iter())
            .map(|&c| face.glyph_index(c).unwrap_or_default())
            .collect()
    };

    let mut ligatures = BTreeSet::new();
    for (codepoints, parts) in &expected.ligatures {
        let text: Vec<char> = codepoints
            .iter()
            .copied()
            .filter_map(char::from_u32)
            .collect();
        let name: String = text.iter().collect();
        let glyphs = shape(&text);
        if glyphs.len() != parts.len() || glyphs == plain(&text) {
            report.file(format!("{name} doesn't become a ligature"));
            continue;
        }
        let known = report.problems.len();
        for ((&codepoint, &glyph), part) in codepoints.iter().zip(&glyphs).zip(parts) {
            check(report, codepoint, glyph, part);
        }
        for problem in &mut report.problems[known..] {
            *problem = crate::Problem {
                message: format!("in {name}, {problem}"),
                codepoint: None,
            };
        }
        ligatures.insert(text);
    }

    // Every run of operators around that length, and what each should look like in a word.
    let operators: Vec<char> = (OPERATORS.chars())
        .filter(|&c| face.glyph_index(c).is_some())
        .collect();
    let mut runs: BTreeSet<Vec<char>> = BTreeSet::new();
    let mut longer = vec![Vec::new()];
    for _ in 0..3 {
        longer = (longer.iter())
            .flat_map(|run| operators.iter().map(|&c| [&run[..], &[c]].concat()))
            .collect();
        runs.extend(longer.iter().cloned());
    }
    for text in &ligatures {
        runs.insert(text.clone());
        for &c in &operators {
            runs.insert([&[c], &text[..]].concat());
            runs.insert([&text[..], &[c]].concat());
        }
    }
    for run in runs {
        let is_ligature = ligatures.contains(&run);
        let text = [&['x'], &run[..], &['x']].concat();
        let replaced = shape(&text) != plain(&text);
        if replaced != is_ligature {
            let run: String = run.iter().collect();
            let what = if replaced {
                "changes"
            } else {
                "is no ligature"
            };
            report.file(format!("{run} {what} between letters"));
        }
    }
}
