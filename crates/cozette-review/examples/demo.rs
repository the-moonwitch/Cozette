//! Serves the review page with made-up proposals, on a throwaway file.
//!
//! `cargo run -p cozette-review --example demo [port]`

use cozette_core::{Glyph, glyph_set::GlyphSet, width::drawn_cells};
use cozette_review::{Entry, Proposal, Review, Server, State};

const NOTICE: &str = "demo data: these proposals are made up and live in a temporary file, so click on anything you like.";

fn main() -> Result<(), String> {
    let port = match std::env::args().nth(1) {
        Some(port) => port.parse().map_err(|_| "the port has to be a number")?,
        None => 6013,
    };
    let baseline = GlyphSet::parse(include_str!("../../../review/baseline.txt"))?;
    let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = dir.path().join("glyphs.tsv");
    std::fs::write(&path, demo(&baseline).to_text()).map_err(|error| error.to_string())?;
    let server = Server::bind(&baseline, &path, port, Some(NOTICE))?;
    println!("demo review of {} at {}", path.display(), server.url());
    server.run()
}

fn demo(baseline: &GlyphSet) -> Review {
    let mut review = Review {
        comments: vec!["# demo data, not a real review".into()],
        ..Review::default()
    };
    let mut propose = |codepoint: u32, reason: &str, change: &dyn Fn(&Glyph) -> Glyph| {
        if let Some(glyph) = baseline.base.get(&codepoint) {
            let state = State::Proposed(Proposal::Draw(change(glyph)));
            review.base.insert(codepoint, entry(state, reason));
        }
    };
    for codepoint in [0x61, 0x67, 0x51, 0x26, 0x3A9, 0x3B6, 0x416, 0x444, 0x5D0] {
        propose(codepoint, "a tiny bit bolder", &Glyph::emboldened);
    }
    for codepoint in 0x300..0x30C {
        let reason = "combining marks take no space of their own, so they sit on the letter before";
        propose(codepoint, reason, &|glyph| moved(glyph, 0, -6, 0));
    }
    for codepoint in (0x2500..0x2590).step_by(9) {
        propose(codepoint, "one row up", &|glyph| moved(glyph, 6, 0, 1));
    }
    let too_wide = (0x2100..0x1F650).filter(|&codepoint| {
        let glyph = baseline.base.get(&codepoint);
        drawn_cells(codepoint) == [1] && glyph.is_some_and(|glyph| glyph.advance() == 12)
    });
    for codepoint in too_wide.step_by(15).take(8) {
        let reason = "ghostty gives this one cell and nothing more, so squeeze it into one";
        propose(codepoint, reason, &squeezed);
    }
    for (codepoint, advance) in [(0x4E00, 12), (0x5B66, 12), (0x1F600, 12), (0x1F680, 10)] {
        propose(codepoint, "one column to the left", &|glyph| {
            moved(glyph, advance, -1, 0)
        });
    }
    propose(
        0x21B5,
        "a longer explanation, to see how it wraps.\n\n\
         the arrow head was touching the edge of the cell, and next to a letter that made both \
         hard to read. moving it over by one pixel leaves a gap on both sides, and it still lines \
         up with the other arrows.",
        &|glyph| moved(glyph, 6, -1, 0),
    );

    let removal = State::Proposed(Proposal::Remove);
    let reason = "it has a better home in another block";
    review.base.insert(0xF015, entry(removal, reason));
    let addition = State::Proposed(Proposal::Draw(baseline.base[&0xF015].clone()));
    let reason = "a made-up home for the glyph that was in the private use area";
    review.base.insert(0x2041, entry(addition, reason));

    let mut decide = |codepoint: u32, rejections, note: &str, state: fn(Proposal) -> State| {
        if let Some(entry) = review.base.get_mut(&codepoint) {
            entry.state = state(entry.state.proposal().expect("proposed above").clone());
            entry.rejections = rejections;
            entry.note = note.into();
        }
    };
    decide(0x26, 2, "still a bit heavy, try again?", State::Proposed);
    decide(0x67, 1, "the tail closes up", State::Rejected);
    decide(0x61, 0, "", State::Approved);

    for (codepoint, reason) in [
        (0x41, ""),
        (0x42, ""),
        (0x9, "tabs are drawn by the terminal"),
    ] {
        review.base.insert(codepoint, entry(State::Ok, reason));
    }
    review.base.insert(
        0x43,
        Entry {
            rejections: 2,
            note: "the old one was better, so let's keep it".into(),
            ..entry(State::Ok, "")
        },
    );
    if let Some(glyphs) = baseline.variants.get("crossed-seven") {
        let entries = (glyphs.iter().take(2))
            .map(|(&codepoint, glyph)| {
                let state = State::Proposed(Proposal::Draw(moved(glyph, glyph.advance(), 0, 1)));
                (codepoint, entry(state, "one row up"))
            })
            .collect();
        review.variants.insert("crossed-seven".into(), entries);
    }
    review
}

fn entry(state: State, reason: &str) -> Entry {
    Entry {
        reason: match (&state, reason) {
            (State::Ok, reason) => reason.into(),
            (_, reason) => format!("demo: {reason}"),
        },
        state,
        rejections: 0,
        note: String::new(),
    }
}

fn squeezed(glyph: &Glyph) -> Glyph {
    let pixels: Vec<_> = glyph.pixels().map(|(x, y)| (x / 2, y)).collect();
    Glyph::from_pixels(6, &pixels).expect("half as wide still fits")
}

fn moved(glyph: &Glyph, advance: u8, right: i32, up: i32) -> Glyph {
    let pixels: Vec<_> = (glyph.pixels()).map(|(x, y)| (x + right, y + up)).collect();
    Glyph::from_pixels(advance, &pixels).expect("small moves always fit")
}
