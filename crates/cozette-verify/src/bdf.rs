//! A BDF reader, because the only one under a permissive license can't prove much: `bdf-parser`
//! silently drops malformed hex, the split of bitmaps into rows, and wrong counts. It also needs
//! nom 6, which future versions of Rust will reject.
//!
//! It follows the Glyph Bitmap Distribution Format 2.1 spec, except that metrics may not be left to
//! the vector or default forms that 2.2 added.

use std::collections::BTreeMap;

use cozette_core::{
    Font,
    font::{ASCENT, DESCENT, VT100_GRAPHICS},
};

use crate::{Problem, Report};

pub fn verify_bdf(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    let font = match std::str::from_utf8(bytes)
        .map_err(|error| error.to_string())
        .and_then(|text| Bdf::parse(text, &mut report))
    {
        Ok(font) => font,
        Err(error) => {
            report.file(format!("not a readable BDF: {error}"));
            return report.problems;
        }
    };
    check_header(&font, expected, &mut report);

    let mut glyphs = BTreeMap::new();
    for glyph in &font.glyphs {
        let Some(codepoint) = glyph.codepoint else {
            continue;
        };
        if glyphs.insert(codepoint, glyph).is_some() {
            report.glyph(codepoint, "encoded more than once");
        }
    }
    // X programs use the places of control characters for box drawing.
    let graphics = (1..).zip(VT100_GRAPHICS);
    let graphics =
        graphics.filter_map(|(slot, c)| Some((slot, expected.glyphs.get(&u32::from(c))?)));
    let others = expected.glyphs.iter().map(|(&c, g)| (c, g));
    let wanted = graphics.chain(others.filter(|(c, _)| !(1..0x20).contains(c)));
    for (codepoint, wanted, glyph) in report.pair(wanted, glyphs) {
        let [advance, vertical] = glyph.advance;
        // Accents take up the cell they're drawn in, instead of hanging over the one before.
        let shift = match wanted.advance() {
            0 => i32::from(expected.cell_width()),
            _ => 0,
        };
        report.advance(
            codepoint,
            advance.into(),
            i64::from(wanted.advance()) + i64::from(shift),
        );
        if vertical != 0 {
            report.glyph(codepoint, "has a vertical advance");
        }
        if !glyph.bounds.fits_in(&font.bounds) {
            report.glyph(codepoint, "BBX sticks out of FONTBOUNDINGBOX");
        }
        match glyph.ink() {
            Some((pixels, clean)) => {
                if !clean {
                    report.glyph(codepoint, "BITMAP has padding bits set");
                }
                let wanted = wanted.pixels().map(|(x, y)| (x + shift, y));
                report.ink(codepoint, pixels, wanted);
            }
            None => report.glyph(codepoint, "BITMAP rows don't match BBX"),
        }
    }
    report.problems
}

fn check_header(font: &Bdf, expected: &Font, report: &mut Report) {
    let pixel_size = i32::from(ASCENT + DESCENT) * i32::from(expected.scale);
    let is_bold = |weight: &str| weight.to_lowercase().contains("bold");

    let family = font.text("FAMILY_NAME");
    report.check("FAMILY_NAME", family.as_ref(), Some(&expected.family));
    match font.text("WEIGHT_NAME") {
        Some(weight) if is_bold(&weight) == expected.is_bold() => {}
        weight => report.file(format!(
            "WEIGHT_NAME is {weight:?}, but bold should be {}",
            expected.is_bold()
        )),
    }
    for (name, value) in [("FONT_ASCENT", ASCENT), ("FONT_DESCENT", DESCENT)] {
        let value = i32::from(value) * i32::from(expected.scale);
        report.check(name, font.number(name), Some(value));
    }
    if font.properties.contains_key("PIXEL_SIZE") {
        report.check("PIXEL_SIZE", font.number("PIXEL_SIZE"), Some(pixel_size));
    }

    // X finds fonts by this name, so it has to agree with the properties.
    let fields: Vec<_> = font.name.split('-').collect();
    if fields.len() != 15 || !fields[0].is_empty() {
        report.file(format!("FONT {:?} is not an XLFD name", font.name));
        return;
    }
    report.check("XLFD family", fields[2], &expected.family);
    report.check("XLFD boldness", is_bold(fields[3]), expected.is_bold());
    report.check("XLFD pixel size", fields[7], &pixel_size.to_string());
    // Claiming one width when there are two makes Xft space everything like the widest glyph.
    let cell = expected.cell_width();
    let mut advances = (expected.glyphs.values()).map(|glyph| match glyph.advance() {
        0 => cell,
        advance => advance,
    });
    let first = advances.next();
    let spacing = if advances.all(|advance| Some(advance) == first) {
        "M"
    } else {
        "P"
    };
    report.check("XLFD spacing", fields[11], spacing);
    if let Some(property) = font.text("SPACING") {
        report.check("SPACING", property.as_ref(), spacing);
    }
    let charset = format!("{}-{}", fields[13], fields[14]).to_uppercase();
    report.check("XLFD charset", charset.as_str(), "ISO10646-1");
}

