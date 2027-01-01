//! A PSF2 reader, because the published ones can't prove much: `psf2` looks ASCII up by glyph
//! index instead of through the unicode table, and neither it nor `psf` can list what is mapped.
//!
//! Layout: a header of eight little-endian `u32`s, the glyphs, then one unicode table entry per
//! glyph. An entry is UTF-8 characters, then any number of 0xFE-prefixed combining sequences, then
//! 0xFF.

use std::collections::{BTreeMap, BTreeSet};

use cozette_core::{
    Font,
    font::{ASCENT, CELL_WIDTH, DESCENT},
};

use crate::{Problem, Report};

const MAGIC: [u8; 4] = [0x72, 0xB5, 0x4A, 0x86];
const HAS_UNICODE_TABLE: usize = 1;

/// Checks that a PSF2 font maps exactly `codepoints`. Ink outside the cell can't be stored, so
/// every glyph that has some must be listed in `clipped`. So must glyphs whose advance isn't one
/// cell.
pub fn verify_psf(
    bytes: &[u8],
    expected: &Font,
    codepoints: &BTreeSet<u32>,
    clipped: &BTreeSet<u32>,
) -> Vec<Problem> {
    let mut report = Report::default();
    let font = match Psf::parse(bytes) {
        Ok(font) => font,
        Err(error) => {
            report.file(format!("not a readable PSF2: {error}"));
            return report.problems;
        }
    };
    let scale = i32::from(expected.scale);
    let ascent = i32::from(ASCENT) * scale;
    let width = i32::from(CELL_WIDTH) * scale;
    let height = i32::from(ASCENT + DESCENT) * scale;
    let cell = (width as usize, height as usize);
    if (font.width, font.height) != cell {
        report.check("cell size", (font.width, font.height), cell);
        return report.problems;
    }

    let mapped = font.mapping(&mut report);
    let mut wanted = Vec::new();
    for &codepoint in codepoints {
        match expected.glyphs.get(&codepoint) {
            Some(glyph) => wanted.push((codepoint, glyph)),
            None => report.glyph(codepoint, "in the PSF subset, but there is no such glyph"),
        }
    }
    for (codepoint, glyph, index) in report.pair(wanted.into_iter(), mapped) {
        let (inside, outside): (Vec<_>, Vec<_>) = glyph
            .pixels()
            .partition(|&(x, y)| (0..width).contains(&x) && (ascent - height..ascent).contains(&y));
        if !clipped.contains(&codepoint) {
            report.advance(codepoint, width.into(), glyph.advance().into());
            if !outside.is_empty() {
                report.glyph(codepoint, crate::describe("clipped", &outside));
            }
        }
        let mut pixels = Vec::new();
        let mut dirty_padding = false;
        for (row, bytes) in font.glyph(index).chunks_exact(font.stride()).enumerate() {
            for x in (0..bytes.len() * 8).filter(|x| bytes[x / 8] & 0x80 >> (x % 8) != 0) {
                if x < font.width {
                    pixels.push((x as i32, ascent - 1 - row as i32));
                } else {
                    dirty_padding = true;
                }
            }
        }
        if dirty_padding {
            report.glyph(codepoint, "has padding bits set");
        }
        report.ink(codepoint, pixels, inside.into_iter());
    }
    report.problems
}

struct Psf<'a> {
    width: usize,
    height: usize,
    glyphs: &'a [u8],
    /// One unicode table entry per glyph, without terminators.
    entries: Vec<&'a [u8]>,
}

impl<'a> Psf<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        let rest = bytes.strip_prefix(&MAGIC).ok_or("wrong magic")?;
        let header = rest.get(..28).ok_or("truncated header")?;
        let field = |index: usize| {
            let start = index * 4;
            u32::from_le_bytes(header[start..start + 4].try_into().expect("4 bytes")) as usize
        };
        let [
            version,
            header_size,
            flags,
            count,
            glyph_size,
            height,
            width,
        ] = std::array::from_fn(field);
        if version != 0 {
            return Err(format!("unknown version {version}"));
        }
        if header_size < 32 {
            return Err(format!("header size is {header_size}"));
        }
        if flags != HAS_UNICODE_TABLE {
            return Err(format!("flags are {flags:#x}, expected a unicode table"));
        }
        if width == 0 || height == 0 || height.checked_mul(width.div_ceil(8)) != Some(glyph_size) {
            return Err(format!(
                "{glyph_size} bytes per glyph doesn't fit {width}x{height}"
            ));
        }
        let glyphs_end = count
            .checked_mul(glyph_size)
            .and_then(|size| size.checked_add(header_size))
            .filter(|&end| end <= bytes.len())
            .ok_or("truncated glyphs")?;
        let mut entries: Vec<_> = bytes[glyphs_end..].split(|&byte| byte == 0xFF).collect();
        if entries.pop().is_some_and(|tail| !tail.is_empty()) {
            return Err("unterminated unicode table".into());
        }
        if entries.len() != count {
            return Err(format!(
                "{} unicode table entries for {count} glyphs",
                entries.len()
            ));
        }
        Ok(Self {
            width,
            height,
            glyphs: &bytes[header_size..glyphs_end],
            entries,
        })
    }

    fn stride(&self) -> usize {
        self.width.div_ceil(8)
    }

    fn glyph(&self, index: usize) -> &'a [u8] {
        let size = self.stride() * self.height;
        &self.glyphs[index * size..][..size]
    }

    fn mapping(&self, report: &mut Report) -> BTreeMap<u32, usize> {
        let mut mapping = BTreeMap::new();
        for (index, entry) in self.entries.iter().enumerate() {
            let mut parts = entry.split(|&byte| byte == 0xFE);
            let Ok(singles) = std::str::from_utf8(parts.next().unwrap_or_default()) else {
                report.file(format!("unicode table entry {index} is not UTF-8"));
                continue;
            };
            if parts.next().is_some() {
                report.file(format!("glyph {index} is mapped from a combining sequence"));
            }
            for codepoint in singles.chars().map(u32::from) {
                if mapping.insert(codepoint, index).is_some() {
                    report.glyph(codepoint, "mapped more than once");
                }
            }
        }
        mapping
    }
}
