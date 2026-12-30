//! Lists what changed since a git ref, ready to paste into `CHANGELOG.md`.

use std::{
    collections::BTreeSet,
    io::Write as _,
    process::{Command, Stdio},
    slice, thread,
};

use cozette_core::{Glyph, GlyphMap, GlyphSet};

use crate::sources::Sources;

pub fn print(current: &GlyphSet, since: &str) -> Result<(), String> {
    let (_, old) = sources_at(since)?;
    let text = entries(&old, current);
    if text.is_empty() {
        println!("no glyphs changed since {since}");
    } else {
        print!("{text}");
    }
    Ok(())
}

/// One changelog line for a character, like `- ⚓ (U+2693 ANCHOR)`.
pub fn entry(codepoint: u32) -> String {
    let c = char::from_u32(codepoint).unwrap_or(char::REPLACEMENT_CHARACTER);
    let name = fontoxide_unicodedata::name(codepoint)
        .map(|name| format!(" {name}"))
        .unwrap_or_default();
    format!("- {c} (U+{codepoint:04X}{name})")
}

/// Like `- -> (U+002D U+003E ligature)`.
fn ligature_entry(text: &[u32]) -> String {
    let characters: String = text.iter().copied().filter_map(char::from_u32).collect();
    format!("- {characters} ({} ligature)", codepoints(text))
}

/// Like `U+002D U+003E`.
pub fn codepoints(text: &[u32]) -> String {
    let codepoints: Vec<_> = text.iter().map(|c| format!("U+{c:04X}")).collect();
    codepoints.join(" ")
}

/// One glyph that isn't the same in two versions of the font.
pub struct Change<'a> {
    /// `None` for the base font.
    pub variant: Option<&'a str>,
    /// One character, or several for a ligature.
    pub text: &'a [u32],
    pub before: Option<&'a Glyph>,
    pub after: Option<&'a Glyph>,
}

/// Everything that's different, under the titles the changelog uses.
pub fn changes<'a>(old: &'a GlyphSet, new: &'a GlyphSet) -> [(&'static str, Vec<Change<'a>>); 3] {
    let mut sections = [
        ("Added", Vec::new()),
        ("Changed", Vec::new()),
        ("Removed", Vec::new()),
    ];
    let mut add = |variant, text, before: Option<&'a Glyph>, after: Option<&'a Glyph>| {
        let section = match (before, after) {
            (None, _) => 0,
            (_, None) => 2,
            _ if before == after => return,
            _ => 1,
        };
        sections[section].1.push(Change {
            variant,
            text,
            before,
            after,
        });
    };
    let mut compare = |variant, old: Option<&'a GlyphMap>, new: Option<&'a GlyphMap>| {
        for (codepoint, glyph) in new.into_iter().flatten() {
            let before = old.and_then(|old| old.get(codepoint));
            add(variant, slice::from_ref(codepoint), before, Some(glyph));
        }
        for (codepoint, glyph) in old.into_iter().flatten() {
            if !new.is_some_and(|new| new.contains_key(codepoint)) {
                add(variant, slice::from_ref(codepoint), Some(glyph), None);
            }
        }
    };
    compare(None, Some(&old.base), Some(&new.base));
    let variants: BTreeSet<&String> = old.variants.keys().chain(new.variants.keys()).collect();
    for name in variants {
        compare(Some(name), old.variants.get(name), new.variants.get(name));
    }
    for (text, glyph) in &new.ligatures {
        add(None, text, old.ligatures.get(text), Some(glyph));
    }
    for (text, glyph) in &old.ligatures {
        if !new.ligatures.contains_key(text) {
            add(None, text, Some(glyph), None);
        }
    }
    sections
}

fn entries(old: &GlyphSet, new: &GlyphSet) -> String {
    let sections: Vec<String> = (changes(old, new).iter())
        .filter(|(_, changes)| !changes.is_empty())
        .map(|(title, changes)| {
            let lines: String = (changes.iter())
                .map(|change| {
                    let place = (change.variant)
                        .map(|name| format!(" in {name}"))
                        .unwrap_or_default();
                    let entry = match change.text {
                        &[codepoint] => entry(codepoint),
                        text => ligature_entry(text),
                    };
                    format!("{entry}{place}\n")
                })
                .collect();
            format!("### {title}\n\n{lines}")
        })
        .collect();
    sections.join("\n")
}

