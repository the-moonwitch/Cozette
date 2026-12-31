//! Shows what glyphs looked like in an older commit and what they look like now, for people
//! looking at a pull request.
//!
//! GitHub's job summaries can't show pictures, so the markdown draws glyphs with block characters.
//! The picture is for when there are too many of them for that.

use std::path::Path;

use cozette_core::{
    Glyph, GlyphMap,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    source,
};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

use crate::{
    changelog::{self, Change},
    images::{self, Color},
    sources::Sources,
};

/// GitHub throws away summaries over 1 MiB, and long before that browsers get slow. This is still
/// more than a thousand glyphs.
const LONGEST: usize = 500_000;

pub fn print(new: &Sources, since: &str, png: Option<&Path>) -> Result<(), String> {
    let glyphs = new.glyphs()?;
    let (old, old_glyphs) = changelog::sources_at(since)?;
    let sections = changelog::changes(&old_glyphs, &glyphs).map(|(title, changes)| {
        let entries = (changes.into_iter())
            .map(|change| {
                let sources = if change.after.is_some() { new } else { &old };
                let name = match change.text {
                    &[codepoint] => name(codepoint, sources.path(change.variant, codepoint)),
                    _ => "ligature".into(),
                };
                Entry { change, name }
            })
            .collect();
        (title, entries)
    });
    print!("{}", markdown(&sections, png.is_some(), LONGEST));
    if let Some(path) = png
        && let Some(sheet) = Sheet::new(&glyphs.base, &sections)
    {
        sheet.save(path)?;
    }
    Ok(())
}

struct Entry<'a> {
    change: Change<'a>,
    /// Empty if nobody named it.
    name: String,
}

type Section<'a> = (&'static str, Vec<Entry<'a>>);

impl Entry<'_> {
    fn width(&self) -> String {
        let [before, after] =
            [self.change.before, self.change.after].map(|g| g.map(Glyph::advance));
        match (before, after) {
            (Some(before), Some(after)) if before != after => {
                format!("{before} → {after} pixels wide")
            }
            (before, after) => format!("{} pixels wide", after.or(before).unwrap_or(0)),
        }
    }

    fn markdown(&self) -> String {
        let Change {
            variant,
            text,
            before,
            after,
        } = self.change;
        let mut title = format!("**{}**", changelog::codepoints(text));
        let sample: Option<String> = text.iter().copied().map(sample).collect();
        if let Some(sample) = sample {
            // A code span keeps `*`, `<` and the like from meaning something.
            let ticks = if sample.contains('`') {
                ("`` ", " ``")
            } else {
                ("`", "`")
            };
            title += &format!(" {}{sample}{}", ticks.0, ticks.1);
        }
        if !self.name.is_empty() {
            title += &format!(" {}", self.name);
        }
        title += &format!(", {}", self.width());
        if let Some(variant) = variant {
            title += &format!(", in {}", plain(variant));
        }
        let drawing = match (before, after) {
            (Some(before), Some(after)) => side_by_side(before, after),
            (before, after) => (before.or(after))
                .map_or(String::new(), |glyph| Sketch::new(glyph).lines.join("\n")),
        };
        format!("{title}\n\n```\n{drawing}\n```\n\n")
    }
}

/// What to call a character. Private use ones don't have a Unicode name, but their files do.
fn name(codepoint: u32, path: Option<&str>) -> String {
    if let Some(name) = fontoxide_unicodedata::name(codepoint) {
        return name.into_owned();
    }
    let file = path.and_then(|path| path.rsplit('/').next()).unwrap_or("");
    let stem = file.strip_suffix(".txt").unwrap_or(file);
    stem.split_once('-')
        .map_or(String::new(), |(_, name)| plain(name))
}

/// File and folder names come from whoever opened the pull request. This leaves nothing in them
/// that markdown would do something with.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ' '))
        .collect()
}

