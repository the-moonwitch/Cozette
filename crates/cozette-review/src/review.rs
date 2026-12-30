//! The review file.
//!
//! One line per glyph, sorted by codepoint, tab-separated:
//! `codepoint char state proposal rejections reason note`. `[name]` starts a variant, like in the
//! baseline. Lines starting with `#` are kept, but only at the top.
//!
//! The proposal is a glyph the way the baseline writes it, or `remove`. For a codepoint that isn't in
//! the baseline, a glyph is an addition.

use std::{collections::BTreeMap, fmt::Write as _};

use cozette_core::{
    Glyph,
    glyph_set::{parse_glyph, write_glyph},
    width::cells,
};

pub type Entries = BTreeMap<u32, Entry>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    /// Leading comment lines, with their `#`.
    pub comments: Vec<String>,
    pub base: Entries,
    pub variants: BTreeMap<String, Entries>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub state: State,
    /// How many proposals for this glyph were rejected so far.
    pub rejections: u32,
    /// Why the proposer wants this, or why an `ok` glyph is fine despite its advance.
    pub reason: String,
    /// What ines had to say about it.
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Reviewed and staying the way it is in the baseline. If ines rejected a redraw and wants the
    /// old drawing after all, its rejections and her note stay too.
    Ok,
    Proposed(Proposal),
    Approved(Proposal),
    Rejected(Proposal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proposal {
    /// Draw it exactly like this, whether it's in the baseline or not.
    Draw(Glyph),
    /// Drop it from the font.
    Remove,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Proposed(_) => "proposed",
            Self::Approved(_) => "approved",
            Self::Rejected(_) => "rejected",
        }
    }

    pub fn proposal(&self) -> Option<&Proposal> {
        match self {
            Self::Ok => None,
            Self::Proposed(proposal) | Self::Approved(proposal) | Self::Rejected(proposal) => {
                Some(proposal)
            }
        }
    }

    /// The proposal column, which is also how the page says which proposal it is deciding on.
    pub(crate) fn proposal_text(&self) -> String {
        let mut out = String::new();
        match self.proposal() {
            Some(Proposal::Draw(glyph)) => write_glyph(&mut out, glyph),
            Some(Proposal::Remove) => out.push_str("remove"),
            None => out.push('-'),
        }
        out
    }
}

impl Review {
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for line in &self.comments {
            writeln!(out, "{line}").unwrap();
        }
        write_entries(&mut out, &self.base);
        for (name, entries) in &self.variants {
            writeln!(out, "[{name}]").unwrap();
            write_entries(&mut out, entries);
        }
        out
    }

    /// Only accepts text that [`Self::to_text`] would write back byte for byte, so that saving one
    /// decision never touches another line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut review = Self::default();
        let mut variant: Option<String> = None;
        for (index, line) in text.lines().enumerate() {
            let fail = |what: String| format!("review line {}: {what}", index + 1);
            if line.starts_with('#') {
                if index != review.comments.len() {
                    return Err(fail("comments can only go at the top".into()));
                }
                review.comments.push(line.to_owned());
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                if review.variants.contains_key(name) {
                    return Err(fail(format!("repeated variant {name}")));
                }
                review.variants.insert(name.to_owned(), Entries::new());
                variant = Some(name.to_owned());
                continue;
            }
            let (codepoint, entry) = parse_entry(line).map_err(fail)?;
            let entries = match &variant {
                Some(name) => review.variants.get_mut(name).expect("inserted above"),
                None => &mut review.base,
            };
            if entries.insert(codepoint, entry).is_some() {
                return Err(fail(format!("repeated codepoint {codepoint:04X}")));
            }
        }
        let canonical = review.to_text();
        if canonical == text {
            return Ok(review);
        }
        let same = canonical
            .split('\n')
            .zip(text.split('\n'))
            .take_while(|(expected, found)| expected == found)
            .count();
        Err(match canonical.split('\n').nth(same) {
            Some(expected) if !expected.is_empty() => {
                format!("review line {}: expected `{expected}`", same + 1)
            }
            _ => "the review file has to end with a newline".into(),
        })
    }

    pub fn section(&self, variant: Option<&str>) -> Option<&Entries> {
        match variant {
            Some(name) => self.variants.get(name),
            None => Some(&self.base),
        }
    }

    pub fn section_mut(&mut self, variant: Option<&str>) -> Option<&mut Entries> {
        match variant {
            Some(name) => self.variants.get_mut(name),
            None => Some(&mut self.base),
        }
    }
}

fn write_entries(out: &mut String, entries: &Entries) {
    for (&codepoint, entry) in entries {
        write!(
            out,
            "{codepoint:04X}\t{}\t{}\t{}\t{}\t",
            visible_char(codepoint).unwrap_or('-'),
            entry.state.name(),
            entry.state.proposal_text(),
            entry.rejections,
        )
        .unwrap();
        escape(out, &entry.reason);
        out.push('\t');
        escape(out, &entry.note);
        out.push('\n');
    }
}

