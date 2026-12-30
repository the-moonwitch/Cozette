//! The pictures in the README, drawn straight from the glyphs the way a terminal would show them.

use std::{
    fs::{self, File},
    io::BufWriter,
    path::Path,
};

use cozette_core::{
    GlyphMap,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    width::{cells, drawn_cells},
};

pub type Color = [u8; 3];

const CELL: usize = CELL_WIDTH as usize;
const LINE: usize = (ASCENT + DESCENT) as usize;

/// Colors for the character maps: background, then ink.
const PAPER: [Color; 2] = [[0xFF, 0xFF, 0xFF], [0x24, 0x29, 0x2E]];
const PAPER_MARGIN: usize = 42;
/// How many cells the overview is wide.
const OVERVIEW_COLUMNS: usize = 80;

/// What `$NAME$` stands for in `sample.txt`. The first one is the background.
const SAMPLE_COLORS: [(&str, Color); 11] = [
    ("", [0x28, 0x2C, 0x34]),
    ("NC", [0xAB, 0xB2, 0xBF]),
    ("FG", [0xFE, 0xFF, 0xFF]),
    ("BLACK", [0x38, 0x36, 0x40]),
    ("RED", [0xA0, 0x9E, 0xBB]),
    ("GREEN", [0x92, 0xB6, 0xB1]),
    ("YELLOW", [0xED, 0xAF, 0x97]),
    ("BLUE", [0x87, 0x89, 0xC0]),
    ("MAGENTA", [0xE4, 0x7B, 0x66]),
    ("CYAN", [0x6B, 0x90, 0x80]),
    ("WHITE", [0x96, 0x9A, 0x97]),
];
const PLAIN: u8 = 1;
const SAMPLE_MARGIN: usize = 2;

pub fn save(glyphs: &GlyphMap, dir: &Path) -> Result<(), String> {
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    };

    let overview = overview(glyphs);
    write("characters.txt", &overview)?;
    let lines = wrap(&overview, OVERVIEW_COLUMNS);
    let size = (OVERVIEW_COLUMNS, lines.len());
    let mut picture = Picture::new(size, (PAPER_MARGIN, PAPER_MARGIN));
    for (row, line) in lines.iter().enumerate() {
        picture.print(glyphs, (0, row), line, PLAIN);
    }
    picture.save(&PAPER, &dir.join("characters.png"))?;

    let map = charmap(glyphs);
    // The space keeps the first column from being trimmed when the text is pasted somewhere.
    write("charmap.txt", &format!(" {}", map.join("\n ")))?;
    let columns = map.iter().map(|line| columns(line)).max().unwrap_or(0);
    let mut picture = Picture::new((columns, map.len()), (PAPER_MARGIN, PAPER_MARGIN));
    for (row, line) in map.iter().enumerate() {
        picture.print(glyphs, (0, row), line, PLAIN);
    }
    picture.save(&PAPER, &dir.join("charmap.png"))?;

    let path = dir.join("sample.txt");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (runs, size) = sample(&text);
    // Half a sample's width on both sides, so it doesn't fill the whole README.
    let side = (size.0 * CELL + 2 * SAMPLE_MARGIN) / 2 + SAMPLE_MARGIN;
    let mut picture = Picture::new(size, (side, SAMPLE_MARGIN));
    for (at, color, run) in runs {
        picture.print(glyphs, at, run, color);
    }
    let palette = SAMPLE_COLORS.map(|(_, color)| color);
    picture.save(&palette, &dir.join("sample.png"))
}

/// Whether there is anything to see. Control characters have pictures in the font, but no program
/// shows them.
fn is_shown(c: char, glyphs: &GlyphMap) -> bool {
    // A soft hyphen only appears where a word breaks.
    let hidden = cells(c.into()).is_none() || c == '\u{AD}';
    !hidden && glyphs.get(&c.into()).is_some_and(|glyph| !glyph.is_blank())
}

/// Every character in one long line, with a little room where they would touch otherwise.
fn overview(glyphs: &GlyphMap) -> String {
    let mut text = String::new();
    for (&codepoint, glyph) in glyphs {
        let Some(c) = char::from_u32(codepoint).filter(|&c| is_shown(c, glyphs)) else {
            continue;
        };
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
    text
}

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
fn wrap(text: &str, columns: usize) -> Vec<&str> {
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
    lines
}

/// A piece of text in one color: where it starts (column and row), the color, and the text.
type Run<'a> = ((usize, usize), u8, &'a str);

