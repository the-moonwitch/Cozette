//! The pictures in the README, drawn straight from the glyphs the way a terminal would show them.

use std::{
    fs::{self, File},
    io::BufWriter,
    iter::repeat_n,
    path::Path,
};

use cozette_core::{
    Font, Format, GlyphMap, GlyphSet, Recipe,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    source,
    width::{cells, drawn_cells},
};

pub type Color = [u8; 3];

const CELL: usize = CELL_WIDTH as usize;
const LINE: usize = (ASCENT + DESCENT) as usize;
/// Pixels around every picture.
const MARGIN: usize = 12;

/// How big a font pixel is. That's twice its size in the README, so high-resolution screens don't
/// have to blur the pictures.
const SAMPLE_SCALE: usize = 4;
const MAP_SCALE: usize = 2;

/// How many cells the overview is wide.
const OVERVIEW_COLUMNS: usize = 126;
/// How many tables the character map is split into, and the cells from one to the next.
const CHARMAP_TABLES: usize = 3;
const CHARMAP_STEP: usize = 43;

/// What `$NAME$` stands for in the samples, by day and by night. The website has the same colors.
/// The first one is the background, and `$ON_NAME$` puts another one there.
const INKS: [(&str, Color, Color); 11] = [
    ("SCREEN", [0xF0, 0xF1, 0xF8], [0x0F, 0x11, 0x1B]),
    ("NC", [0x4A, 0x4E, 0x63], [0xD2, 0xD6, 0xEB]),
    ("LINE", [0x3D, 0x53, 0xB4], [0xAA, 0xA4, 0xFF]),
    ("DIM", [0x5E, 0x62, 0x77], [0xA8, 0xAD, 0xC4]),
    ("FAINT", [0xAC, 0xB0, 0xC3], [0x56, 0x5A, 0x6B]),
    ("LAMP", [0xAA, 0x6E, 0x89], [0xFF, 0xBE, 0xE1]),
    ("HEART", [0xBB, 0x35, 0x5A], [0xFF, 0x87, 0x99]),
    ("ROSE", [0xFF, 0x56, 0x35], [0xFF, 0x9B, 0x8F]),
    ("LEAF", [0x61, 0x8C, 0x32], [0xAE, 0xCE, 0x34]),
    ("SKY", [0x26, 0x78, 0xAF], [0x78, 0xD5, 0xFC]),
    ("VIOLET", [0x5E, 0x21, 0xB0], [0xBB, 0xB8, 0xFF]),
];
const BACKGROUND: u8 = 0;
const PLAIN: Style = Style {
    ink: 1,
    back: BACKGROUND,
    face: 0,
};
/// The group names in the overview.
const TITLE: Style = Style {
    ink: 2,
    face: 1,
    ..PLAIN
};
/// What `$NAME$` switches to in the samples until the next `$NC$`. The first one is the plain font.
/// Everything after the ligatures is a variant.
const FACES: [&str; 7] = [
    "",
    "BOLD",
    "LIGATURES",
    "CROSSED_SEVEN",
    "SLASHED_ZERO",
    "EMPTY_ZERO",
    "DOUBLE_STORY",
];

/// `groups` is what's in `groups.txt`.
pub fn save(set: &GlyphSet, groups: &str, dir: &Path) -> Result<(), String> {
    let faces = faces(set)?;
    let glyphs = &faces[0].glyphs;

    let groups = group(glyphs, groups)?;
    let mut lines = Vec::new();
    for (title, text) in &groups {
        if !lines.is_empty() {
            lines.push((PLAIN, ""));
        }
        lines.push((TITLE, *title));
        lines.extend(wrap(text, OVERVIEW_COLUMNS).map(|line| (PLAIN, line)));
    }
    let mut picture = Picture::new((OVERVIEW_COLUMNS, lines.len()), MARGIN);
    for (row, (style, line)) in lines.into_iter().enumerate() {
        picture.print(&faces[style.face], (0, row), line, style.ink);
    }
    picture.save(MAP_SCALE, dir, "characters")?;

    let map = charmap(glyphs);
    // The space keeps the first column from being trimmed when the text is pasted somewhere.
    let path = dir.join("charmap.txt");
    fs::write(&path, format!(" {}", map.join("\n ")))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let (labels, rows) = map.split_at(CHARMAP_LABELS);
    let height = rows.len().div_ceil(CHARMAP_TABLES);
    let widest = map.iter().map(|line| columns(line)).max().unwrap_or(0);
    let size = (
        CHARMAP_STEP * (CHARMAP_TABLES - 1) + widest,
        labels.len() + height,
    );
    let mut picture = Picture::new(size, MARGIN);
    for (table, rows) in rows.chunks(height).enumerate() {
        for (row, line) in labels.iter().chain(rows).enumerate() {
            picture.print(&faces[0], (table * CHARMAP_STEP, row), line, PLAIN.ink);
        }
    }
    picture.save(MAP_SCALE, dir, "charmap")?;

    for name in ["sample", "styles"] {
        let path = dir.join(name).with_extension("txt");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (runs, size) = sample(&text);
        let mut picture = Picture::new(size, MARGIN);
        for Run { at, style, text } in runs {
            picture.fill(at, columns(text), style.back);
            picture.print(&faces[style.face], at, text, style.ink);
        }
        picture.save(SAMPLE_SCALE, dir, name)?;
    }
    Ok(())
}

