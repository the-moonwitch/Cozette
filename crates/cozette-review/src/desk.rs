//! Decisions on the review file, and taking them back.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{Entry, Review, State};

/// The review file, plus what was decided since the page was started.
pub struct Desk {
    path: PathBuf,
    history: Vec<Step>,
    next_id: u64,
}

/// One undoable decision, possibly on many glyphs at once.
pub struct Step {
    pub id: u64,
    pub label: String,
    changes: Vec<Change>,
}

struct Change {
    key: Key,
    before: Entry,
    after: Entry,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Key {
    pub variant: Option<String>,
    pub codepoint: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Approve,
    Reject,
    /// Only saves the note.
    Note,
}

#[derive(Debug, Deserialize)]
pub struct Item {
    #[serde(flatten)]
    pub key: Key,
    /// The proposal that was on screen, exactly as it was sent to the page.
    pub proposal: String,
    pub note: String,
}

#[derive(Debug)]
pub enum Refusal {
    /// These glyphs aren't what the page thought they were. Nothing was written.
    Changed(Vec<Key>),
    /// The review file can't be used right now. Nothing was written.
    Broken(String),
}

impl Desk {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            history: Vec::new(),
            next_id: 0,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The decision that [`Self::undo`] would take back.
    pub fn last_step(&self) -> Option<&Step> {
        self.history.last()
    }

    pub fn load(&self) -> Result<Review, String> {
        self.read().and_then(|text| Review::parse(&text))
    }

    /// Decides on every item, or on none of them if any proposal isn't the one that was on screen.
    pub fn decide(&mut self, action: Action, items: &[Item]) -> Result<(), Refusal> {
        let changes = self.edit(|review| {
            let mut changes = Vec::new();
            let mut changed = Vec::new();
            for item in items {
                let entry = (review.section_mut(item.key.variant.as_deref()))
                    .and_then(|entries| entries.get_mut(&item.key.codepoint))
                    .filter(|entry| entry.state.proposal_text() == item.proposal);
                match entry.and_then(|entry| Some((decided(entry, action, &item.note)?, entry))) {
                    Some((after, entry)) if after != *entry => changes.push(Change {
                        key: item.key.clone(),
                        before: std::mem::replace(entry, after.clone()),
                        after,
                    }),
                    Some(_) => {}
                    None => changed.push(item.key.clone()),
                }
            }
            if changed.is_empty() {
                Ok(changes)
            } else {
                Err(Refusal::Changed(changed))
            }
        })?;
        if let [first, rest @ ..] = &changes[..] {
            let what = match rest.len() {
                0 => format!("U+{:04X}", first.key.codepoint),
                more => format!("{} glyphs", more + 1),
            };
            let label = match action {
                Action::Approve => format!("approved {what}"),
                Action::Reject => format!("rejected {what}"),
                Action::Note => format!("saved a note on {what}"),
            };
            self.history.push(Step {
                id: self.next_id,
                label,
                changes,
            });
            self.next_id += 1;
        }
        Ok(())
    }

    /// Puts back what the last step replaced, unless something else touched those glyphs since.
    /// Returns the glyphs it put back.
    pub fn undo(&mut self, id: u64) -> Result<Vec<Key>, Refusal> {
        let Some(step) = self.history.pop_if(|step| step.id == id) else {
            return Err(Refusal::Changed(Vec::new()));
        };
        let result = self.edit(|review| {
            let mut changed = Vec::new();
            for Change { key, before, after } in &step.changes {
                let entry = (review.section_mut(key.variant.as_deref()))
                    .and_then(|entries| entries.get_mut(&key.codepoint))
                    .filter(|entry| *entry == after);
                match entry {
                    Some(entry) => *entry = before.clone(),
                    None => changed.push(key.clone()),
                }
            }
            if changed.is_empty() {
                Ok(())
            } else {
                Err(Refusal::Changed(changed))
            }
        });
        match result {
            Ok(()) => Ok(step.changes.into_iter().map(|change| change.key).collect()),
            Err(refusal) => {
                // An unreadable file can be fixed. A glyph that moved on can't be undone anymore.
                if matches!(refusal, Refusal::Broken(_)) {
                    self.history.push(step);
                }
                Err(refusal)
            }
        }
    }

