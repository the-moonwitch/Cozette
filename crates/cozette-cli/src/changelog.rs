//! Lists what changed since a git ref, ready to paste into `CHANGELOG.md`.

use std::{
    io::Write as _,
    process::{Command, Stdio},
    thread,
};

use cozette_core::{GlyphMap, GlyphSet, source};

pub fn print(current: &GlyphSet, since: &str) -> Result<(), String> {
    let text = entries(&glyphs_at(since)?, current);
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

fn entries(old: &GlyphSet, new: &GlyphSet) -> String {
    let mut sections = [
        ("Added", String::new()),
        ("Changed", String::new()),
        ("Removed", String::new()),
    ];
    let none = GlyphMap::new();
    let mut compare = |old: &GlyphMap, new: &GlyphMap, place: &str| {
        let mut add = |section: usize, codepoint| {
            let line = format!("{}{place}\n", entry(codepoint));
            sections[section].1.push_str(&line);
        };
        for (&codepoint, glyph) in new {
            match old.get(&codepoint) {
                None => add(0, codepoint),
                Some(before) if before != glyph => add(1, codepoint),
                Some(_) => {}
            }
        }
        for &codepoint in old.keys().filter(|codepoint| !new.contains_key(codepoint)) {
            add(2, codepoint);
        }
    };
    compare(&old.base, &new.base, "");
    for (name, glyphs) in &new.variants {
        let old = old.variants.get(name).unwrap_or(&none);
        compare(old, glyphs, &format!(" in {name}"));
    }
    for (name, glyphs) in &old.variants {
        if !new.variants.contains_key(name) {
            compare(glyphs, &none, &format!(" in {name}"));
        }
    }
    let sections: Vec<String> = (sections.iter())
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(title, lines)| format!("### {title}\n\n{lines}"))
        .collect();
    sections.join("\n")
}

/// The font the way it was in a commit.
fn glyphs_at(since: &str) -> Result<GlyphSet, String> {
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

    let tree = ["ls-tree", "-r", "-z", &commit, "glyphs", "variants"];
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
    source::assemble(files.iter().map(|&(path, _)| path).zip(texts))
        .map_err(|e| format!("in {since}, {e}"))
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
    use cozette_core::Glyph;

    use super::*;

    #[test]
    fn entries_match_the_changelog_format() {
        let glyph = |x| Glyph::from_pixels(6, &[(x, 0)]).unwrap();
        let old = GlyphSet {
            base: [(0x37, glyph(0)), (0x41, glyph(0)), (0xEA85, glyph(0))].into(),
            variants: [("crossed-seven".into(), [(0x37, glyph(1))].into())].into(),
        };
        let new = GlyphSet {
            base: [(0x37, glyph(0)), (0x41, glyph(1)), (0x4F1D, glyph(0))].into(),
            variants: [("crossed-seven".into(), [(0x37, glyph(2))].into())].into(),
        };
        let expected = "### Added\n\n\
            - 伝 (U+4F1D CJK UNIFIED IDEOGRAPH-4F1D)\n\n\
            ### Changed\n\n\
            - A (U+0041 LATIN CAPITAL LETTER A)\n\
            - 7 (U+0037 DIGIT SEVEN) in crossed-seven\n\n\
            ### Removed\n\n\
            - \u{EA85} (U+EA85)\n";
        assert_eq!(entries(&old, &new), expected);
        assert_eq!(entries(&old, &old), "");
    }
}