/// The files the font had in a commit, and the glyphs in them.
pub fn sources_at(since: &str) -> Result<(Sources, GlyphSet), String> {
    let commit = format!("{since}^{{commit}}");
    let commit = git(
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ],
        b"",
    )
    .map_err(|e| match e {
        Failure::Git(e) if e.is_empty() => {
            format!("git doesn't know `{since}`; try a tag, a branch or a commit")
        }
        Failure::Git(e) | Failure::Missing(e) => e,
    })?;
    let commit = String::from_utf8_lossy(&commit).trim().to_owned();

    let tree = [
        "ls-tree",
        "-r",
        "-z",
        &commit,
        "glyphs",
        "ligatures",
        "variants",
    ];
    let tree = String::from_utf8(git(&tree, b"")?)
        .map_err(|_| format!("a file name in {since} isn't valid text"))?;
    let files: Vec<(&str, &str)> = (tree.split_terminator('\0'))
        .filter_map(|line| {
            let (about, path) = line.split_once('\t')?;
            Some((path, about.rsplit(' ').next()?))
        })
        .collect();
    if files.is_empty() {
        return Err(no_glyphs(since, &commit)?);
    }

    let ids: String = files.iter().map(|(_, id)| format!("{id}\n")).collect();
    let blobs = git(&["cat-file", "--batch"], ids.as_bytes())?;
    let texts = split_blobs(&blobs).ok_or("git sent something unexpected")?;
    if texts.len() != files.len() {
        return Err("git left out some of the files".into());
    }
    let paths = files.iter().map(|&(path, _)| path.to_owned());
    let sources = Sources::new(paths.zip(texts.into_iter().map(str::to_owned)).collect());
    let glyphs = sources.glyphs().map_err(|e| format!("in {since}, {e}"))?;
    Ok((sources, glyphs))
}

/// Explains why a commit has nothing to compare with.
fn no_glyphs(since: &str, commit: &str) -> Result<String, Failure> {
    let sfd = git(
        &["ls-tree", "--name-only", commit, "Cozette/Cozette.sfd"],
        b"",
    )?;
    if sfd.is_empty() {
        return Ok(format!("there are no glyphs in {since}"));
    }
    let added = [
        "log",
        "--reverse",
        "--diff-filter=A",
        "--format=%h",
        "--",
        "glyphs",
    ];
    let added = String::from_utf8_lossy(&git(&added, b"")?).into_owned();
    let hint = (added.lines().next())
        .map(|first| format!(". the oldest commit this can compare with is {first}"))
        .unwrap_or_default();
    Ok(format!(
        "{since} is from when Cozette was drawn in FontForge. its glyphs are in \
         Cozette/Cozette.sfd, which this can't read{hint}"
    ))
}

enum Failure {
    /// Git ran and didn't like something.
    Git(String),
    /// Git didn't run.
    Missing(String),
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Git(e) | Failure::Missing(e) => e,
        }
    }
}

fn git(args: &[&str], input: &[u8]) -> Result<Vec<u8>, Failure> {
    let missing = |e: std::io::Error| Failure::Missing(format!("couldn't run git: {e}"));
    let mut child = Command::new("git")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(missing)?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    // Git starts answering before it has read everything, so both have to happen at once.
    let output = thread::scope(|scope| {
        scope.spawn(move || {
            // If git stops early, its exit code says why.
            let _ = stdin.write_all(input);
        });
        child.wait_with_output()
    })
    .map_err(missing)?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(Failure::Git(error))
    }
}

/// Splits what `git cat-file --batch` prints: `id type size`, the contents, and a line break.
fn split_blobs(mut bytes: &[u8]) -> Option<Vec<&str>> {
    let mut texts = Vec::new();
    while !bytes.is_empty() {
        let end = bytes.iter().position(|&byte| byte == b'\n')?;
        let header = str::from_utf8(&bytes[..end]).ok()?;
        let size: usize = header.rsplit(' ').next()?.parse().ok()?;
        let rest = &bytes[end + 1..];
        texts.push(str::from_utf8(rest.get(..size)?).ok()?);
        bytes = rest.get(size + 1..)?;
    }
    Some(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_match_the_changelog_format() {
        let glyph = |x| Glyph::from_pixels(6, &[(x, 0)]).unwrap();
        let old = GlyphSet {
            base: [(0x37, glyph(0)), (0x41, glyph(0)), (0xEA85, glyph(0))].into(),
            variants: [("crossed-seven".into(), [(0x37, glyph(1))].into())].into(),
            ligatures: [(vec![0x2D, 0x3E], glyph(0))].into(),
        };
        let new = GlyphSet {
            base: [(0x37, glyph(0)), (0x41, glyph(1)), (0x4F1D, glyph(0))].into(),
            variants: [("crossed-seven".into(), [(0x37, glyph(2))].into())].into(),
            ligatures: [(vec![0x2D, 0x3E], glyph(1)), (vec![0x3D, 0x3E], glyph(0))].into(),
        };
        let expected = "### Added\n\n\
            - 伝 (U+4F1D CJK UNIFIED IDEOGRAPH-4F1D)\n\
            - => (U+003D U+003E ligature)\n\n\
            ### Changed\n\n\
            - A (U+0041 LATIN CAPITAL LETTER A)\n\
            - 7 (U+0037 DIGIT SEVEN) in crossed-seven\n\
            - -> (U+002D U+003E ligature)\n\n\
            ### Removed\n\n\
            - \u{EA85} (U+EA85)\n";
        assert_eq!(entries(&old, &new), expected);
        assert_eq!(entries(&old, &old), "");
    }
}