    /// A file that doesn't exist yet has no entries.
    fn read(&self) -> Result<String, String> {
        match fs::read_to_string(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            result => result.map_err(|error| format!("can't read the review file: {error}")),
        }
    }

    /// Applies a change to the file as it is right now.
    fn edit<T>(&self, change: impl Fn(&mut Review) -> Result<T, Refusal>) -> Result<T, Refusal> {
        loop {
            let text = self.read().map_err(Refusal::Broken)?;
            let mut review = Review::parse(&text).map_err(Refusal::Broken)?;
            let result = change(&mut review)?;
            let new = review.to_text();
            if new == text {
                return Ok(result);
            }
            let replaced = replace(&self.path, new.as_bytes(), || {
                self.read().is_ok_and(|now| now == text)
            })
            .map_err(|error| Refusal::Broken(format!("can't save the review file: {error}")))?;
            // Otherwise someone edited it while we were writing, so start over from their version.
            if replaced {
                return Ok(result);
            }
        }
    }
}

/// The entry after a decision, or `None` if there's no proposal to decide on.
fn decided(entry: &Entry, action: Action, note: &str) -> Option<Entry> {
    let proposal = entry.state.proposal()?;
    let was_rejected = matches!(entry.state, State::Rejected(_));
    let (state, rejections) = match action {
        // Changing a rejection into an approval means that proposal wasn't rejected after all.
        Action::Approve => (
            State::Approved(proposal.clone()),
            entry.rejections.saturating_sub(was_rejected.into()),
        ),
        Action::Reject => (
            State::Rejected(proposal.clone()),
            entry.rejections.saturating_add((!was_rejected).into()),
        ),
        Action::Note => (entry.state.clone(), entry.rejections),
    };
    Some(Entry {
        state,
        rejections,
        reason: entry.reason.clone(),
        note: note.trim().to_owned(),
    })
}

/// Replaces a file in one step, so it's never half written. `still_good` has the last word right
/// before that; returns whether it agreed.
fn replace(path: &Path, content: &[u8], still_good: impl FnOnce() -> bool) -> io::Result<bool> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let write = || {
        let mut file = File::create(&temp)?;
        file.write_all(content)?;
        file.sync_all()?;
        let good = still_good();
        if good {
            fs::rename(&temp, path)?;
        }
        Ok(good)
    };
    let result = write();
    if !matches!(result, Ok(true)) {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "0041\tA\tproposed\t6 1 0 5 F8\t1\tdemo\told note\n";

    fn desk(text: &str) -> (tempfile::TempDir, Desk) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("glyphs.tsv");
        fs::write(&path, text).unwrap();
        (dir, Desk::new(path))
    }

    fn item(proposal: &str, note: &str) -> Item {
        Item {
            key: Key {
                variant: None,
                codepoint: 0x41,
            },
            proposal: proposal.into(),
            note: note.into(),
        }
    }

    fn undo_last(desk: &mut Desk) -> Result<Vec<Key>, Refusal> {
        let id = desk.last_step().unwrap().id;
        desk.undo(id)
    }

    #[test]
    fn decisions_touch_one_line_and_can_be_taken_back() {
        let other = "0042\tB\tok\t-\t0\t-\t-\n";
        let (_dir, mut desk) = desk(&format!("{LINE}{other}"));
        let file = |desk: &Desk| fs::read_to_string(desk.path()).unwrap();
        let start = file(&desk);
        desk.decide(Action::Reject, &[item("6 1 0 5 F8", "too\twide ")])
            .unwrap();
        let rejected = format!("0041\tA\trejected\t6 1 0 5 F8\t2\tdemo\ttoo\\twide\n{other}");
        assert_eq!(file(&desk), rejected);
        // Rejecting the same proposal again isn't another rejection.
        desk.decide(Action::Reject, &[item("6 1 0 5 F8", "too\twide")])
            .unwrap();
        assert_eq!(file(&desk), rejected);
        desk.decide(Action::Approve, &[item("6 1 0 5 F8", "fine after all")])
            .unwrap();
        assert_eq!(
            file(&desk),
            format!("0041\tA\tapproved\t6 1 0 5 F8\t1\tdemo\tfine after all\n{other}")
        );
        undo_last(&mut desk).unwrap();
        assert_eq!(file(&desk), rejected);
        undo_last(&mut desk).unwrap();
        assert_eq!(file(&desk), start);
        assert!(desk.last_step().is_none());
    }