struct Bdf<'a> {
    name: &'a str,
    bounds: Bounds,
    /// Values as written, so strings still have their quotes.
    properties: BTreeMap<&'a str, &'a str>,
    glyphs: Vec<BdfGlyph<'a>>,
}

struct BdfGlyph<'a> {
    /// `None` if the glyph isn't encoded.
    codepoint: Option<u32>,
    advance: [i32; 2],
    bounds: Bounds,
    rows: Vec<&'a str>,
}

struct Bounds {
    width: usize,
    height: usize,
    left: i32,
    bottom: i32,
}

impl<'a> Bdf<'a> {
    fn parse(text: &'a str, report: &mut Report) -> Result<Self, String> {
        let mut lines = Lines(text.lines().enumerate());
        let (version, _) = lines.value("STARTFONT")?;
        if !version.starts_with("2.") {
            return Err(format!("unknown version {version}"));
        }
        let (name, _) = lines.value("FONT")?;
        let bounds = Bounds::parse(lines.value("FONTBOUNDINGBOX")?)?;

        let declared = lines.number("STARTPROPERTIES")?;
        let mut properties = BTreeMap::new();
        let mut count = 0;
        loop {
            let (keyword, value, at) = lines.next()?;
            if keyword == "ENDPROPERTIES" {
                break;
            }
            count += 1;
            if properties.insert(keyword, value).is_some() {
                return Err(format!("line {at}: repeated property {keyword}"));
            }
        }
        report.check("STARTPROPERTIES count", declared, count);

        let declared = lines.number("CHARS")?;
        let mut glyphs = Vec::new();
        loop {
            match lines.next()? {
                ("STARTCHAR", ..) => glyphs.push(BdfGlyph::parse(&mut lines)?),
                ("ENDFONT", ..) => break,
                ("COMMENT", ..) => {}
                (keyword, _, at) => return Err(format!("line {at}: unexpected {keyword}")),
            }
        }
        report.check("CHARS", declared, glyphs.len() as i64);
        if let Ok((keyword, _, at)) = lines.next() {
            return Err(format!("line {at}: {keyword} after ENDFONT"));
        }
        Ok(Self {
            name,
            bounds,
            properties,
            glyphs,
        })
    }

    fn text(&self, property: &str) -> Option<String> {
        let quoted = self.properties.get(property)?;
        let inner = quoted.strip_prefix('"')?.strip_suffix('"')?;
        Some(inner.replace("\"\"", "\""))
    }

    fn number(&self, property: &str) -> Option<i32> {
        self.properties.get(property)?.parse().ok()
    }
}

