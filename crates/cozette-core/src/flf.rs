//! FIGlet fonts, which print text as big letters made of smaller characters.
//!
//! The format is the FIGfont Version 2 standard, `figfont.txt` in figlet's source. Every letter is
//! [`ROWS`] pixels per line and [`COLUMNS`] per character, as block elements and the octants of
//! Unicode 16. At even scales pixels are big enough to only need `▀`, `▄` and `█`, which nearly
//! every terminal font has.

use std::{array, fmt::Write as _};

use crate::{
    Font, Glyph,
    font::{COPYRIGHT, LICENSE, URL, VERSION},
    glyph::LEFTMOST,
};

/// Pixels in one character of the output.
const COLUMNS: i32 = 2;
const ROWS: i32 = 4;

/// Shown as a space, but never squeezed out by figlet's `-k`.
const HARDBLANK: char = '$';
const ENDMARK: char = '@';

/// Characters every FIGlet font has to start with, in this order.
const UMLAUTS: [u32; 7] = [0xC4, 0xD6, 0xDC, 0xE4, 0xF6, 0xFC, 0xDF];

/// Every letter gets its full width. No pixels can be shared, so there's nothing to overlap.
const FULL_WIDTH: i32 = -1;
/// When someone asks for smushing anyway, without any rules figlet would let letters cover each
/// other's pixels. The only rule here is for underscores, which these letters aren't made of.
const SMUSH_UNDERSCORES: u32 = 2;

/// The block characters that aren't in the run of octants at U+1CD00, by their pixels: the lowest
/// bit is the top left one, the next one is to its right, and so on down.
const NOT_OCTANTS: [(usize, char); 26] = [
    (0b00_00_00_00, ' '),
    (0b00_00_00_01, '\u{1CEA8}'),
    (0b00_00_00_10, '\u{1CEAB}'),
    (0b00_00_00_11, '\u{1FB82}'),
    (0b00_00_01_01, '▘'),
    (0b00_00_10_10, '▝'),
    (0b00_00_11_11, '▀'),
    (0b00_01_01_00, '\u{1FBE6}'),
    (0b00_10_10_00, '\u{1FBE7}'),
    (0b00_11_11_11, '\u{1FB85}'),
    (0b01_00_00_00, '\u{1CEA3}'),
    (0b01_01_00_00, '▖'),
    (0b01_01_01_01, '▌'),
    (0b01_01_10_10, '▞'),
    (0b01_01_11_11, '▛'),
    (0b10_00_00_00, '\u{1CEA0}'),
    (0b10_10_00_00, '▗'),
    (0b10_10_01_01, '▚'),
    (0b10_10_10_10, '▐'),
    (0b10_10_11_11, '▜'),
    (0b11_00_00_00, '▂'),
    (0b11_11_00_00, '▄'),
    (0b11_11_01_01, '▙'),
    (0b11_11_10_10, '▟'),
    (0b11_11_11_00, '▆'),
    (0b11_11_11_11, '█'),
];

pub fn write(font: &Font) -> String {
    let required = || (0x20..=0x7E).chain(UMLAUTS);
    let tagged: Vec<_> = (font.glyphs.iter())
        .filter(|&(&codepoint, _)| !is_control(codepoint) && !required().any(|c| c == codepoint))
        .collect();
    let page = Page::new(font);
    let widest = (font.glyphs.iter())
        .filter(|&(&codepoint, _)| !is_control(codepoint))
        .map(|(&codepoint, glyph)| span(glyph, join(codepoint)).1)
        .max()
        .unwrap_or_default();

    let comment = format!(
        "{} {VERSION}\n{COPYRIGHT}\n{URL}\n\n\
         figlet needs -C utf8 for anything that isn't plain ASCII.\n\n{LICENSE}",
        font.full_name()
    );
    let mut out = String::new();
    writeln!(
        out,
        "flf2a{HARDBLANK} {} {} {} {FULL_WIDTH} {} 0 {SMUSH_UNDERSCORES} {}",
        page.above + page.below,
        page.above,
        // The widest line, with its two endmarks.
        widest + 2,
        comment.lines().count(),
        tagged.len(),
    )
    .unwrap();
    for line in comment.lines() {
        out.push_str(line);
        out.push('\n');
    }

    let blocks = blocks();
    for codepoint in required() {
        // The standard wants characters that a font doesn't have to be there, without any width.
        page.draw(codepoint, font.glyphs.get(&codepoint), &blocks, &mut out);
    }
    for (&codepoint, glyph) in tagged {
        // figlet takes decimal and octal too, but toilet can't read octal.
        writeln!(out, "0x{codepoint:04X}").unwrap();
        page.draw(codepoint, Some(glyph), &blocks, &mut out);
    }
    out
}