fn parse_entry(line: &str) -> Result<(u32, Entry), String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [codepoint, _, state, proposal, rejections, reason, note] = fields[..] else {
        return Err(format!(
            "expected 7 tab-separated fields, found {}",
            fields.len()
        ));
    };
    let change = || match proposal {
        "remove" => Ok(Proposal::Remove),
        _ => parse_glyph(proposal)
            .map(Proposal::Draw)
            .ok_or("malformed proposal"),
    };
    let state = match state {
        "ok" if proposal == "-" => State::Ok,
        "ok" => return Err("an ok glyph can't have a proposal".into()),
        "proposed" => State::Proposed(change()?),
        "approved" => State::Approved(change()?),
        "rejected" => State::Rejected(change()?),
        _ => return Err(format!("unknown state `{state}`")),
    };
    let entry = Entry {
        state,
        rejections: rejections.parse().map_err(|_| "malformed rejections")?,
        reason: unescape(reason).ok_or("malformed escape in the reason")?,
        note: unescape(note).ok_or("malformed escape in the note")?,
    };
    let codepoint = u32::from_str_radix(codepoint, 16).map_err(|_| "malformed codepoint")?;
    Ok((codepoint, entry))
}

/// `None` for anything that would be blank or would mess with the line it's on.
fn visible_char(codepoint: u32) -> Option<char> {
    let c = char::from_u32(codepoint)?;
    let takes_space = cells(codepoint).is_some_and(|cells| cells > 0);
    let blank = c.is_whitespace()
        || matches!(
            c,
            '\u{AD}' | '\u{115F}' | '\u{2800}' | '\u{3164}' | '\u{FFA0}'
        );
    let noncharacter = codepoint & 0xFFFE == 0xFFFE || (0xFDD0..=0xFDEF).contains(&codepoint);
    (takes_space && !blank && !noncharacter).then_some(c)
}

/// Empty text becomes `-`, so that lines never end in whitespace.
fn escape(out: &mut String, text: &str) {
    match text {
        "" => out.push('-'),
        "-" => out.push_str("\\-"),
        _ => {
            for c in text.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '\t' => out.push_str("\\t"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c if c.is_control() => write!(out, "\\u{{{:X}}}", u32::from(c)).unwrap(),
                    c => out.push(c),
                }
            }
        }
    }
}

fn unescape(text: &str) -> Option<String> {
    if text == "-" {
        return Some(String::new());
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            '\\' => '\\',
            '-' => '-',
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'u' => {
                let (hex, rest) = chars.as_str().strip_prefix('{')?.split_once('}')?;
                chars = rest.chars();
                char::from_u32(u32::from_str_radix(hex, 16).ok()?)?
            }
            _ => return None,
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\
# reviewed with care
0009\t-\tok\t-\t0\ttabs are odd\t-
002D\t-\tok\t-\t0\t-\t-
0041\tA\tproposed\t6 1 0 5 F8\t2\tline one\\nline\\ttwo \\\\ \\u{1B}\t\\-
0301\t-\trejected\t0 -3 8 2 40,80\t1\tzero cells\ttoo far left
2500\t─\tapproved\t6 0 3 6 FC\t0\t-\t-
2603\t☃\tok\t-\t2\t-\tthe old one was better
D800\t-\tok\t-\t0\t-\t-
E0A0\t\tapproved\tremove\t0\tmoved\t-
[crossed-seven]
0037\t7\tok\t-\t0\t-\t-
[empty]
";

    #[test]
    fn text_round_trips_byte_for_byte() {
        let review = Review::parse(FILE).unwrap();
        assert_eq!(review.to_text(), FILE);
        let a = &review.base[&0x41];
        assert_eq!(a.reason, "line one\nline\ttwo \\ \u{1B}");
        assert_eq!(a.note, "-");
        assert_eq!(review.base[&0x2D].note, "");
        let snowman = &review.base[&0x2603];
        assert_eq!(snowman.state, State::Ok);
        assert_eq!(
            (snowman.rejections, &*snowman.note),
            (2, "the old one was better")
        );
        assert_eq!(
            review.base[&0xE0A0].state,
            State::Approved(Proposal::Remove)
        );
        assert_eq!(Review::parse("").unwrap(), Review::default());
    }

    #[test]
    fn anything_that_would_not_round_trip_is_refused() {
        let line = "0041\tA\tok\t-\t0\t-\t-\n";
        assert!(Review::parse(line).is_ok());
        for (text, complaint) in [
            (line.trim_end().to_owned(), "end with a newline"),
            (line.replace('\n', "\r\n"), "line 1"),
            (format!("0042\tB\tok\t-\t0\t-\t-\n{line}"), "line 1"),
            (format!("{line}{line}"), "repeated"),
            (format!("{line}# late\n"), "comments"),
            (format!("{line}\n"), "7 tab-separated"),
            (line.replace("\tA", "\tB"), "expected `0041\tA"),
            (line.replace("ok\t-", "ok\t6 1 0 5 F8"), "proposal"),
            (line.replace("ok", "approved"), "proposal"),
            (line.replace("ok\t-", "ok\tremove"), "proposal"),
            (line.replace("ok\t-", "proposed\t6 1 0 5 78"), "proposal"),
            (line.replace("\t-\n", "\t\n"), "line 1"),
            (line.replace("\t-\n", "\t\\q\n"), "escape"),
            (format!("[b]\n[a]\n{line}"), "line 1"),
        ] {
            let error = Review::parse(&text).unwrap_err();
            assert!(error.contains(complaint), "{text:?} gave {error}");
        }
    }
}