    #[test]
    fn edits_made_to_the_file_meanwhile_survive() {
        let (_dir, mut desk) = desk(LINE);
        let added = "0042\tB\tproposed\t6 1 0 5 F8\t0\tnew\t-\n";
        fs::write(desk.path(), format!("# hi\n{LINE}{added}")).unwrap();
        desk.decide(Action::Approve, &[item("6 1 0 5 F8", "")])
            .unwrap();
        let text = fs::read_to_string(desk.path()).unwrap();
        assert_eq!(
            text,
            format!("# hi\n0041\tA\tapproved\t6 1 0 5 F8\t1\tdemo\t-\n{added}")
        );
        // Undo doesn't revert a line that has moved on.
        let moved_on = text.replace("approved\t6 1 0", "proposed\t6 2 0");
        fs::write(desk.path(), &moved_on).unwrap();
        assert!(matches!(undo_last(&mut desk), Err(Refusal::Changed(keys)) if keys.len() == 1));
        assert_eq!(fs::read_to_string(desk.path()).unwrap(), moved_on);
    }

    #[test]
    fn an_edit_that_lands_during_a_save_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("glyphs.tsv");
        fs::write(&path, "theirs").unwrap();
        assert!(!replace(&path, b"ours", || false).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "theirs");
        assert!(replace(&path, b"ours", || true).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "ours");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn one_changed_proposal_refuses_the_whole_batch() {
        let text = format!("{LINE}0042\tB\tproposed\t6 1 0 5 F8\t0\t-\t-\n");
        let (_dir, mut desk) = desk(&text);
        let mut other = item("6 1 0 4 F0", "");
        other.key.codepoint = 0x42;
        let refusal = desk.decide(Action::Approve, &[item("6 1 0 5 F8", ""), other]);
        assert!(matches!(refusal, Err(Refusal::Changed(keys)) if keys[0].codepoint == 0x42));
        assert_eq!(fs::read_to_string(desk.path()).unwrap(), text);
        assert!(desk.last_step().is_none());
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let text = format!("{LINE}half a line");
        let (_dir, mut desk) = desk(&text);
        let refusal = desk.decide(Action::Approve, &[item("6 1 0 5 F8", "")]);
        assert!(matches!(refusal, Err(Refusal::Broken(_))));
        assert_eq!(fs::read_to_string(desk.path()).unwrap(), text);
    }

    #[test]
    fn a_removal_is_only_approved_if_it_was_on_screen() {
        let text = LINE.replace("6 1 0 5 F8", "remove");
        let (_dir, mut desk) = desk(&text);
        let refusal = desk.decide(Action::Approve, &[item("6 1 0 5 F8", "")]);
        assert!(matches!(refusal, Err(Refusal::Changed(_))));
        assert_eq!(fs::read_to_string(desk.path()).unwrap(), text);
        desk.decide(Action::Approve, &[item("remove", "old note")])
            .unwrap();
        assert_eq!(
            fs::read_to_string(desk.path()).unwrap(),
            text.replace("proposed", "approved")
        );
    }

    #[test]
    fn an_ok_glyph_has_nothing_to_approve() {
        let (_dir, mut desk) = desk("0041\tA\tok\t-\t0\t-\t-\n");
        let refusal = desk.decide(Action::Approve, &[item("-", "")]);
        assert!(matches!(refusal, Err(Refusal::Changed(_))));
    }
}