/// The fonts for [`FACES`].
fn faces(set: &GlyphSet) -> Result<Vec<Font>, String> {
    let plain = Recipe::new(Format::Otb);
    let [_, _, _, variants @ ..] = FACES;
    let mut recipes = vec![
        plain.clone(),
        Recipe {
            bold: true,
            ..plain.clone()
        },
        Recipe {
            ligatures: true,
            ..plain.clone()
        },
    ];
    recipes.extend(variants.map(|name| Recipe {
        alternates: vec![name.to_lowercase().replace('_', "-")],
        ..plain.clone()
    }));
    let fonts: Result<Vec<_>, _> = recipes.iter().map(|recipe| recipe.fonts(set)).collect();
    Ok(fonts?.concat())
}

/// Whether there is anything to see. Control characters have pictures in the font, but no program
/// shows them.
fn is_shown(c: char, glyphs: &GlyphMap) -> bool {
    // A soft hyphen only appears where a word breaks.
    let hidden = cells(c.into()).is_none() || c == '\u{AD}';
    !hidden && glyphs.get(&c.into()).is_some_and(|glyph| !glyph.is_blank())
}

/// The characters of each group in one long line, with a little room where they would touch
/// otherwise. Groups without any are left out.
fn group<'a>(glyphs: &GlyphMap, groups: &'a str) -> Result<Vec<(&'a str, String)>, String> {
    let mut titles = Vec::new();
    let mut ranges = Vec::new();
    for (index, line) in groups.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fail = |what: &str| format!("groups.txt line {}: {what}", index + 1);
        let (title, list) = (line.split_once(':')).ok_or_else(|| fail("expected a colon"))?;
        for range in list.split_whitespace() {
            ranges.push((source::codepoints(range).map_err(fail)?, titles.len()));
        }
        titles.push((title, String::new()));
    }
    let other = titles.len();
    titles.push(("other", String::new()));

    for (&codepoint, glyph) in glyphs {
        let Some(c) = char::from_u32(codepoint).filter(|&c| is_shown(c, glyphs)) else {
            continue;
        };
        let found = ranges.iter().find(|(range, _)| range.contains(&codepoint));
        let text = &mut titles[found.map_or(other, |&(_, group)| group)].1;
        let cells = cells(codepoint).unwrap_or(0);
        if cells == 0 {
            // Something for the mark to sit on.
            text.push(' ');
        }
        text.push(c);
        // Symbols can reach into a space. Shapes made to be put next to each other, like braille
        // and blocks, stay together.
        let takes_a_space = drawn_cells(codepoint) == [1, 2];
        let sticks_out =
            i32::from(glyph.left()) + i32::from(glyph.width()) > i32::from(CELL_WIDTH) + 1;
        if cells == 0 || cells == 1 && (c.is_ascii() || takes_a_space || sticks_out) {
            text.push(' ');
        }
    }
    titles.retain(|(_, text)| !text.is_empty());
    Ok(titles)
}

/// How many lines at the top of the character map label its columns.
const CHARMAP_LABELS: usize = 2;

/// A table with 16 characters in each row, labelled with their codepoints. Empty rows are left out.
fn charmap(glyphs: &GlyphMap) -> Vec<String> {
    let mut lines = vec![
        "        0 1 2 3 4 5 6 7 8 9 A B C D E F".to_owned(),
        "       ┌───────────────────────────────".to_owned(),
    ];
    let last = glyphs.keys().next_back().map_or(0, |last| last >> 4);
    for row in 0..=last {
        let mut line = String::new();
        for codepoint in row << 4..(row + 1) << 4 {
            let shown = char::from_u32(codepoint).filter(|&c| is_shown(c, glyphs));
            match shown.map(|c| (c, cells(codepoint))) {
                Some((c, Some(2))) => line.push(c),
                Some((c, Some(0))) => line.extend([' ', c, ' ']),
                Some((c, _)) => line.extend([c, ' ']),
                None => line.push_str("  "),
            }
        }
        let line = line.trim_end();
        if !line.is_empty() {
            lines.push(format!("U+{row:04X}_│{line}"));
        }
    }
    lines
}

