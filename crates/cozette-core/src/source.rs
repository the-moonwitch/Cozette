//! The text files Cozette is drawn in, one per glyph or ligature.
//!
//! ```text
//! .|......|
//! .|.#####|
//! .|.#....|
//! .|.####.|
//! .|.#....|
//! .+.#....+
//! .|.#....|
//! #|#.....|
//! ```
//!
//! `#` is ink and `.` is blank. The two bars mark the origin and the advance, so the gap between
//! them is the glyph's width, and ink outside them overhangs into the neighbouring cells. The row
//! sitting on the baseline has `+` for bars.

use std::{fs, ops::RangeInclusive, path::Path};

use crate::{
    Glyph, GlyphSet,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    glyph::LEFTMOST,
};

/// Where the drawings are, from the repo root.
pub const FOLDERS: [&str; 3] = ["glyphs", "variants", "ligatures"];

/// Every file in some folders of a checkout, as its path from `root` and its contents, sorted.
pub fn load(root: &Path, folders: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut files = Vec::new();
    for folder in folders {
        collect(root, folder, &mut files)?;
    }
    files.sort();
    Ok(files)
}

fn collect(root: &Path, folder: &str, files: &mut Vec<(String, String)>) -> Result<(), String> {
    let fail = |path: &str, e| format!("{path}: {e}");
    for entry in fs::read_dir(root.join(folder)).map_err(|e| fail(folder, e))? {
        let entry = entry.map_err(|e| fail(folder, e))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{folder}: a file name isn't valid text"))?;
        // Finder and editors leave these around.
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{folder}/{name}");
        if entry.file_type().map_err(|e| fail(&path, e))?.is_dir() {
            collect(root, &path, files)?;
        } else {
            let text = fs::read_to_string(entry.path()).map_err(|e| fail(&path, e))?;
            files.push((path, text));
        }
    }
    Ok(())
}

/// Draws a glyph, padded to the full line height.
pub fn draw(glyph: &Glyph) -> String {
    let advance = i32::from(glyph.advance());
    let (left, top) = (i32::from(glyph.left()), i32::from(glyph.top()));
    let right = left + i32::from(glyph.width());
    let bottom = top + 1 - glyph.height() as i32;
    let (mut columns, mut rows) = (0..advance, -i32::from(DESCENT)..i32::from(ASCENT));
    if !glyph.is_blank() {
        columns = left.min(0)..right.max(advance);
        rows = rows.start.min(bottom)..rows.end.max(top + 1);
    }

    let mut out = String::with_capacity(rows.len() * (columns.len() + 3));
    for y in rows.rev() {
        let bar = if y == 0 { '+' } else { '|' };
        let bits = usize::try_from(top - y)
            .ok()
            .and_then(|row| glyph.rows().get(row))
            .copied()
            .unwrap_or(0);
        for x in columns.clone() {
            if x == 0 {
                out.push(bar);
            }
            if x == advance {
                out.push(bar);
            }
            let ink = (left..right).contains(&x) && bits & (LEFTMOST >> (x - left)) != 0;
            out.push(if ink { '#' } else { '.' });
        }
        // Without overhang the closing bar comes after the last column, and a glyph with no
        // columns at or past the origin still needs both.
        if columns.end <= 0 {
            out.push(bar);
        }
        if columns.end <= advance {
            out.push(bar);
        }
        out.push('\n');
    }
    out
}

/// Reads a drawing. Blank rows and blanks after the second bar are optional.
pub fn read(text: &str) -> Result<Glyph, String> {
    let rows: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut baseline = None;
    let mut bars = None;
    for (index, row) in rows.iter().enumerate() {
        let fail = |what: String| format!("line {}: {what}", index + 1);
        if let Some(odd) = row.chars().find(|c| !".#|+".contains(*c)) {
            return Err(fail(format!(
                "`{odd}` doesn't belong here; use `#` for ink and `.` for blank"
            )));
        }
        let bar = if row.contains('+') { b'+' } else { b'|' };
        let found: Vec<usize> = (0..row.len())
            .filter(|&at| matches!(row.as_bytes()[at], b'|' | b'+'))
            .collect();
        let [first, second] = found[..] else {
            return Err(fail(format!("expected 2 bars, found {}", found.len())));
        };
        if row.as_bytes()[first] != row.as_bytes()[second] {
            return Err(fail("the baseline row needs `+` for both bars".into()));
        }
        if bar == b'+' && baseline.replace(index).is_some() {
            return Err(fail("there can only be one baseline row".into()));
        }
        if *bars.get_or_insert((first, second)) != (first, second) {
            return Err(fail("the bars don't line up with the first line".into()));
        }
    }
    let (Some(baseline), Some((origin, end))) = (baseline, bars) else {
        return Err("the row on the baseline needs `+` for its bars".into());
    };

    let mut pixels = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let y = baseline as i32 - index as i32;
        for (at, _) in row.match_indices('#') {
            let bars_before = usize::from(at > origin) + usize::from(at > end);
            pixels.push(((at - bars_before) as i32 - origin as i32, y));
        }
    }
    u8::try_from(end - origin - 1)
        .ok()
        .and_then(|advance| Glyph::from_pixels(advance, &pixels))
        .ok_or_else(|| "the drawing is too big".into())
}