/// A character the way it can be put into a sentence. `None` if there's nothing to see, or if it
/// would look different for everyone, like private use characters.
fn sample(codepoint: u32) -> Option<String> {
    use GeneralCategory as Category;
    let c = char::from_u32(codepoint)?;
    match c.general_category() {
        Category::Control
        | Category::Format
        | Category::Surrogate
        | Category::PrivateUse
        | Category::Unassigned
        | Category::LineSeparator
        | Category::ParagraphSeparator
        | Category::SpaceSeparator => None,
        // Something to sit on, or they'd end up on whatever comes before them.
        Category::NonspacingMark | Category::SpacingMark | Category::EnclosingMark => {
            Some(format!("◌{c}"))
        }
        _ => Some(c.into()),
    }
}

/// Stops once the text would be longer than `longest`, and says how much is missing.
fn markdown(sections: &[Section], has_picture: bool, longest: usize) -> String {
    let total: usize = sections.iter().map(|(_, entries)| entries.len()).sum();
    if total == 0 {
        return "No glyphs changed.\n".into();
    }
    let counts: Vec<String> = (sections.iter())
        .filter(|(_, entries)| !entries.is_empty())
        .map(|(title, entries)| format!("{} {}", entries.len(), title.to_lowercase()))
        .collect();
    let mut out = format!("## Glyphs\n\n{}\n\n", counts.join(", "));
    let mut shown = 0;
    'all: for (title, entries) in sections {
        for (index, entry) in entries.iter().enumerate() {
            let mut text = entry.markdown();
            if index == 0 {
                text = format!("### {title}\n\n{text}");
            }
            if out.len() + text.len() > longest {
                break 'all;
            }
            out += &text;
            shown += 1;
        }
    }
    if shown < total {
        let hint = if has_picture {
            "The picture has all of them."
        } else {
            "Add `--png preview.png` to get a picture of all of them."
        };
        out += &format!("**{} more didn't fit here.** {hint}\n", total - shown);
    }
    out
}

/// A glyph in block characters, with bars at the sides of its cell like in the source files.
struct Sketch {
    lines: Vec<String>,
    /// How many of the lines are above the baseline.
    above: usize,
}

impl Sketch {
    /// Characters are about twice as tall as they are wide, so each line has two rows of pixels.
    fn new(glyph: &Glyph) -> Self {
        let drawing = source::draw(glyph);
        let rows: Vec<&[u8]> = drawing.lines().map(str::as_bytes).collect();
        let is_baseline = |row: &&[u8]| row.contains(&b'+');
        let baseline = rows.iter().position(is_baseline).unwrap_or(0);
        // The baseline has to be between two lines, or before and after wouldn't line up.
        let padding = (baseline + 1) % 2;
        let ink = |row: usize, at: usize| {
            let row = row.checked_sub(padding).and_then(|row| rows.get(row));
            row.is_some_and(|row| row[at] == b'#')
        };
        let lines = (0..rows.len() + padding)
            .step_by(2)
            .map(|row| {
                (0..rows[baseline].len())
                    .map(|at| match (ink(row, at), ink(row + 1, at)) {
                        _ if rows[baseline][at] == b'+' => '│',
                        (false, false) => ' ',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        (true, true) => '█',
                    })
                    .collect()
            })
            .collect();
        Self {
            lines,
            above: (baseline + padding).div_ceil(2),
        }
    }
}

fn side_by_side(before: &Glyph, after: &Glyph) -> String {
    let [before, after] = [before, after].map(Sketch::new);
    let above = before.above.max(after.above);
    let below = (before.lines.len() - before.above).max(after.lines.len() - after.above);
    let line = |sketch: &Sketch, at: usize| {
        let line = (at + sketch.above).checked_sub(above);
        let line = line.and_then(|line| sketch.lines.get(line));
        line.cloned().unwrap_or_default()
    };
    let width = before.lines[0].chars().count().max("before".len());
    let mut lines = vec![format!("{:width$}   after", "before")];
    lines.extend((0..above + below).map(|at| {
        let line = format!("{:width$}   {}", line(&before, at), line(&after, at));
        line.trim_end().to_owned()
    }));
    lines.join("\n")
}

/// The picture: background, ink, cells, and less important text.
const COLORS: [Color; 4] = [
    [0xFF, 0xFF, 0xFF],
    [0x24, 0x29, 0x2E],
    [0xDD, 0xE3, 0xEA],
    [0x6A, 0x73, 0x7D],
];
const INK: u8 = 1;
const CELL: u8 = 2;
const MUTED: u8 = 3;

