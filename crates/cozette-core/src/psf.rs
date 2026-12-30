use std::collections::{BTreeMap, BTreeSet};

use crate::{Font, Glyph};

/// The kernel takes no more, and `fbcon` takes exactly 256 or 512.
const MAX_GLYPHS: usize = 512;

/// The codepoints that go into the console font, read from `psf-subset.txt`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsfSubset {
    codepoints: BTreeSet<u32>,
    /// Codepoints that may lose the pixels outside their cell.
    clipped: BTreeSet<u32>,
}

impl PsfSubset {
    pub fn codepoints(&self) -> &BTreeSet<u32> {
        &self.codepoints
    }

    pub fn clipped(&self) -> &BTreeSet<u32> {
        &self.clipped
    }

    /// Parses the subset format: one hex codepoint or inclusive `first-last` range per line, with
    /// `#` starting a comment. A line starting with `clip` doesn't add anything; it allows glyphs
    /// that are listed elsewhere to be cut off at the cell edge.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut subset = Self::default();
        for (index, line) in text.lines().enumerate() {
            let fail = |what: &str| format!("psf subset line {}: {what}", index + 1);
            let entry = line.split('#').next().unwrap_or_default().trim();
            if entry.is_empty() {
                continue;
            }
            let (range, set) = match entry.strip_prefix("clip ") {
                Some(range) => (range.trim_start(), &mut subset.clipped),
                None => (entry, &mut subset.codepoints),
            };
            let (first, last) = range.split_once('-').unwrap_or((range, range));
            let parse = |hex| {
                u32::from_str_radix(hex, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(u32::from)
                    .ok_or_else(|| fail("expected a hex codepoint or range"))
            };
            let (first, last) = (parse(first)?, parse(last)?);
            if first > last {
                return Err(fail("the range is backwards"));
            }
            for codepoint in first..=last {
                if !set.insert(codepoint) {
                    return Err(fail(&format!("U+{codepoint:04X} is already listed")));
                }
            }
        }
        if let Some(codepoint) = subset.clipped.difference(&subset.codepoints).next() {
            return Err(format!(
                "psf subset: U+{codepoint:04X} is marked clip but not listed"
            ));
        }
        Ok(subset)
    }
}