fn columns(text: &str) -> usize {
    text.chars()
        .map(|c| usize::from(cells(c.into()).unwrap_or(0)))
        .sum()
}

/// Breaks a line wherever the next character doesn't fit anymore, like terminals do.
fn wrap(text: &str, columns: usize) -> impl Iterator<Item = &str> {
    let mut lines = Vec::new();
    let (mut start, mut column) = (0, 0);
    for (at, c) in text.char_indices() {
        let cells = usize::from(cells(c.into()).unwrap_or(0));
        if column + cells > columns {
            lines.push(&text[start..at]);
            (start, column) = (at, 0);
        }
        column += cells;
    }
    lines.push(&text[start..]);
    lines.into_iter()
}

/// `ink` and `back` are places in [`INKS`], and `face` is one in [`FACES`].
#[derive(Clone, Copy, Debug, PartialEq)]
struct Style {
    ink: u8,
    back: u8,
    face: usize,
}

impl Style {
    /// The style after a marker, or `None` if there is no marker with this name.
    fn then(self, name: &str) -> Option<Self> {
        let ink = |name| (0..).zip(INKS).find(|(_, ink)| ink.0 == name);
        if name == "NC" {
            Some(PLAIN)
        } else if let Some(name) = name.strip_prefix("ON_") {
            ink(name).map(|(back, _)| Self { back, ..self })
        } else if let Some((ink, _)) = ink(name) {
            Some(Self { ink, ..self })
        } else {
            let face = FACES[1..].iter().position(|&face| face == name)? + 1;
            Some(Self { face, ..self })
        }
    }
}

/// A piece of text in one style, and the column and row it starts at.
#[derive(Debug, PartialEq)]
struct Run<'a> {
    at: (usize, usize),
    style: Style,
    text: &'a str,
}

/// Splits a sample at its markers. Also returns how many columns and rows it takes.
fn sample<'a>(text: &'a str) -> (Vec<Run<'a>>, (usize, usize)) {
    let mut runs = Vec::new();
    let (mut width, mut height) = (0, 0);
    let mut style = PLAIN;
    for (row, line) in text.lines().enumerate() {
        let mut column = 0;
        let mut push = |text: &'a str, style| {
            if !text.is_empty() {
                let at = (column, row);
                runs.push(Run { at, style, text });
                column += columns(text);
            }
        };
        let (mut start, mut at) = (0, 0);
        while let Some(found) = line[at..].find('$') {
            at += found;
            let marker = (line[at + 1..].split_once('$'))
                .and_then(|(name, _)| Some((style.then(name)?, at + name.len() + 2)));
            let Some((next, end)) = marker else {
                at += 1;
                continue;
            };
            push(&line[start..at], style);
            style = next;
            (start, at) = (end, end);
        }
        push(&line[start..], style);
        width = width.max(column);
        height = row + 1;
    }
    (runs, (width, height))
}

/// An image with one palette index per font pixel, addressed in terminal cells.
struct Picture {
    width: usize,
    margin: usize,
    pixels: Vec<u8>,
}

impl Picture {
    fn new((columns, rows): (usize, usize), margin: usize) -> Self {
        let width = columns * CELL + 2 * margin;
        let height = rows * LINE + 2 * margin;
        Self {
            width,
            margin,
            pixels: vec![BACKGROUND; width * height],
        }
    }

    fn fill(&mut self, (column, row): (usize, usize), columns: usize, color: u8) {
        let left = self.margin + column * CELL;
        let top = self.margin + row * LINE;
        for y in top..top + LINE {
            self.pixels[y * self.width + left..][..columns * CELL].fill(color);
        }
    }

    /// Characters the font doesn't have leave a gap.
    fn print(&mut self, font: &Font, (column, row): (usize, usize), text: &str, color: u8) {
        let mut pen = (self.margin + column * CELL) as i32;
        let baseline = (self.margin + row * LINE + usize::from(ASCENT) - 1) as i32;
        let text: Vec<u32> = text.chars().map(u32::from).collect();
        // What's left of a ligature that has begun.
        let mut joined = [].iter();
        for (at, codepoint) in text.iter().enumerate() {
            if joined.len() == 0
                && let Some((_, parts)) =
                    (font.ligatures.iter()).find(|(ligature, _)| text[at..].starts_with(ligature))
            {
                joined = parts.iter();
            }
            let width = i32::from(cells(*codepoint).unwrap_or(0)) * CELL as i32;
            if let Some(glyph) = joined.next().or_else(|| font.glyphs.get(codepoint)) {
                for (x, y) in glyph.pixels() {
                    // Nothing overhangs further than the margins, but a sample could.
                    let (x, y) = ((pen + x) as usize, (baseline - y) as usize);
                    if x < self.width
                        && let Some(pixel) = self.pixels.get_mut(y * self.width + x)
                    {
                        *pixel = color;
                    }
                }
            }
            pen += width;
        }
    }