/// Splits the sample at its color markers. Also returns how many columns and rows it takes.
fn sample(text: &str) -> (Vec<Run<'_>>, (usize, usize)) {
    let mut runs = Vec::new();
    let (mut width, mut height) = (0, 0);
    let mut color = PLAIN;
    for (row, line) in text.lines().enumerate() {
        let mut column = 0;
        let mut push = |run, color| {
            runs.push(((column, row), color, run));
            column += columns(run);
        };
        let (mut start, mut at) = (0, 0);
        while let Some(found) = line[at..].find('$') {
            at += found;
            let marker = (1u8..)
                .zip(&SAMPLE_COLORS[1..])
                .find_map(|(index, (name, _))| {
                    let rest = line[at + 1..].strip_prefix(name)?.strip_prefix('$')?;
                    Some((index, line.len() - rest.len()))
                });
            let Some((next, end)) = marker else {
                at += 1;
                continue;
            };
            push(&line[start..at], color);
            color = next;
            (start, at) = (end, end);
        }
        push(&line[start..], color);
        width = width.max(column);
        height = row + 1;
    }
    (runs, (width, height))
}

/// An image with one palette index per pixel, addressed in terminal cells.
struct Picture {
    width: usize,
    margin: (usize, usize),
    pixels: Vec<u8>,
}

impl Picture {
    /// `margin` is in pixels: left and right, then top and bottom.
    fn new((columns, rows): (usize, usize), margin: (usize, usize)) -> Self {
        let width = columns * CELL + 2 * margin.0;
        let height = rows * LINE + 2 * margin.1;
        Self {
            width,
            margin,
            pixels: vec![0; width * height],
        }
    }

    /// Characters the font doesn't have leave a gap.
    fn print(&mut self, glyphs: &GlyphMap, (column, row): (usize, usize), text: &str, color: u8) {
        let mut pen = (self.margin.0 + column * CELL) as i32;
        let baseline = (self.margin.1 + row * LINE + usize::from(ASCENT) - 1) as i32;
        for c in text.chars() {
            let width = i32::from(cells(c.into()).unwrap_or(0)) * CELL as i32;
            let glyph = glyphs.get(&c.into());
            if let Some(glyph) = glyph {
                // Marks go on top of the character before them. Some of them take up a cell of
                // their own in the font, and the others reach back.
                let origin = match width {
                    0 => pen - i32::from(glyph.advance()),
                    _ => pen,
                };
                for (x, y) in glyph.pixels() {
                    // Nothing overhangs further than the margins, but a sample could.
                    let (x, y) = ((origin + x) as usize, (baseline - y) as usize);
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

    fn save(&self, palette: &[Color], path: &Path) -> Result<(), String> {
        write_png(path, self.width, &self.pixels, palette)?;
        let (width, height) = (self.width, self.pixels.len() / self.width);
        println!("{} ({width} x {height})", path.display());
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
    fn color_markers_split_the_sample_and_lone_dollars_stay() {
        let (runs, size) = sample("$RED$# $ %$NC$ a\nい");
        assert_eq!(
            runs,
            [
                ((0, 0), 1, ""),
                ((0, 0), 4, "# $ %"),
                ((5, 0), 1, " a"),
                ((0, 1), 1, "い"),
            ]
        );
        assert_eq!(size, (7, 2));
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

    #[test]
    fn marks_land_on_the_character_before_them_however_they_are_stored() {
        let base = Glyph::from_pixels(6, &[(1, 0)]).unwrap();
        let spacing = Glyph::from_pixels(6, &[(2, 7)]).unwrap();
        let zero = Glyph::from_pixels(0, &[(-4, 7)]).unwrap();
        let [a, b] = [spacing, zero].map(|mark| {
            let mut picture = Picture::new((1, 1), (0, 0));
            let glyphs = [(0x61, base.clone()), (0x301, mark)].into();
            picture.print(&glyphs, (0, 0), "a\u{301}", 1);
            picture.pixels
        });
        assert_eq!(a, b);
        assert_eq!(a.iter().filter(|&&pixel| pixel == 1).count(), 2);
    }
}