impl<'a> BdfGlyph<'a> {
    fn parse(lines: &mut Lines<'a>) -> Result<Self, String> {
        let (encoding, at) = lines.value("ENCODING")?;
        // Unencoded glyphs may have a second number, for whatever other encoding they have.
        let codepoint = match encoding.split_whitespace().next() {
            Some("-1") => None,
            _ => Some(
                encoding
                    .parse()
                    .ok()
                    .filter(|&codepoint| codepoint <= 0x10FFFF)
                    .ok_or_else(|| format!("line {at}: bad ENCODING {encoding}"))?,
            ),
        };
        let advance = numbers(lines.value("DWIDTH")?)?;
        let bounds = Bounds::parse(lines.value("BBX")?)?;
        lines.value("BITMAP")?;
        let mut rows = Vec::new();
        loop {
            match lines.next()? {
                ("ENDCHAR", ..) => break,
                (row, "", _) => rows.push(row),
                (_, _, at) => return Err(format!("line {at}: malformed BITMAP row")),
            }
        }
        Ok(Self {
            codepoint,
            advance,
            bounds,
            rows,
        })
    }

    /// The ink, and whether all bits past the width are zero. `None` if the rows have the wrong
    /// shape.
    fn ink(&self) -> Option<(Vec<(i32, i32)>, bool)> {
        let Bounds {
            width,
            height,
            left,
            bottom,
        } = self.bounds;
        // Rows without any pixels have no digits either, and may be left out.
        if width == 0 && self.rows.iter().all(|row| row.is_empty()) {
            return Some((Vec::new(), true));
        }
        if self.rows.len() != height {
            return None;
        }
        let mut pixels = Vec::new();
        let mut clean = true;
        for (y, row) in (0..height as i32).rev().zip(&self.rows) {
            if row.len() != width.div_ceil(8) * 2 {
                return None;
            }
            for (index, digit) in row.chars().enumerate() {
                let bits = digit.to_digit(16)?;
                for x in (0..4).filter(|x| bits & 0b1000 >> x != 0) {
                    let x = index * 4 + x;
                    if x < width {
                        pixels.push((left + x as i32, bottom + y));
                    } else {
                        clean = false;
                    }
                }
            }
        }
        Some((pixels, clean))
    }
}

impl Bounds {
    fn parse(line: (&str, usize)) -> Result<Self, String> {
        let [width, height, left, bottom] = numbers::<i16, 4>(line)?;
        let size = |value| {
            usize::try_from(value).map_err(|_| format!("line {}: negative bounding box", line.1))
        };
        Ok(Self {
            width: size(width)?,
            height: size(height)?,
            left: left.into(),
            bottom: bottom.into(),
        })
    }

    fn fits_in(&self, outer: &Self) -> bool {
        let fits = |start: i32, size: usize, outer_start: i32, outer_size: usize| {
            start >= outer_start && start + size as i32 <= outer_start + outer_size as i32
        };
        self.width == 0
            || self.height == 0
            || (fits(self.left, self.width, outer.left, outer.width)
                && fits(self.bottom, self.height, outer.bottom, outer.height))
    }
}

fn numbers<T: std::str::FromStr, const N: usize>(
    (value, at): (&str, usize),
) -> Result<[T; N], String> {
    let parsed: Result<Vec<T>, _> = value.split_whitespace().map(str::parse).collect();
    parsed
        .ok()
        .and_then(|numbers| numbers.try_into().ok())
        .ok_or_else(|| format!("line {at}: expected {N} number(s), got {value:?}"))
}

/// Lines as keyword, value and line number.
struct Lines<'a>(std::iter::Enumerate<std::str::Lines<'a>>);

impl<'a> Lines<'a> {
    fn next(&mut self) -> Result<(&'a str, &'a str, usize), String> {
        let (index, line) = self.0.next().ok_or("file ends early")?;
        let line = line.trim();
        let (keyword, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        Ok((keyword, value.trim_start(), index + 1))
    }

    /// Skips to a keyword and returns its value. Only keywords that aren't checked may be skipped.
    fn value(&mut self, wanted: &str) -> Result<(&'a str, usize), String> {
        loop {
            let (keyword, value, at) = self.next()?;
            match keyword {
                _ if keyword == wanted => return Ok((value, at)),
                "COMMENT" | "SIZE" | "CONTENTVERSION" | "SWIDTH" | "ATTRIBUTES" => {}
                _ => return Err(format!("line {at}: expected {wanted}, got {keyword:?}")),
            }
        }
    }

    fn number(&mut self, wanted: &str) -> Result<i64, String> {
        let [number] = numbers(self.value(wanted)?)?;
        Ok(number)
    }
}
