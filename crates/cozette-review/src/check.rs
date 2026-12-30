use std::collections::BTreeSet;

use cozette_core::{GlyphMap, font::CELL_WIDTH, glyph_set::GlyphSet, width::cells};

use crate::{Entries, Review, State};

/// Everything that keeps `current`, the font as it is in the source, from being fully reviewed.
/// Empty means every glyph is either untouched and fine, or exactly what was approved.
pub fn check(baseline: &GlyphSet, current: &GlyphSet, review: &Review) -> Vec<String> {
    let (no_glyphs, no_entries) = (GlyphMap::new(), Entries::new());
    let mut problems = Vec::new();
    let variants: BTreeSet<_> = (baseline.variants.keys())
        .chain(current.variants.keys())
        .chain(review.variants.keys())
        .collect();
    for variant in std::iter::once(None).chain(variants.into_iter().map(Some)) {
        let [old, new] = [baseline, current].map(|font| match variant {
            Some(name) => font.variants.get(name).unwrap_or(&no_glyphs),
            None => &font.base,
        });
        let entries = (review.section(variant.map(String::as_str))).unwrap_or(&no_entries);
        let codepoints: BTreeSet<_> = (old.keys())
            .chain(new.keys())
            .chain(entries.keys())
            .collect();
        for codepoint in codepoints {
            let mut problem = |what: &str| {
                let place = variant.map(|name| format!("[{name}] ")).unwrap_or_default();
                problems.push(format!("{place}U+{codepoint:04X}: {what}"));
            };
            let (new, entry) = (new.get(codepoint), entries.get(codepoint));
            let Some(old) = old.get(codepoint) else {
                if new.is_some() {
                    problem("is in the font, but not in the baseline");
                }
                if entry.is_some() {
                    problem("has a review entry, but isn't in the baseline");
                }
                continue;
            };
            if new.is_none() {
                problem("is in the baseline, but missing from the font");
            }
            match entry.map(|entry| &entry.state) {
                None => problem("hasn't been reviewed"),
                Some(State::Proposed(_)) => problem("has a proposal waiting for review"),
                Some(State::Rejected(_)) => problem("was rejected and needs a new proposal"),
                Some(State::Ok) => {
                    let expected = cells(*codepoint).map(|cells| cells * CELL_WIDTH);
                    let explained = entry.is_some_and(|entry| !entry.reason.trim().is_empty());
                    if let Some(expected) = expected
                        && old.advance() != expected
                        && !explained
                    {
                        problem(&format!(
                            "is ok with advance {} instead of {expected}, but has no reason",
                            old.advance()
                        ));
                    }
                }
                Some(State::Approved(approved)) => {
                    if new.is_some_and(|new| new != approved) {
                        problem(if new == Some(old) {
                            "has an approved proposal that isn't in the font yet"
                        } else {
                            "is different from the proposal that was approved"
                        });
                    }
                    continue;
                }
            }
            if new.is_some_and(|new| new != old) {
                problem("was changed without an approved proposal");
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use cozette_core::Glyph;

    use super::*;
    use crate::Entry;

    fn glyph(advance: u8, x: i32) -> Glyph {
        Glyph::from_pixels(advance, &[(x, 0)]).unwrap()
    }

    fn entry(state: State) -> Entry {
        Entry {
            state,
            rejections: 0,
            reason: String::new(),
            note: String::new(),
        }
    }

    /// A reviewed font with nothing wrong: one ok glyph, one approved change, one variant glyph.
    fn settled() -> (GlyphSet, GlyphSet, Review) {
        let baseline = GlyphSet {
            base: [(0x41, glyph(6, 0)), (0x42, glyph(6, 1))].into(),
            variants: [("alt".into(), [(0x41, glyph(6, 2))].into())].into(),
        };
        let mut current = baseline.clone();
        current.base.insert(0x42, glyph(6, 3));
        let review = Review {
            comments: Vec::new(),
            base: [
                (0x41, entry(State::Ok)),
                (0x42, entry(State::Approved(glyph(6, 3)))),
            ]
            .into(),
            variants: [("alt".into(), [(0x41, entry(State::Ok))].into())].into(),
        };
        (baseline, current, review)
    }

    fn problems(change: impl FnOnce(&mut GlyphSet, &mut GlyphSet, &mut Review)) -> Vec<String> {
        let (mut baseline, mut current, mut review) = settled();
        change(&mut baseline, &mut current, &mut review);
        check(&baseline, &current, &review)
    }

    #[test]
    fn a_settled_font_has_no_problems() {
        assert_eq!(problems(|_, _, _| {}), [""; 0]);
    }

    #[test]
    fn unreviewed_glyphs() {
        let found = problems(|_, _, review| {
            review.base.remove(&0x41);
            review.variants.clear();
        });
        assert_eq!(
            found,
            [
                "U+0041: hasn't been reviewed",
                "[alt] U+0041: hasn't been reviewed"
            ]
        );
    }

    #[test]
    fn ok_with_an_unexpected_advance_needs_a_reason() {
        let odd = |codepoint, advance, reason: &str| {
            problems(|baseline, current, review| {
                for font in [baseline, current] {
                    font.base.insert(codepoint, glyph(advance, 0));
                }
                let mut entry = entry(State::Ok);
                entry.reason = reason.into();
                review.base.insert(codepoint, entry);
            })
        };
        let complaint = "U+4E00: is ok with advance 6 instead of 12, but has no reason";
        assert_eq!(odd(0x4E00, 6, ""), [complaint]);
        assert_eq!(odd(0x4E00, 6, " "), [complaint]);
        assert_eq!(odd(0x4E00, 6, "drawn narrow on purpose"), [""; 0]);
        assert_eq!(odd(0x4E00, 12, ""), [""; 0]);
        // Control characters have no expected width.
        assert_eq!(odd(0x09, 7, ""), [""; 0]);
    }

    #[test]
    fn open_entries() {
        let with = |state: fn(Glyph) -> State| {
            problems(|_, current, review| {
                current.base.insert(0x42, glyph(6, 1));
                review.base.insert(0x42, entry(state(glyph(6, 3))));
            })
        };
        assert_eq!(
            with(State::Proposed),
            ["U+0042: has a proposal waiting for review"]
        );
        assert_eq!(
            with(State::Rejected),
            ["U+0042: was rejected and needs a new proposal"]
        );
    }

    #[test]
    fn changes_without_approval() {
        let changed = "U+0042: was changed without an approved proposal";
        for (state, also) in [
            (State::Ok, None),
            (
                State::Proposed(glyph(6, 3)),
                Some("U+0042: has a proposal waiting for review"),
            ),
        ] {
            let found = problems(|_, _, review| {
                review.base.insert(0x42, entry(state));
            });
            let expected: Vec<_> = also.into_iter().chain([changed]).collect();
            assert_eq!(found, expected);
        }
        // Same pixels, different advance.
        let found = problems(|_, current, _| {
            current.base.insert(0x41, glyph(7, 0));
        });
        assert_eq!(found, ["U+0041: was changed without an approved proposal"]);
    }

    #[test]
    fn approvals_only_cover_their_exact_proposal() {
        let with = |now: Glyph| {
            problems(|_, current, _| {
                current.base.insert(0x42, now);
            })
        };
        assert_eq!(
            with(glyph(6, 4)),
            ["U+0042: is different from the proposal that was approved"]
        );
        assert_eq!(
            with(glyph(6, 1)),
            ["U+0042: has an approved proposal that isn't in the font yet"]
        );
    }

    #[test]
    fn missing_new_and_stale_glyphs() {
        let found = problems(|_, current, review| {
            current.base.remove(&0x41);
            current.base.insert(0x43, glyph(6, 0));
            review.base.insert(0x44, entry(State::Ok));
            current.variants.clear();
        });
        assert_eq!(
            found,
            [
                "U+0041: is in the baseline, but missing from the font",
                "U+0043: is in the font, but not in the baseline",
                "U+0044: has a review entry, but isn't in the baseline",
                "[alt] U+0041: is in the baseline, but missing from the font",
            ]
        );
    }
}
