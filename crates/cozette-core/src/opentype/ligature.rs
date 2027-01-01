//! How a font draws several characters as one shape, like an arrow for `->`.
//!
//! Every character keeps a glyph of its own, one cell wide, and next to the others it's swapped for
//! one with its share of the drawing. A single wide glyph would be simpler, but then programs that
//! draw cell by cell have to know what to do with ink that's outside the cell and with cells that
//! have no glyph. This way there's nothing to know, and selecting half an arrow works too.
//!
//! The rules are in `calt`, the feature that HarfBuzz, browsers and terminals turn on by themselves
//! and that everyone's settings for turning ligatures off (or on, in VS Code) are about. They are a
//! chaining context with plain substitutions inside, the way other programming fonts do it, because
//! that's the only kind the terminal in VS Code reads.

use std::cmp::Reverse;

use write_fonts::{
    tables::{
        gsub::{
            Gsub, SingleSubst, SubstitutionChainContext, SubstitutionLookup, SubstitutionLookupList,
        },
        layout::{
            ChainedSequenceContext, ChainedSequenceContextFormat3, CoverageTable, Feature,
            FeatureList, FeatureRecord, LangSys, Lookup, LookupFlag, Script, ScriptList,
            ScriptRecord, SequenceLookupRecord,
        },
    },
    types::{GlyphId16, Tag},
};

use crate::Font;

/// What longer operators are made of. A ligature next to one of these stays plain, because it's
/// only a piece of something like `<=>` or `->>`.
pub const OPERATORS: &str = "!#$%&*+-./:<=>?@\\^|~";

/// How many glyphs the longest rule looks at from where it starts, for `OS/2`.
pub fn max_context(font: &Font) -> u16 {
    let longest = font.ligatures.keys().map(Vec::len).max();
    longest.map_or(0, |characters| characters as u16 + 1)
}

/// The `GSUB` table. The font has to have every character its ligatures are for.
///
/// `glyph_id` says where the font keeps a character's glyph. The ligatures' own glyphs start at
/// `first_part`, in the order the font lists them.
pub fn substitutions(font: &Font, glyph_id: impl Fn(u32) -> u16, first_part: u16) -> Gsub {
    let id = |codepoint| GlyphId16::new(glyph_id(codepoint));
    let only = |glyph: GlyphId16| CoverageTable::from_iter([glyph]);
    let operators: CoverageTable = OPERATORS
        .chars()
        .map(u32::from)
        .filter(|codepoint| font.glyphs.contains_key(codepoint))
        .map(id)
        .collect();

    let mut part = first_part;
    // The rules go in the first lookup, which is the only one the feature mentions. The rest say
    // what to swap, one for each part, since the same character can need a different one each time.
    let mut swaps = Vec::new();
    let mut ligatures = Vec::new();
    for text in font.ligatures.keys() {
        let characters: Vec<_> = text.iter().map(|&codepoint| id(codepoint)).collect();
        let mut records = Vec::new();
        for (index, &character) in (0..).zip(&characters) {
            let swap = SingleSubst::format_2(only(character), vec![GlyphId16::new(part)]);
            swaps.push(SubstitutionLookup::Single(Lookup::new(
                LookupFlag::empty(),
                vec![swap],
            )));
            records.push(SequenceLookupRecord::new(index, swaps.len() as u16));
            part += 1;
        }
        ligatures.push((characters, records));
    }
    // The first rule that fits is the only one that counts, so `==` can't go before `===`.
    ligatures.sort_by_key(|(characters, _)| Reverse(characters.len()));

    let mut rules = Vec::new();
    for (characters, records) in ligatures {
        let mut rule = |before: &[&CoverageTable], after: &[&CoverageTable], records| {
            let owned = |tables: &[&CoverageTable]| tables.iter().copied().cloned().collect();
            let input = characters.iter().map(|&character| only(character));
            rules.push(SubstitutionChainContext::from(
                ChainedSequenceContext::Format3(ChainedSequenceContextFormat3::new(
                    owned(before),
                    input.collect(),
                    owned(after),
                    records,
                )),
            ));
        };
        // Without anything to swap, a rule only keeps the ones after it from being tried.
        rule(&[&operators], &[], Vec::new());
        rule(&[], &[&operators], Vec::new());
        rule(&[], &[], records);
    }
    let rules = SubstitutionLookup::ChainContextual(Lookup::new(LookupFlag::empty(), rules));
    let lookups = std::iter::once(rules).chain(swaps).collect();

    let feature = FeatureRecord::new(Tag::new(b"calt"), Feature::new(None, vec![0]));
    let script = Script::new(Some(LangSys::new(vec![0])), Vec::new());
    Gsub::new(
        // The one that's used for every script that isn't listed.
        ScriptList::new(vec![ScriptRecord::new(Tag::new(b"DFLT"), script)]),
        FeatureList::new(vec![feature]),
        SubstitutionLookupList::new(lookups),
    )
}