/// The standard advises against these, and figlet never prints them. U+0000 is different: figlet
/// shows it for characters a font doesn't have, which is also what Cozette draws it for.
fn is_control(codepoint: u32) -> bool {
    matches!(codepoint, 0x01..=0x1F | 0x7F..=0x9F)
}

/// Whether a character has to touch the ones around it. Lines are a few pixels higher than
/// Cozette's cell, so these need something to fill the space with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Join {
    No,
    /// Repeats the outermost row.
    Solid,
    /// Repeats the pattern.
    Shade,
}

fn join(codepoint: u32) -> Join {
    match codepoint {
        0x2591..=0x2593 | 0x1FB8C..=0x1FB94 => Join::Shade,
        0x2500..=0x259F | 0x1FB00..=0x1FB8B | 0x1CD00..=0x1CDE5 | 0x1CEA0..=0x1CEAF => Join::Solid,
        _ => Join::No,
    }
}

/// The first column of a letter and how many characters wide it is.
///
/// Letters can't overlap, so the ones with ink outside their cell get wider. An odd pixel goes to
/// the left, which leaves as much space after every letter as the font does. Characters that join
/// up keep to their cell, where the next one continues.
fn span(glyph: &Glyph, join: Join) -> (i32, i32) {
    let (mut left, mut right) = (0, i32::from(glyph.advance()));
    if join == Join::No && !glyph.is_blank() {
        left = left.min(glyph.left().into());
        right = right.max(i32::from(glyph.left()) + i32::from(glyph.width()));
    }
    left -= (right - left) % COLUMNS;
    (left, (right - left) / COLUMNS)
}

/// The size of a line of text.
struct Page {
    /// Lines of output above and below the baseline, so that it's always between two of them.
    above: i32,
    below: i32,
    ascent: i32,
    descent: i32,
    /// How many rows shades repeat after.
    pattern: i32,
}

impl Page {
    /// Makes room for all ink. Cozette's own glyphs fit without any extra lines.
    fn new(font: &Font) -> Self {
        let (ascent, descent) = (i32::from(font.ascent()), i32::from(font.descent()));
        let (mut highest, mut lowest) = (ascent, descent);
        let drawn = font.glyphs.iter().filter(|(c, _)| !is_control(**c));
        for glyph in drawn.map(|(_, glyph)| glyph).filter(|g| !g.is_blank()) {
            let top = i32::from(glyph.top()) + 1;
            highest = highest.max(top);
            lowest = lowest.max(glyph.height() as i32 - top);
        }
        let lines = |pixels: i32| (pixels + ROWS - 1) / ROWS;
        Self {
            above: lines(highest),
            below: lines(lowest),
            ascent,
            descent,
            pattern: 4 * i32::from(font.scale),
        }
    }

    /// The row of a glyph to show at `y`.
    fn source(&self, y: i32, join: Join) -> i32 {
        let (bottom, top) = (-self.descent, self.ascent - 1);
        let repeat = |first: i32| first + (y - first).rem_euclid(self.pattern);
        match join {
            Join::Solid => y.clamp(bottom, top),
            Join::Shade if y > top => repeat(top + 1 - self.pattern),
            Join::Shade if y < bottom => repeat(bottom),
            _ => y,
        }
    }

    fn draw(&self, codepoint: u32, glyph: Option<&Glyph>, blocks: &[char; 256], out: &mut String) {
        let join = join(codepoint);
        let (left, width) = glyph.map_or((0, 0), |glyph| span(glyph, join));
        let mut line = vec![0u8; width as usize];
        for index in 0..self.above + self.below {
            line.fill(0);
            for row in 0..ROWS {
                let y = (self.above - index) * ROWS - 1 - row;
                for x in glyph.into_iter().flat_map(|g| ink(g, self.source(y, join))) {
                    let x = x - left;
                    // Only characters that join up have ink outside.
                    if (0..width * COLUMNS).contains(&x) {
                        line[(x / COLUMNS) as usize] |= 1 << (row * COLUMNS + x % COLUMNS);
                    }
                }
            }
            if glyph.is_some_and(Glyph::is_blank) {
                out.extend(line.iter().map(|_| HARDBLANK));
            } else {
                out.extend(line.iter().map(|&pixels| blocks[usize::from(pixels)]));
            }
            out.push(ENDMARK);
            if index + 1 == self.above + self.below {
                out.push(ENDMARK);
            }
            out.push('\n');
        }
    }
}