/// What a file has the drawing for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place<'a> {
    /// `variant` is `None` for the base font.
    Glyph {
        variant: Option<&'a str>,
        codepoint: u32,
    },
    /// Several characters in a row.
    Ligature(Vec<u32>),
}

/// What a `/`-separated path is for.
///
/// Only the codepoints at the start of a file name matter. The rest of the name, and the block
/// folders, are for people. A ligature's codepoints have to be in capitals, because `dead` could
/// be either.
pub fn locate(path: &str) -> Result<Place<'_>, String> {
    let mut parts = path.split('/');
    let variant = match (parts.next(), parts.next()) {
        (Some("glyphs"), Some(_)) => None,
        (Some("variants"), Some(name)) => Some(name),
        (Some("ligatures"), Some(_)) => return locate_ligature(path),
        _ => return Err(format!("{path}: not in glyphs/, ligatures/ or a variant")),
    };
    let codepoint = segments(path)
        .next()
        .and_then(codepoint)
        .ok_or_else(|| format!("{path}: the file name has to start with a codepoint"))?;
    Ok(Place::Glyph { variant, codepoint })
}

fn locate_ligature(path: &str) -> Result<Place<'_>, String> {
    let capitals = |digits: &&str| !digits.contains(|c: char| c.is_ascii_lowercase());
    let text: Vec<u32> = segments(path)
        .take_while(capitals)
        .map_while(codepoint)
        .collect();
    if text.len() < 2 {
        return Err(format!(
            "{path}: the file name has to start with the codepoints of at least 2 characters, \
             like 002D-003E"
        ));
    }
    Ok(Place::Ligature(text))
}

/// The parts of a file's name.
fn segments(path: &str) -> impl Iterator<Item = &str> {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.split(['-', '.'])
}

fn codepoint(digits: &str) -> Option<u32> {
    u32::from_str_radix(digits, 16)
        .ok()
        .filter(|&codepoint| digits.len() >= 4 && char::from_u32(codepoint).is_some())
}

/// Reads a hex codepoint, or an inclusive `first-last` range of them.
pub fn codepoints(text: &str) -> Result<RangeInclusive<u32>, &'static str> {
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    let parse = |hex| {
        let codepoint = u32::from_str_radix(hex, 16).ok();
        codepoint
            .filter(|&codepoint| char::from_u32(codepoint).is_some())
            .ok_or("expected a codepoint like 01B3, or a range like 01B3-01B4")
    };
    let (first, last) = (parse(first)?, parse(last)?);
    if first > last {
        return Err("the range is backwards");
    }
    Ok(first..=last)
}

/// What comes after the codepoint in a file name.
pub fn own_name(file: &str) -> &str {
    let stem = file.strip_suffix(".txt").unwrap_or(file);
    stem.split_once('-').map_or("", |(_, name)| name)
}

/// Assembles a font from its files, given as `/`-separated paths relative to the repo root.
pub fn assemble<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<GlyphSet, String> {
    let mut set = GlyphSet::default();
    for (path, text) in files {
        let glyph = read(text).map_err(|e| format!("{path}: {e}"))?;
        let (replaced, what) = match locate(path)? {
            Place::Glyph { variant, codepoint } => {
                let glyphs = match variant {
                    Some(name) => set.variants.entry(name.to_owned()).or_default(),
                    None => &mut set.base,
                };
                let replaced = glyphs.insert(codepoint, glyph);
                (replaced, format!("U+{codepoint:04X}"))
            }
            Place::Ligature(text) => {
                check_ligature(&text, &glyph).map_err(|e| format!("{path}: {e}"))?;
                (set.ligatures.insert(text, glyph), "this ligature".into())
            }
        };
        if replaced.is_some() {
            return Err(format!("{path}: {what} is drawn in another file too"));
        }
    }
    Ok(set)
}