/// Writes PSF2 with a Unicode table. Subset codepoints the font lacks are skipped.
pub fn write(font: &Font, subset: &PsfSubset) -> Result<Vec<u8>, String> {
    let mut unmarked = Vec::new();
    let mut glyphs = Vec::new();
    for &codepoint in &subset.codepoints {
        let Some(glyph) = font.glyphs.get(&codepoint) else {
            continue;
        };
        let (cell, clipped) = render_cell(font, glyph);
        if clipped && !subset.clipped.contains(&codepoint) {
            unmarked.push(format!("U+{codepoint:04X}"));
        }
        glyphs.push((codepoint, cell));
    }
    if !unmarked.is_empty() {
        return Err(format!(
            "these glyphs have pixels outside the {}x{} cell of a console font: {}. redraw them, or \
             mark them clip in psf-subset.txt to cut those off",
            font.cell_width(),
            font.line_height(),
            unmarked.join(" ")
        ));
    }

    // The kernel erases the screen with slot 0x20 and falls back to ASCII slots by number, without
    // consulting the Unicode table, so ASCII has to sit at its own codepoints.
    let ascii = 0x20..=0x7E;
    let mut free = (0..0x20).chain(0x7F..MAX_GLYPHS);
    let mut slots: BTreeMap<usize, (Vec<u8>, Vec<u32>)> = BTreeMap::new();
    let mut slot_of: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    let (pinned, others): (Vec<_>, Vec<_>) =
        glyphs.into_iter().partition(|(c, _)| ascii.contains(c));
    for (codepoint, cell) in pinned {
        slot_of.entry(cell.clone()).or_insert(codepoint as usize);
        slots.insert(codepoint as usize, (cell, vec![codepoint]));
    }
    for (codepoint, cell) in others {
        if let Some(slot) = slot_of.get(&cell) {
            slots
                .get_mut(slot)
                .expect("slot_of only points at filled slots")
                .1
                .push(codepoint);
            continue;
        }
        let slot = free.next().ok_or_else(|| {
            format!(
                "the psf subset needs more than the {MAX_GLYPHS} glyphs a console font can hold"
            )
        })?;
        slot_of.insert(cell.clone(), slot);
        slots.insert(slot, (cell, vec![codepoint]));
    }

    let length = match slots.last_key_value() {
        Some((&last, _)) if last >= 256 => MAX_GLYPHS,
        _ => 256,
    };
    let (width, height) = (u32::from(font.cell_width()), u32::from(font.line_height()));
    let glyph_size = width.div_ceil(8) * height;
    let has_unicode_table = 1;
    let mut out = vec![0x72, 0xB5, 0x4A, 0x86];
    for field in [
        0,
        32,
        has_unicode_table,
        length as u32,
        glyph_size,
        height,
        width,
    ] {
        out.extend_from_slice(&u32::to_le_bytes(field));
    }
    for slot in 0..length {
        match slots.get(&slot) {
            Some((cell, _)) => out.extend_from_slice(cell),
            None => out.resize(out.len() + glyph_size as usize, 0),
        }
    }
    for slot in 0..length {
        for &codepoint in slots
            .get(&slot)
            .iter()
            .flat_map(|(_, codepoints)| codepoints)
        {
            let c = char::from_u32(codepoint).expect("checked when the subset was parsed");
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
        out.push(0xFF);
    }
    Ok(out)
}

/// The glyph drawn into one cell, and whether any ink fell outside it.
fn render_cell(font: &Font, glyph: &Glyph) -> (Vec<u8>, bool) {
    let (width, height) = (
        usize::from(font.cell_width()),
        usize::from(font.line_height()),
    );
    let stride = width.div_ceil(8);
    let mut cell = vec![0; stride * height];
    let mut clipped = false;
    for (x, y) in glyph.pixels() {
        let row = i32::from(font.ascent()) - 1 - y;
        match (usize::try_from(x), usize::try_from(row)) {
            (Ok(x), Ok(row)) if x < width && row < height => {
                cell[row * stride + x / 8] |= 0x80 >> (x % 8);
            }
            _ => clipped = true,
        }
    }
    (cell, clipped)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;
    use crate::source;

    const HEADER: usize = 32;

    fn font(glyphs: &[(char, &[(i32, i32)])]) -> Font {
        let glyphs = glyphs
            .iter()
            .map(|&(c, ink)| (u32::from(c), Glyph::from_pixels(6, ink).unwrap()))
            .collect();
        Font::new("Test", glyphs)
    }

    #[test]
    fn unmarked_clipping_fails_on_every_side() {
        let plain = PsfSubset::parse("71").unwrap();
        let marked = PsfSubset::parse("71\nclip 71 # one pixel over").unwrap();
        for outside in [(6, 0), (-1, 0), (0, 10), (0, -4)] {
            let font = font(&[('q', &[(0, 9), outside])]);
            let error = write(&font, &plain).unwrap_err();
            assert!(error.contains("U+0071"), "{error}");
            assert!(write(&font.doubled(), &plain).is_err());

            let psf = write(&font, &marked).unwrap();
            let mut cell = [0; 13];
            cell[0] = 0x80;
            assert_eq!(psf[HEADER + 0x71 * 13..][..13], cell);
        }
        let corners = font(&[('q', &[(0, 9), (5, 9), (0, -3), (5, -3)])]);
        assert!(write(&corners, &plain).is_ok());
    }

    #[test]
    fn ascii_keeps_its_slots_and_lookalikes_share_one() {
        let bar: &[_] = &[(1, 0)];
        let font = font(&[(' ', &[]), ('A', bar), ('\u{A0}', &[]), ('Α', bar)]);
        let subset = PsfSubset::parse("20\n41-42\nA0\n391").unwrap();
        let psf = write(&font, &subset).unwrap();
        assert_eq!(psf[16..20], 256u32.to_le_bytes());
        let table: Vec<_> = psf[HEADER + 256 * 13..].split(|&b| b == 0xFF).collect();
        assert_eq!(table[0x20], " \u{A0}".as_bytes());
        assert_eq!(table[0x41], "AΑ".as_bytes());
        assert_eq!(table.iter().filter(|chars| !chars.is_empty()).count(), 2);
    }

    #[test]
    fn mistakes_in_the_subset_are_reported() {
        for text in ["zz", "42-41", "41\n40-42", "clip 41", "D800", "41 42"] {
            assert!(PsfSubset::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_checked_in_subset_exists_and_has_no_stale_marks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        for folder in fs::read_dir(root.join("glyphs")).unwrap() {
            let folder = folder.unwrap();
            if !folder.file_type().unwrap().is_dir() {
                continue;
            }
            for file in fs::read_dir(folder.path()).unwrap() {
                let file = file.unwrap();
                let name = file.file_name().into_string().unwrap();
                if !name.starts_with('.') {
                    let text = fs::read_to_string(file.path()).unwrap();
                    files.push((format!("glyphs/{name}"), text));
                }
            }
        }
        let set = source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap();
        let subset = PsfSubset::parse(include_str!("../../../psf-subset.txt")).unwrap();
        let font = Font::new("Cozette", set.base);
        for codepoint in &subset.codepoints {
            let (_, clipped) = render_cell(&font, &font.glyphs[codepoint]);
            let marked = subset.clipped.contains(codepoint);
            assert_eq!(clipped, marked, "U+{codepoint:04X}");
        }
    }
}