/// The columns with ink in one row.
fn ink(glyph: &Glyph, y: i32) -> impl Iterator<Item = i32> {
    let bits = usize::try_from(i32::from(glyph.top()) - y)
        .ok()
        .and_then(|row| glyph.rows().get(row))
        .copied()
        .unwrap_or_default();
    (0..i32::from(glyph.width()))
        .filter(move |x| bits & (LEFTMOST >> x) != 0)
        .map(move |x| i32::from(glyph.left()) + x)
}

/// The character for each combination of pixels. Unicode orders octants by the same number, but
/// skips shapes it already had.
fn blocks() -> [char; 256] {
    let mut octants = '\u{1CD00}'..='\u{1CDE5}';
    array::from_fn(
        |pixels| match NOT_OCTANTS.iter().find(|(other, _)| *other == pixels) {
            Some(&(_, block)) => block,
            None => octants.next().expect("there are 230 octants"),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings;

    /// A font with just an é.
    fn font(ink: &[(i32, i32)]) -> Font {
        let glyph = Glyph::from_pixels(6, ink).unwrap();
        Font::new("Test", [(u32::from('é'), glyph)].into())
    }

    /// The lines of one character after the 102 required ones, without endmarks.
    fn lines(font: &Font, c: char) -> Vec<String> {
        let text = write(font);
        let tag = format!("\n0x{:04X}\n", u32::from(c));
        let at = text.find(&tag).unwrap() + tag.len();
        let height = text.split(' ').nth(1).unwrap().parse().unwrap();
        let lines = text[at..].lines().take(height);
        lines
            .map(|line| line.trim_end_matches('@').into())
            .collect()
    }

    /// The same shapes in Cozette's own drawings. Its 13 rows don't divide by 4, so the second row
    /// of an octant is the one with 4 pixels.
    #[test]
    fn blocks_look_like_cozettes_own_glyphs_for_them() {
        const HEIGHTS: [i32; 4] = [3, 4, 3, 3];
        let glyphs = drawings::all().base;
        for (pixels, block) in blocks().into_iter().enumerate() {
            let mut ink = Vec::new();
            let mut top = 9;
            for (row, height) in HEIGHTS.into_iter().enumerate() {
                for x in (0..6).filter(|x| pixels >> (2 * row + x / 3) & 1 != 0) {
                    ink.extend((0..height).map(|y| (x as i32, top - y)));
                }
                top -= height;
            }
            let wanted = Glyph::from_pixels(6, &ink).unwrap();
            assert_eq!(glyphs[&block.into()], wanted, "{block} for {pixels:08b}");
        }
    }

    #[test]
    fn the_baseline_is_between_two_lines() {
        let font = font(&[(0, 0), (1, 0), (2, -1)]);
        assert!(write(&font).starts_with("flf2a$ 4 3 5 -1 "));
        assert_eq!(lines(&font, 'é'), ["   ", "   ", "▂  ", " \u{1CEA8} "]);
    }

    #[test]
    fn ink_outside_the_cell_makes_letters_wider() {
        let wide = |ink| lines(&font(ink), 'é')[2].clone();
        let (left, right) = ("\u{1CEA3}", "\u{1CEA0}");
        assert_eq!(wide(&[(0, 0), (5, 0)]), format!("{left} {right}"));
        assert_eq!(wide(&[(0, 0), (6, 0)]), format!("{right}  {right}"));
        assert_eq!(wide(&[(0, 0), (7, 0)]), format!("{left}  {right}"));
        assert_eq!(wide(&[(-1, 0), (5, 0)]), format!("{right}  {right}"));
        assert_eq!(wide(&[(-1, 0), (6, 0)]), format!("{left}  {right}"));
    }

    #[test]
    fn lines_and_shades_reach_the_next_letter() {
        let set = drawings::all();
        let font = Font::new("Cozette", set.base);
        assert_eq!(
            lines(&font, '─'),
            ["   ", "   ", "\u{1FB82}".repeat(3).as_str(), "   "]
        );
        assert_eq!(lines(&font, '│'), [" ▐ "; 4]);
        assert_eq!(lines(&font, '█'), ["███"; 4]);
        let shade = lines(&font, '▒');
        assert!(shade.iter().all(|line| *line == shade[0]), "{shade:?}");
    }

    #[test]
    fn even_scales_only_need_half_blocks() {
        let font = Font::new("Cozette", drawings::all().base);
        for scale in [2, 4, 6, 8] {
            let text = write(&font.scaled(scale));
            let odd = text.chars().find(|c| !c.is_ascii() && !"▀▄█".contains(*c));
            assert_eq!(odd, None, "at {scale}");
        }
    }
}