    /// Saves one picture for each of GitHub's themes.
    fn save(&self, scale: usize, dir: &Path, name: &str) -> Result<(), String> {
        let pixels: Vec<u8> = (self.pixels.chunks(self.width))
            .flat_map(|row| {
                let row: Vec<u8> = row.iter().flat_map(|&p| repeat_n(p, scale)).collect();
                repeat_n(row, scale).flatten()
            })
            .collect();
        let width = self.width * scale;
        // The maps only use the first few colors, which makes them a lot smaller.
        let colors = self.pixels.iter().max().map_or(1, |&last| last + 1).into();
        let day = INKS.map(|(_, day, _)| day);
        let night = INKS.map(|(_, _, night)| night);
        for (file, palette) in [
            (format!("{name}-light.png"), day),
            (format!("{name}.png"), night),
        ] {
            let path = dir.join(file);
            write_png(&path, width, &pixels, &palette[..colors])?;
            println!("{} ({width} x {})", path.display(), pixels.len() / width);
        }
        Ok(())
    }
}

/// Saves one palette index per pixel, in as few bits as the palette needs.
pub fn write_png(
    path: &Path,
    width: usize,
    pixels: &[u8],
    palette: &[Color],
) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::create(path).map_err(|e| fail(&e))?;
    let height = pixels.len() / width;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_palette(palette.concat());
    encoder.set_compression(png::Compression::High);
    // Two colors fit in one bit per pixel, which makes the character maps a lot smaller.
    let (bits, depth) = match palette.len() {
        ..=2 => (1, png::BitDepth::One),
        3..=4 => (2, png::BitDepth::Two),
        _ => (4, png::BitDepth::Four),
    };
    encoder.set_depth(depth);
    let packed: Vec<u8> = pixels
        .chunks(width)
        .flat_map(|row| row.chunks(8 / bits))
        .map(|chunk| {
            (chunk.iter().enumerate()).fold(0, |byte, (index, pixel)| {
                byte | pixel << (8 - bits * (index + 1))
            })
        })
        .collect();
    let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
    writer.write_image_data(&packed).map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))
}

#[cfg(test)]
mod tests {
    use cozette_core::Glyph;

    use super::*;

    #[test]
    fn markers_split_the_sample_and_lone_dollars_stay() {
        let (runs, size) = sample("$HEART$# $ %$NC$ a\n$ON_LEAF$い$BOLD$b");
        let run = |at, ink, back, face, text| Run {
            at,
            style: Style { ink, back, face },
            text,
        };
        assert_eq!(
            runs,
            [
                run((0, 0), 6, 0, 0, "# $ %"),
                run((5, 0), 1, 0, 0, " a"),
                run((0, 1), 1, 8, 0, "い"),
                run((2, 1), 1, 8, 1, "b"),
            ]
        );
        assert_eq!(size, (7, 2));
    }

    #[test]
    fn every_character_is_in_one_group() {
        let ink = || Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let glyphs = [0x41, 0x416, 0x16A0].map(|codepoint| (codepoint, ink()));
        let groups = "# comment\n\nletters: 0041-005A\nempty: 2500\nmore: 0000-04FF\n";
        assert_eq!(
            group(&glyphs.into(), groups).unwrap(),
            [
                ("letters", "A ".into()),
                ("more", "Ж".into()),
                ("other", "ᚠ".into()),
            ]
        );
    }

    #[test]
    fn charmap_columns_line_up_whatever_the_width() {
        let ink = |advance| Glyph::from_pixels(advance, &[(0, 0)]).unwrap();
        for before in [0x1F600, 0x3099, 0x41] {
            let row = before & !0xF;
            let map = charmap(&[(before, ink(6)), (row + 0xF, ink(6))].into());
            let line = map.last().unwrap();
            let last = char::from_u32(row + 0xF).unwrap();
            let start = line.find(last).unwrap();
            assert_eq!(columns(&line[..start]), 8 + 15 * 2, "{line}");
        }
    }
}
