//! The frozen pre-migration font that every later change is reviewed against.
//!
//! One line per glyph: `codepoint advance left top width rows`, with rows as comma-separated hex,
//! left-aligned to whole bytes. Blank glyphs have `-` for rows. `[name]` starts a variant, which
//! holds only the glyphs that variant draws itself.

use std::{collections::BTreeMap, fmt::Write as _};

use crate::{Glyph, GlyphMap};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlyphSet {
    pub base: GlyphMap,
    pub variants: BTreeMap<String, GlyphMap>,
}

impl GlyphSet {
    /// Serializes the baseline, with `provenance` lines as leading comments.
    pub fn to_text(&self, provenance: &[String]) -> String {
        let mut out = String::new();
        for line in provenance {
            writeln!(out, "# {line}").unwrap();
        }
        write_glyphs(&mut out, &self.base);
        for (name, glyphs) in &self.variants {
            writeln!(out, "[{name}]").unwrap();
            write_glyphs(&mut out, glyphs);
        }
        out
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut baseline = Self::default();
        let mut variant: Option<String> = None;
        for (index, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fail = |what: &str| format!("baseline line {}: {what}", index + 1);
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                if baseline.variants.contains_key(name) {
                    return Err(fail("repeated variant"));
                }
                baseline.variants.insert(name.to_owned(), GlyphMap::new());
                variant = Some(name.to_owned());
                continue;
            }
            let (codepoint, glyph) = parse_line(line).ok_or_else(|| fail("malformed glyph"))?;
            let glyphs = match &variant {
                Some(name) => baseline.variants.get_mut(name).expect("inserted above"),
                None => &mut baseline.base,
            };
            if glyphs.insert(codepoint, glyph).is_some() {
                return Err(fail("repeated codepoint"));
            }
        }
        Ok(baseline)
    }
}

fn write_glyphs(out: &mut String, glyphs: &GlyphMap) {
    for (codepoint, glyph) in glyphs {
        write!(out, "{codepoint:04X} ").unwrap();
        write_glyph(out, glyph);
        out.push('\n');
    }
}

fn parse_line(line: &str) -> Option<(u32, Glyph)> {
    let (codepoint, glyph) = line.split_once(' ')?;
    Some((
        u32::from_str_radix(codepoint, 16).ok()?,
        parse_glyph(glyph)?,
    ))
}

/// Appends a glyph as `advance left top width rows`.
pub fn write_glyph(out: &mut String, glyph: &Glyph) {
    write!(
        out,
        "{} {} {} {} ",
        glyph.advance(),
        glyph.left(),
        glyph.top(),
        glyph.width()
    )
    .unwrap();
    if glyph.is_blank() {
        out.push('-');
    }
    let digits = usize::from(glyph.width()).div_ceil(8) * 2;
    for (index, bits) in glyph.rows().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!("{bits:08X}")[..digits]);
    }
}

/// Reads what [`write_glyph`] writes. Returns `None` if it's malformed or not cropped to its ink.
pub fn parse_glyph(text: &str) -> Option<Glyph> {
    let mut fields = text.split(' ');
    let advance = fields.next()?.parse().ok()?;
    let left: i32 = fields.next()?.parse().ok()?;
    let top: i32 = fields.next()?.parse().ok()?;
    let width: u8 = fields.next()?.parse().ok()?;
    let rows = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    let mut pixels = Vec::new();
    let height = if rows == "-" {
        0
    } else {
        rows.split(',').count()
    };
    if height > 0 {
        for (y, row) in (0i32..).zip(rows.split(',')) {
            let bits = u32::from_str_radix(row, 16)
                .ok()?
                .checked_shl(32u32.checked_sub(row.len() as u32 * 4)?)?;
            pixels.extend(
                (0..32)
                    .filter(|x| bits & (1 << (31 - x)) != 0)
                    .map(|x| (left + x, top - y)),
            );
        }
    }
    let glyph = Glyph::from_pixels(advance, &pixels)?;
    // Anything that isn't in the canonical crop was edited by hand.
    let crop = (glyph.left().into(), glyph.top().into(), glyph.width());
    (crop == (left, top, width) && glyph.height() == height).then_some(glyph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_overhangs_blanks_and_variants() {
        let glyph = |advance, ink: &[(i32, i32)]| Glyph::from_pixels(advance, ink).unwrap();
        let mut baseline = GlyphSet::default();
        baseline.base.insert(0x20, glyph(6, &[]));
        baseline.base.insert(0x191, glyph(6, &[(-1, -3), (5, 7)]));
        baseline.base.insert(0x1F600, glyph(12, &[(0, 0), (11, 9)]));
        baseline
            .variants
            .insert("crossed-seven".into(), [(0x37, glyph(6, &[(1, 3)]))].into());
        let text = baseline.to_text(&["provenance".into()]);
        assert_eq!(GlyphSet::parse(&text).unwrap(), baseline);
    }

    #[test]
    fn hand_edits_that_break_the_crop_are_rejected() {
        assert!(GlyphSet::parse("0041 6 1 0 5 F8\n").is_ok());
        assert!(GlyphSet::parse("0041 6 1 0 5 78\n").is_err());
        assert!(GlyphSet::parse("0041 6 1 0 5 F8,00\n").is_err());
        assert!(GlyphSet::parse("0041 6 0 0 0 -\n0041 6 0 0 0 -\n").is_err());
    }
}