/// Ligatures get cut into one piece for each cell, so they have to fill cells exactly.
fn check_ligature(text: &[u32], glyph: &Glyph) -> Result<(), String> {
    /// More wouldn't fit in a glyph.
    const LONGEST: usize = 5;

    if text.len() > LONGEST {
        return Err(format!(
            "a ligature can be for {LONGEST} characters at most"
        ));
    }
    let wanted = text.len() as u8 * CELL_WIDTH;
    if glyph.advance() != wanted {
        return Err(format!(
            "a ligature for {} characters has to be {wanted} pixels wide, not {}",
            text.len(),
            glyph.advance()
        ));
    }
    let left = i32::from(glyph.left());
    if left < 0 || left + i32::from(glyph.width()) > i32::from(wanted) {
        return Err("a ligature can't have ink outside the bars".into());
    }
    Ok(())
}

/// What a glyph's file is usually called.
pub(crate) fn file_name(codepoint: u32, name: &str) -> String {
    let dash = if name.is_empty() { "" } else { "-" };
    format!("{codepoint:04X}{dash}{}.txt", slug(name))
}

fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    words.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings;

    #[test]
    fn every_glyph_survives_being_drawn_and_read_back() {
        let set = drawings::all();
        let variants = set.variants.values().flatten();
        for (codepoint, glyph) in set.base.iter().chain(variants) {
            let text = draw(glyph);
            assert_eq!(read(&text).as_ref(), Ok(glyph), "U+{codepoint:04X}\n{text}");
        }
    }

    #[test]
    fn ink_entirely_left_of_a_zero_width_origin_round_trips() {
        for ink in [[(-4, 7), (-2, 8)], [(-3, 0), (2, 0)], [(3, 0), (4, 0)]] {
            for advance in [0, 6] {
                let glyph = Glyph::from_pixels(advance, &ink).unwrap();
                let text = draw(&glyph);
                assert_eq!(read(&text), Ok(glyph), "{text}");
            }
        }
    }

    #[test]
    fn padding_is_optional_but_misaligned_bars_are_not() {
        let tidy = read("|......|.\n+.####.+#\n|......|.\n").unwrap();
        assert_eq!(read("+.####.+#").unwrap(), tidy);
        assert_eq!(read("|......|\r\n+.####.+#\r\n").unwrap(), tidy);
        for broken in [
            "",
            "|......|\n",
            "|......|\n+.....+\n",
            "+......+\n+......+\n",
            "+......|\n",
            "+..x...+\n",
            "+......\n",
        ] {
            assert!(read(broken).is_err(), "{broken:?}");
        }
    }

    #[test]
    fn files_sort_into_the_base_font_and_variants() {
        let dot = "+#.....+\n";
        let set = assemble([
            ("glyphs/0000-basic-latin/0041-a.txt", dot),
            ("variants/crossed-seven/0000-basic-latin/0037.txt", dot),
        ])
        .unwrap();
        assert!(set.base.contains_key(&0x41));
        assert!(set.variants["crossed-seven"].contains_key(&0x37));
        for path in ["glyphs/x/zz.txt", "glyphs/x/41.txt", "other/0041.txt"] {
            assert!(assemble([(path, dot)]).is_err(), "{path}");
        }
        assert!(assemble([("glyphs/a/0041.txt", dot), ("glyphs/b/0041-a.txt", dot)]).is_err());
    }

    #[test]
    fn a_ligature_is_named_after_its_characters_and_fills_their_cells() {
        let wide = "+#..........#+\n";
        let set = assemble([("ligatures/002D-003E-dead-end.txt", wide)]).unwrap();
        assert_eq!(
            set.ligatures.into_keys().collect::<Vec<_>>(),
            [[0x2D, 0x3E]]
        );
        for (path, drawing) in [
            ("ligatures/002D-003E.txt", "+#.....+\n"),
            ("ligatures/002D-003E-003E.txt", wide),
            ("ligatures/002D-003E.txt", "+#..........#+#\n"),
            ("ligatures/002D-arrow.txt", wide),
            ("ligatures/arrow.txt", wide),
        ] {
            assert!(assemble([(path, drawing)]).is_err(), "{path} {drawing}");
        }
        let twice = ["ligatures/002D-003E-a.txt", "ligatures/002D-003E-b.txt"];
        assert!(assemble(twice.map(|path| (path, wide))).is_err());
    }
}
