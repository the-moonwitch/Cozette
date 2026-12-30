//! Reads the bitmap strike out of a FontForge `.sfd`, once, to freeze the baseline.
//!
//! The outlines in Cozette's `.sfd` are empty, so only the `BDFChar` records matter.
//! `BDFRefChar` records stack another glyph's ink on top (が is か plus its own dakuten).

use std::collections::BTreeMap;

use cozette_core::{Glyph, GlyphMap};

struct Record {
    codepoint: u32,
    advance: u8,
    ink: Vec<(i32, i32)>,
    /// `(glyph id, dx, dy)` of every glyph stacked onto this one.
    refs: Vec<(u32, i32, i32)>,
}

pub fn parse(text: &str) -> Result<GlyphMap, String> {
    let mut records: BTreeMap<u32, Record> = BTreeMap::new();
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let fail = |what: &str| format!("sfd line {}: {what}", index + 1);
        if let Some(header) = line.strip_prefix("BDFChar: ") {
            let fields = numbers(header.split(' ')).ok_or_else(|| fail("malformed BDFChar"))?;
            let [id, codepoint, advance, left, right, bottom, top] = fields[..] else {
                return Err(fail("BDFChar needs 7 fields"));
            };
            let data = lines.next().ok_or_else(|| fail("missing bitmap"))?.1;
            let bytes = ascii85(data.trim()).ok_or_else(|| fail("malformed bitmap"))?;
            let stride = (right - left) as usize / 8 + 1;
            let mut ink = Vec::new();
            for (y, row) in (bottom..=top).rev().zip(bytes.chunks(stride)) {
                ink.extend(
                    (left..=right)
                        .zip(0usize..)
                        .filter(|&(_, bit)| row[bit / 8] & (0x80 >> (bit % 8)) != 0)
                        .map(|(x, _)| (x, y)),
                );
            }
            if bytes.len() < stride * (top - bottom + 1) as usize {
                return Err(fail("bitmap is shorter than its box"));
            }
            let record = Record {
                codepoint: codepoint.try_into().map_err(|_| fail("unencoded glyph"))?,
                advance: advance
                    .try_into()
                    .map_err(|_| fail("advance out of range"))?,
                ink,
                refs: Vec::new(),
            };
            if records.insert(id as u32, record).is_some() {
                return Err(fail("repeated glyph id"));
            }
        } else if let Some(reference) = line.strip_prefix("BDFRefChar: ") {
            // The last field is only whether the reference was selected in the editor.
            let fields = numbers(reference.split(' ').take(4))
                .ok_or_else(|| fail("malformed BDFRefChar"))?;
            let [id, target, dx, dy] = fields[..] else {
                return Err(fail("BDFRefChar needs 4 numbers"));
            };
            records
                .get_mut(&(id as u32))
                .ok_or_else(|| fail("reference from an unknown glyph"))?
                .refs
                .push((target as u32, dx, dy));
        }
    }

    let mut glyphs = GlyphMap::new();
    for (&id, record) in &records {
        let mut ink = Vec::new();
        collect_ink(&records, id, (0, 0), 0, &mut ink)?;
        let glyph = Glyph::from_pixels(record.advance, &ink)
            .ok_or_else(|| format!("U+{:04X} doesn't fit the glyph model", record.codepoint))?;
        if glyphs.insert(record.codepoint, glyph).is_some() {
            return Err(format!("U+{:04X} is encoded twice", record.codepoint));
        }
    }
    Ok(glyphs)
}

fn collect_ink(
    records: &BTreeMap<u32, Record>,
    id: u32,
    (dx, dy): (i32, i32),
    depth: usize,
    out: &mut Vec<(i32, i32)>,
) -> Result<(), String> {
    let record = records
        .get(&id)
        .ok_or_else(|| format!("reference to unknown glyph {id}"))?;
    if depth > records.len() {
        return Err(format!("glyph {id} references itself"));
    }
    out.extend(record.ink.iter().map(|&(x, y)| (x + dx, y + dy)));
    for &(target, rx, ry) in &record.refs {
        collect_ink(records, target, (dx + rx, dy + ry), depth + 1, out)?;
    }
    Ok(())
}

fn numbers<'a>(fields: impl Iterator<Item = &'a str>) -> Option<Vec<i32>> {
    fields.map(|field| field.parse().ok()).collect()
}

/// PostScript-style ascii85: `z` is four zero bytes, and a short final group of `n` digits
/// carries `n - 1` bytes.
fn ascii85(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some(&first) = rest.first() {
        if first == b'z' {
            out.extend([0; 4]);
            rest = &rest[1..];
            continue;
        }
        let (group, tail) = rest.split_at(rest.len().min(5));
        let mut value = 0u32;
        for index in 0..5 {
            let digit = group
                .get(index)
                .copied()
                .unwrap_or(b'u')
                .checked_sub(b'!')?;
            if digit > 84 {
                return None;
            }
            value = value.wrapping_mul(85).wrapping_add(digit.into());
        }
        out.extend(&value.to_be_bytes()[..group.len() - 1]);
        rest = tail;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_stack_ink_at_their_offset() {
        // `J,` is 0x80: a single pixel at the top left of the box.
        let glyphs = parse(
            "BDFChar: 0 65 6 0 0 0 0\nJ,\nBDFChar: 1 66 12 2 2 5 5\nJ,\nBDFRefChar: 1 0 1 -1 N\n",
        )
        .unwrap();
        assert_eq!(
            glyphs[&66],
            Glyph::from_pixels(12, &[(2, 5), (1, -1)]).unwrap()
        );
    }

    #[test]
    fn truncated_bitmaps_are_errors() {
        assert!(parse("BDFChar: 0 65 6 0 0 0 3\nJ,\n").is_err());
    }
}