const ZOOM: i32 = 6;
const GAP: i32 = 12;
const LINE: i32 = (ASCENT + DESCENT) as i32;
/// How many lines of text a tile has. The last ones are for the name.
const TEXT_LINES: i32 = 4;
/// Room for the longest names, in characters.
const TEXT_COLUMNS: usize = 38;
/// Image viewers give up on pictures that are much taller.
const TALLEST: i32 = 16_000;
const FEWEST_COLUMNS: i32 = 5;

/// All the changes in one picture, one pixel per byte.
struct Sheet<'a> {
    font: &'a GlyphMap,
    width: usize,
    pixels: Vec<u8>,
}

impl<'a> Sheet<'a> {
    fn save(&self, path: &Path) -> Result<(), String> {
        images::write_png(path, self.width, &self.pixels, &COLORS)?;
        // The markdown goes to stdout, so this can't.
        let height = self.pixels.len() / self.width;
        eprintln!("{} ({} x {height})", path.display(), self.width);
        Ok(())
    }

    /// `font` is for the labels. `None` if there's nothing to show.
    fn new(font: &'a GlyphMap, sections: &[Section]) -> Option<Self> {
        let entries: Vec<(&str, &Entry)> = (sections.iter())
            .flat_map(|(title, entries)| entries.iter().map(move |entry| (*title, entry)))
            .collect();
        if entries.is_empty() {
            return None;
        }

        // Every drawing gets the same amount of room, so they all line up.
        let (mut left, mut right) = (0, i32::from(CELL_WIDTH));
        let (mut top, mut bottom) = (i32::from(ASCENT), -i32::from(DESCENT));
        for (_, entry) in &entries {
            for glyph in [entry.change.before, entry.change.after]
                .into_iter()
                .flatten()
            {
                let (x, y) = (i32::from(glyph.left()), i32::from(glyph.top()) + 1);
                left = left.min(x);
                right = right
                    .max(x + i32::from(glyph.width()))
                    .max(i32::from(glyph.advance()));
                top = top.max(y);
                bottom = bottom.min(y - glyph.height() as i32);
            }
        }
        let slot = (right - left) * ZOOM + GAP;
        let text = TEXT_COLUMNS as i32 * i32::from(CELL_WIDTH) + GAP;
        let tile = (
            (2 * slot).max(text) + GAP,
            (TEXT_LINES + 1) * LINE + (top - bottom) * ZOOM + 2 * GAP,
        );

        let count = entries.len() as i32;
        let columns = ((count * tile.1 + TALLEST - 1) / TALLEST).max(FEWEST_COLUMNS);
        let columns = columns.min(count);
        let header = LINE + 2 * GAP;
        let width = GAP + columns * tile.0;
        let height = header + (count + columns - 1) / columns * tile.1;
        let mut sheet = Self {
            font,
            width: width as usize,
            pixels: vec![0; width as usize * height as usize],
        };
        sheet.print((GAP, GAP), "left: before, right: after", MUTED);
        for (index, (title, entry)) in (0..).zip(entries) {
            let x = GAP + index % columns * tile.0;
            let y = header + index / columns * tile.1;
            let change = &entry.change;
            let place =
                (change.variant).map_or(String::new(), |name| format!(" in {}", plain(name)));
            let title = format!(
                "{} {}{place}",
                changelog::codepoints(change.text),
                title.to_lowercase()
            );
            sheet.print((x, y), &title, INK);
            sheet.print((x, y + LINE), &entry.width(), MUTED);
            for (line, text) in (2..TEXT_LINES).zip(wrap(&entry.name)) {
                sheet.print((x, y + line * LINE), &text, MUTED);
            }
            for (at, glyph) in (0..).zip([change.before, change.after]) {
                let Some(glyph) = glyph else { continue };
                let x = x + at * slot - left * ZOOM;
                let baseline = y + TEXT_LINES * LINE + GAP / 2 + top * ZOOM;
                sheet.cell((x, baseline), glyph);
                sheet.glyph((x, baseline), glyph, ZOOM, INK);
                // And once in the size it's made for.
                let baseline = baseline - bottom * ZOOM + GAP / 2 + i32::from(ASCENT);
                sheet.glyph((x, baseline), glyph, 1, INK);
            }
        }
        Some(sheet)
    }

