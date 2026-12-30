//! Finds characters people use that the font doesn't have yet.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use cozette_core::{
    GlyphMap,
    width::{cells, drawn_cells},
};

use crate::changelog;

/// Prints the characters used under `path` that aren't in `glyphs`.
pub fn print(glyphs: &GlyphMap, path: &Path, print_source_files: bool) -> Result<(), String> {
    let mut missing: BTreeMap<u32, Vec<PathBuf>> = BTreeMap::new();
    scan(path, &mut |file, text| {
        for codepoint in characters(text) {
            // Spaces and invisible characters don't need a glyph.
            let visible = char::from_u32(codepoint).is_some_and(|c| !c.is_whitespace())
                && cells(codepoint).is_some_and(|cells| cells > 0);
            let is_mark = fontoxide_unicodedata::name(codepoint)
                .is_some_and(|name| name.starts_with("COMBINING "));
            if (visible || is_mark) && !glyphs.contains_key(&codepoint) {
                missing.entry(codepoint).or_default().push(file.to_owned());
            }
        }
    })
    .map_err(|e| format!("{}: {e}", path.display()))?;

    if missing.is_empty() {
        println!("Cozette has every character in {}", path.display());
    }
    for (codepoint, files) in missing {
        let width = match drawn_cells(codepoint) {
            [2] => ", 2 cells wide",
            [1, 2] => ", 1 or 2 cells wide",
            _ => "",
        };
        print!("{}{width}", changelog::entry(codepoint));
        if print_source_files {
            let files: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
            print!(": {}", files.join(" "));
        }
        println!();
    }
    Ok(())
}

/// Calls `found` with every text file under `path`. Only `path` itself has to be readable.
fn scan(path: &Path, found: &mut impl FnMut(&Path, &str)) -> io::Result<()> {
    if !fs::metadata(path)?.is_dir() {
        // Anything that isn't UTF-8 is most likely not text.
        if let Ok(text) = str::from_utf8(&fs::read(path)?) {
            found(path, text);
        }
        return Ok(());
    }
    let mut entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type()?;
        // Linked folders can lead back to where they came from, and pipes never end.
        let wanted = if kind.is_symlink() {
            path.is_file()
        } else {
            kind.is_file() || kind.is_dir() && entry.file_name() != ".git"
        };
        if wanted && let Err(error) = scan(&path, found) {
            eprintln!("skipping {}: {error}", path.display());
        }
    }
    Ok(())
}

/// Everything outside of ASCII in `text`, whether it's written out or as a `\u` escape.
fn characters(text: &str) -> BTreeSet<u32> {
    let mut found: BTreeSet<u32> = text.chars().map(u32::from).collect();
    let mut high: Option<(usize, u32)> = None;
    for (at, _) in text.match_indices('\\') {
        let rest = &text[at + 1..];
        let (digits, length) = if let Some(rest) = rest.strip_prefix("u{") {
            (rest.split('}').next().unwrap_or_default(), None)
        } else if let Some(rest) = rest.strip_prefix('u') {
            (rest.get(..4).unwrap_or_default(), Some(4))
        } else if let Some(rest) = rest.strip_prefix('U') {
            (rest.get(..8).unwrap_or_default(), Some(8))
        } else {
            continue;
        };
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(value) = u32::from_str_radix(digits, 16) else {
            continue;
        };
        // JSON and friends write everything above U+FFFF as two escapes in a row.
        let pair = high
            .take()
            .filter(|&(end, _)| end == at && (0xDC00..0xE000).contains(&value));
        if let Some((_, first)) = pair {
            found.insert(0x10000 + ((first - 0xD800) << 10) + (value - 0xDC00));
        } else if length == Some(4) && (0xD800..0xDC00).contains(&value) {
            high = Some((at + 6, value));
        } else {
            found.insert(value);
        }
    }
    found.retain(|&codepoint| codepoint > 0x7F && char::from_u32(codepoint).is_some());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_count_as_the_character_they_stand_for() {
        for (text, expected) in [
            ("plain", vec![]),
            ("é", vec![0xE9]),
            (r"\ue0a0b", vec![0xE0A0]),
            (r"\U0001F600", vec![0x1F600]),
            (r"\u{1f600}", vec![0x1F600]),
            (r"\ud83d\ude00", vec![0x1F600]),
            (r"\ud83d and \ude00", vec![]),
            (r"\u00", vec![]),
            (r"\u{}\u{zz}\uwu é", vec![0xE9]),
            (r"\u12é4", vec![0xE9]),
        ] {
            let found: Vec<u32> = characters(text).into_iter().collect();
            assert_eq!(found, expected, "{text}");
        }
    }
}
