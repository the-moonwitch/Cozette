use std::collections::BTreeSet;

use cozette_core::{GlyphMap, font::CELL_WIDTH, glyph_set::GlyphSet, width::drawn_cells};

use crate::{Entries, Proposal, Review, State};

/// Everything that keeps `current`, the font as it is in the source, from being fully reviewed.
/// Empty means every glyph is either untouched and fine, or exactly what was approved, and that
/// nothing was added or removed without approval.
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
            let (old, new) = (old.get(codepoint), new.get(codepoint));
            let entry = entries.get(codepoint);
            let state = entry.map(|entry| &entry.state);
            match (state, old) {
                (None, Some(_)) => problem("hasn't been reviewed"),
                (None, None) => {}
                (Some(State::Ok), None) => {
                    problem("is ok, but isn't in the baseline, so it needs a proposal");
                }
                (Some(State::Ok), Some(old)) => {
                    let expected: Vec<_> = (drawn_cells(*codepoint).iter())
                        .map(|cells| cells * CELL_WIDTH)
                        .collect();
                    let explained = entry.is_some_and(|entry| !entry.reason.trim().is_empty());
                    if !expected.is_empty() && !expected.contains(&old.advance()) && !explained {
                        let expected: Vec<_> = expected.iter().map(u8::to_string).collect();
                        problem(&format!(
                            "is ok with advance {} instead of {}, but has no reason",
                            old.advance(),
                            expected.join(" or ")
                        ));
                    }
                }
                (Some(state), None) if state.proposal() == Some(&Proposal::Remove) => {
                    problem("has a proposal to remove it, but isn't in the baseline");
                }
                (Some(State::Proposed(_)), _) => problem("has a proposal waiting for review"),
                (Some(State::Rejected(_)), Some(_)) => {
                    problem("was rejected and needs a new proposal");
                }
                (Some(State::Rejected(_)), None) => {
                    problem("was rejected, so propose something else or delete its line");
                }
                (Some(State::Approved(_)), _) => {}
            }

            let wanted = match state {
                Some(State::Approved(Proposal::Draw(glyph))) => Some(glyph),
                Some(State::Approved(Proposal::Remove)) => None,
                _ => old,
            };
            if new == wanted {
                continue;
            }
            problem(match (state, old, new) {
                (Some(State::Approved(Proposal::Remove)), Some(_), _) => {
                    "has an approved removal, but is still in the font"
                }
                (_, Some(_), None) => "is in the baseline, but missing from the font",
                (Some(State::Approved(Proposal::Draw(_))), ..) if new == old => {
                    "has an approved proposal that isn't in the font yet"
                }
                (Some(State::Approved(Proposal::Draw(_))), ..) => {
                    "is different from the proposal that was approved"
                }
                (_, None, _) => "is in the font, but not in the baseline",
                _ => "was changed without an approved proposal",
            });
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

    fn draw(advance: u8, x: i32) -> Proposal {
        Proposal::Draw(glyph(advance, x))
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
            ..GlyphSet::default()
        };
        let mut current = baseline.clone();
        current.base.insert(0x42, glyph(6, 3));
        let review = Review {
            comments: Vec::new(),
            base: [
                (0x41, entry(State::Ok)),
                (0x42, entry(State::Approved(draw(6, 3)))),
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
        // Symbols can be drawn over the space after them, so both widths are fine.
        assert_eq!(odd(0x2460, 6, ""), [""; 0]);
        assert_eq!(odd(0x2460, 12, ""), [""; 0]);
        assert_eq!(
            odd(0x2460, 9, ""),
            ["U+2460: is ok with advance 9 instead of 6 or 12, but has no reason"]
        );
        // Control characters have no expected width.
        assert_eq!(odd(0x09, 7, ""), [""; 0]);
    }

    #[test]
    fn keeping_the_old_drawing_after_rejections_is_fine() {
        let found = problems(|_, _, review| {
            let entry = review.base.get_mut(&0x41).unwrap();
            entry.rejections = 2;
            entry.note = "the old one was better".into();
        });
        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn open_entries() {
        let with = |state: fn(Proposal) -> State| {
            problems(|_, current, review| {
                current.base.insert(0x42, glyph(6, 1));
                review.base.insert(0x42, entry(state(draw(6, 3))));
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
                State::Proposed(draw(6, 3)),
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
    fn glyphs_that_appear_or_vanish_without_a_word() {
        let found = problems(|_, current, _| {
            current.base.remove(&0x41);
            current.base.insert(0x43, glyph(6, 0));
            current.variants.clear();
        });
        assert_eq!(
            found,
            [
                "U+0041: is in the baseline, but missing from the font",
                "U+0043: is in the font, but not in the baseline",
                "[alt] U+0041: is in the baseline, but missing from the font",
            ]
        );
    }

    #[test]
    fn removals() {
        let with = |state: State, gone: bool| {
            problems(|_, current, review| {
                if gone {
                    current.base.remove(&0x41);
                }
                review.base.insert(0x41, entry(state));
            })
        };
        let missing = "U+0041: is in the baseline, but missing from the font";
        assert_eq!(with(State::Approved(Proposal::Remove), true), [""; 0]);
        assert_eq!(
            with(State::Approved(Proposal::Remove), false),
            ["U+0041: has an approved removal, but is still in the font"]
        );
        assert_eq!(
            with(State::Proposed(Proposal::Remove), true),
            ["U+0041: has a proposal waiting for review", missing]
        );
        assert_eq!(
            with(State::Rejected(Proposal::Remove), true),
            ["U+0041: was rejected and needs a new proposal", missing]
        );
        assert_eq!(with(State::Approved(draw(6, 5)), true), [missing]);
        // There's nothing to remove.
        let found = problems(|_, _, review| {
            let removal = entry(State::Approved(Proposal::Remove));
            review.base.insert(0x43, removal);
        });
        assert_eq!(
            found,
            ["U+0043: has a proposal to remove it, but isn't in the baseline"]
        );
    }

    #[test]
    fn additions() {
        let with = |state: State, now: Option<Glyph>| {
            problems(|_, current, review| {
                for (glyphs, entries) in [
                    (&mut current.base, &mut review.base),
                    (
                        current.variants.get_mut("alt").unwrap(),
                        review.variants.get_mut("alt").unwrap(),
                    ),
                ] {
                    glyphs.extend(now.clone().map(|glyph| (0x43, glyph)));
                    entries.insert(0x43, entry(state.clone()));
                }
            })
        };
        let both = |problems: &[&str]| -> Vec<String> {
            ["", "[alt] "]
                .iter()
                .flat_map(|place| problems.iter().map(move |p| format!("{place}U+0043: {p}")))
                .collect()
        };
        let approved = || State::Approved(draw(6, 0));
        let unapproved = "is in the font, but not in the baseline";
        assert_eq!(with(approved(), Some(glyph(6, 0))), [""; 0]);
        assert_eq!(
            with(approved(), Some(glyph(6, 1))),
            both(&["is different from the proposal that was approved"])
        );
        assert_eq!(
            with(approved(), None),
            both(&["has an approved proposal that isn't in the font yet"])
        );
        assert_eq!(
            with(State::Proposed(draw(6, 0)), Some(glyph(6, 0))),
            both(&["has a proposal waiting for review", unapproved])
        );
        assert_eq!(
            with(State::Rejected(draw(6, 0)), None),
            both(&["was rejected, so propose something else or delete its line"])
        );
        assert_eq!(
            with(State::Ok, Some(glyph(6, 0))),
            both(&[
                "is ok, but isn't in the baseline, so it needs a proposal",
                unapproved
            ])
        );
    }
}