    fn fill(&mut self, (x, y): (i32, i32), (width, height): (i32, i32), color: u8) {
        // Labels that are too long get cut off, and so does everything else.
        let columns = x.clamp(0, self.width as i32) as usize
            ..(x + width).clamp(0, self.width as i32) as usize;
        for y in y.max(0)..y + height {
            let start = y as usize * self.width;
            if let Some(row) = self
                .pixels
                .get_mut(start + columns.start..start + columns.end)
            {
                row.fill(color);
            }
        }
    }

    /// The room a glyph has on a line, so you can see what sticks out.
    fn cell(&mut self, (x, baseline): (i32, i32), glyph: &Glyph) {
        let size = (i32::from(glyph.advance()) * ZOOM, LINE * ZOOM);
        self.fill((x, baseline - i32::from(ASCENT) * ZOOM), size, CELL);
    }

    /// `baseline` is the edge right below the pixels that stand on it.
    fn glyph(&mut self, (x, baseline): (i32, i32), glyph: &Glyph, zoom: i32, color: u8) {
        for (column, row) in glyph.pixels() {
            let at = (x + column * zoom, baseline - (row + 1) * zoom);
            self.fill(at, (zoom, zoom), color);
        }
    }

    fn print(&mut self, (x, y): (i32, i32), text: &str, color: u8) {
        let font = self.font;
        for (x, c) in (x..).step_by(CELL_WIDTH.into()).zip(text.chars()) {
            if let Some(glyph) = font.get(&c.into()) {
                self.glyph((x, y + i32::from(ASCENT)), glyph, 1, color);
            }
        }
    }
}

/// Lines of up to [`TEXT_COLUMNS`] characters.
fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= TEXT_COLUMNS => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_previews_stop_early_and_say_how_much_is_missing() {
        let glyph = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let characters: Vec<u32> = (0x4E00..0x4E00 + 100).collect();
        let entries = (characters.chunks(1))
            .map(|text| Entry {
                change: Change {
                    variant: None,
                    text,
                    before: None,
                    after: Some(&glyph),
                },
                name: name(text[0], None),
            })
            .collect();
        let sections = [("Added", entries), ("Changed", Vec::new())];
        let full = markdown(&sections, true, usize::MAX);
        assert_eq!(full.matches("**U+").count(), 100);
        assert!(!full.contains("fit"));

        let longest = full.len() / 2;
        let cut = markdown(&sections, true, longest);
        let shown = cut.matches("**U+").count();
        assert!((40..60).contains(&shown), "{shown}");
        assert!(cut.contains(&format!("**{} more didn't fit here.**", 100 - shown)));
        assert!(cut.len() < longest + 200);
        assert_eq!(cut.matches("```").count(), 2 * shown);
    }

    #[test]
    fn invisible_and_private_characters_are_left_out() {
        for hidden in [
            0x0A, 0x20, 0xAD, 0x200B, 0x202E, 0xE000, 0xE0041, 0xF0001, 0xFFFF,
        ] {
            assert_eq!(sample(hidden), None, "U+{hidden:04X}");
        }
        assert_eq!(sample(0x41).as_deref(), Some("A"));
        assert_eq!(sample(0x301).as_deref(), Some("◌\u{301}"));
    }

    #[test]
    fn the_baseline_is_between_lines_however_tall_a_drawing_is() {
        for top in 0..14 {
            let glyph = Glyph::from_pixels(6, &[(0, 0), (0, top)]).unwrap();
            let sketch = Sketch::new(&glyph);
            let feet = &sketch.lines[sketch.above - 1];
            assert!(
                feet.starts_with(if top == 1 { "│█" } else { "│▄" }),
                "{top}: {feet}"
            );
            assert!(sketch.lines[sketch.above].starts_with("│ "), "{top}");
        }
    }
}
