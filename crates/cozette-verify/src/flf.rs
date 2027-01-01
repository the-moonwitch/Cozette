//! A FIGfont reader. figlet itself takes nearly anything for a font and prints garbage, so this
//! is much stricter.
//!
//! It follows the FIGfont Version 2 standard (`figfont.txt` in figlet's source), plus what figlet
//! and toilet need beyond that.

use std::collections::{BTreeMap, BTreeSet};

use cozette_core::{
    Font, Glyph,
    font::{ASCENT, DESCENT},
};

use crate::{Problem, Report};

/// What each character of the output looks like, from the names in Unicode 16. Its index has a bit
/// for each of its 2x4 pixels, left to right and top to bottom from the lowest one.
const BLOCKS: [&str; 8] = [
    " 𜺨𜺫🮂𜴀▘𜴁𜴂𜴃𜴄▝𜴅𜴆𜴇𜴈▀𜴉𜴊𜴋𜴌🯦𜴍𜴎𜴏𜴐𜴑𜴒𜴓𜴔𜴕𜴖𜴗",
    "𜴘𜴙𜴚𜴛𜴜𜴝𜴞𜴟🯧𜴠𜴡𜴢𜴣𜴤𜴥𜴦𜴧𜴨𜴩𜴪𜴫𜴬𜴭𜴮𜴯𜴰𜴱𜴲𜴳𜴴𜴵🮅",
    "𜺣𜴶𜴷𜴸𜴹𜴺𜴻𜴼𜴽𜴾𜴿𜵀𜵁𜵂𜵃𜵄▖𜵅𜵆𜵇𜵈▌𜵉𜵊𜵋𜵌▞𜵍𜵎𜵏𜵐▛",
    "𜵑𜵒𜵓𜵔𜵕𜵖𜵗𜵘𜵙𜵚𜵛𜵜𜵝𜵞𜵟𜵠𜵡𜵢𜵣𜵤𜵥𜵦𜵧𜵨𜵩𜵪𜵫𜵬𜵭𜵮𜵯𜵰",
    "𜺠𜵱𜵲𜵳𜵴𜵵𜵶𜵷𜵸𜵹𜵺𜵻𜵼𜵽𜵾𜵿𜶀𜶁𜶂𜶃𜶄𜶅𜶆𜶇𜶈𜶉𜶊𜶋𜶌𜶍𜶎𜶏",
    "▗𜶐𜶑𜶒𜶓▚𜶔𜶕𜶖𜶗▐𜶘𜶙𜶚𜶛▜𜶜𜶝𜶞𜶟𜶠𜶡𜶢𜶣𜶤𜶥𜶦𜶧𜶨𜶩𜶪𜶫",
    "▂𜶬𜶭𜶮𜶯𜶰𜶱𜶲𜶳𜶴𜶵𜶶𜶷𜶸𜶹𜶺𜶻𜶼𜶽𜶾𜶿𜷀𜷁𜷂𜷃𜷄𜷅𜷆𜷇𜷈𜷉𜷊",
    "𜷋𜷌𜷍𜷎𜷏𜷐𜷑𜷒𜷓𜷔𜷕𜷖𜷗𜷘𜷙𜷚▄𜷛𜷜𜷝𜷞▙𜷟𜷠𜷡𜷢▟𜷣▆𜷤𜷥█",
];
/// ASCII, then ÄÖÜäöüß.
const REQUIRED: usize = 102;
const UMLAUTS: [u32; 7] = [196, 214, 220, 228, 246, 252, 223];

/// Bits of `Full_Layout`.
const FITTING_OR_SMUSHING: i64 = 64 | 128;
const SMUSHING_RULES: i64 = 63;
/// The rules for equal characters and for hardblanks would make letters narrower. The others are
/// for `_|/\[]{}()<>`.
const HARMFUL_RULES: i64 = 1 | 32;

/// Older versions of figlet crash on code tags that are longer.
const LONGEST_TAG: usize = 95;

/// Checks that a FIGlet font has every character of `expected` except for control characters,
/// which figlet can't print. The required ones have to be there either way, but empty if they
/// aren't expected.
pub fn verify_flf(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    let font = match std::str::from_utf8(bytes)
        .map_err(|error| error.to_string())
        .and_then(|text| Flf::parse(text, &mut report))
    {
        Ok(font) => font,
        Err(error) => {
            report.file(format!("not a readable FIGfont: {error}"));
            return report.problems;
        }
    };
    font.check_header(expected, &mut report);

    let blocks: BTreeMap<char, u8> = (BLOCKS.iter().flat_map(|row| row.chars()))
        .zip(0..=u8::MAX)
        .collect();
    let mut letters = BTreeMap::new();
    for (index, letter) in font.letters.iter().enumerate() {
        let codepoint = letter.codepoint;
        let empty = letter.lines.iter().all(|line| line.is_empty());
        if index < REQUIRED && !expected.glyphs.contains_key(&codepoint) {
            if !empty {
                report.glyph(codepoint, "not expected, but isn't empty");
            }
            continue;
        }
        if letters.insert(codepoint, letter).is_some() {
            report.glyph(codepoint, "there more than once");
        }
    }
    let wanted = (expected.glyphs.iter())
        .map(|(&c, g)| (c, g))
        .filter(|(codepoint, _)| !matches!(codepoint, 1..=31 | 127..=159));
    for (codepoint, glyph, letter) in report.pair(wanted, letters) {
        let shape = Shape::new(codepoint, glyph, expected.scale);
        let widths: BTreeSet<_> = (letter.lines.iter())
            .map(|line| line.chars().count())
            .collect();
        if !widths.iter().eq([&shape.columns]) {
            let message = format!("lines are {widths:?} wide, expected {}", shape.columns);
            report.glyph(codepoint, message);
            continue;
        }
        // Without hardblanks, a space would vanish when someone asks figlet for tighter text.
        // Between pixels they would only keep letters from moving closer.
        let blanks = letter.lines.iter().flat_map(|line| line.chars());
        if glyph.is_blank() {
            if !blanks.clone().all(|c| c == font.hardblank) {
                report.glyph(codepoint, "isn't made of hardblanks");
            }
            continue;
        }
        let mut pixels = Vec::new();
        let mut unknown = None;
        for (index, line) in letter.lines.iter().enumerate() {
            let top = 4 * (font.baseline - index as i32) - 1;
            for (column, c) in line.chars().enumerate() {
                let Some(bits) = blocks.get(&c) else {
                    unknown = Some(c);
                    continue;
                };
                let x = shape.left + 2 * column as i32;
                let set = (0..8).filter(|bit| bits >> bit & 1 != 0);
                pixels.extend(set.map(|bit| (x + bit % 2, top - bit / 2)));
            }
        }
        if let Some(c) = unknown {
            report.glyph(codepoint, format!("{c:?} isn't a block"));
            continue;
        }
        let page = 4 * (font.baseline - font.height as i32)..4 * font.baseline;
        report.ink(codepoint, pixels, shape.pixels(glyph, page).into_iter());
    }
    report.problems
}

/// How a glyph fills a letter that can't overlap the ones around it.
struct Shape {
    left: i32,
    columns: usize,
    /// How box drawing and block elements go on above and below their cell.
    fills: Fills,
    scale: i32,
    advance: i32,
}

enum Fills {
    Nothing,
    LikeTheEdge,
    /// With rows that repeat every 4 pixels.
    LikeTheShade,
}

impl Shape {
    fn new(codepoint: u32, glyph: &Glyph, scale: u8) -> Self {
        let fills = match codepoint {
            0x2591..=0x2593 | 0x1FB8C..=0x1FB94 => Fills::LikeTheShade,
            // Box drawing, block elements, sextants, wedges, eighths and octants.
            0x2500..=0x259F | 0x1FB00..=0x1FB8B | 0x1CD00..=0x1CDE5 | 0x1CEA0..=0x1CEAF => {
                Fills::LikeTheEdge
            }
            _ => Fills::Nothing,
        };
        let advance = i32::from(glyph.advance());
        // Everything between the origin, the advance and the ink. An odd column is on the left.
        let mut edges = vec![0, advance];
        if matches!(fills, Fills::Nothing) {
            edges.extend(glyph.pixels().flat_map(|(x, _)| [x, x + 1]));
        }
        let [first, last] = [edges.iter().min(), edges.iter().max()].map(|edge| *edge.unwrap());
        let columns = (last - first).unsigned_abs().div_ceil(2) as usize;
        Self {
            left: last - 2 * columns as i32,
            columns,
            fills,
            scale: scale.into(),
            advance,
        }
    }

    /// What the letter should look like in the rows of `page`.
    fn pixels(&self, glyph: &Glyph, page: std::ops::Range<i32>) -> Vec<(i32, i32)> {
        if matches!(self.fills, Fills::Nothing) {
            return glyph.pixels().collect();
        }
        let (top, bottom) = (
            i32::from(ASCENT) * self.scale - 1,
            -i32::from(DESCENT) * self.scale,
        );
        let cell = (glyph.pixels())
            .filter(|(x, y)| (0..self.advance).contains(x) && (bottom..=top).contains(y));
        let mut all = Vec::new();
        for (x, y) in cell {
            all.push((x, y));
            match self.fills {
                Fills::LikeTheShade => {
                    let period = 4 * self.scale as usize;
                    // Only the rows next to an edge are the ones that repeat past it.
                    if y > top - period as i32 {
                        all.extend((y..page.end).step_by(period).skip(1).map(|y| (x, y)));
                    }
                    if y < bottom + period as i32 {
                        let below = (page.start..=y).rev().step_by(period).skip(1);
                        all.extend(below.map(|y| (x, y)));
                    }
                }
                _ => {
                    if y == top {
                        all.extend((top + 1..page.end).map(|y| (x, y)));
                    }
                    if y == bottom {
                        all.extend((page.start..bottom).map(|y| (x, y)));
                    }
                }
            }
        }
        all
    }
}

struct Flf<'a> {
    hardblank: char,
    /// Lines of each letter, and how many of them are above the baseline.
    height: usize,
    baseline: i32,
    max_length: usize,
    old_layout: i64,
    direction: i64,
    full_layout: i64,
    comments: Vec<&'a str>,
    letters: Vec<Letter<'a>>,
    /// The longest line of a letter, with endmarks.
    longest: usize,
}

struct Letter<'a> {
    codepoint: u32,
    /// Without endmarks.
    lines: Vec<&'a str>,
}

impl<'a> Flf<'a> {
    fn parse(text: &'a str, report: &mut Report) -> Result<Self, String> {
        let text = text.strip_suffix('\n').ok_or("the last line doesn't end")?;
        let mut lines = text.split('\n').enumerate();
        let header = lines.next().map_or("", |(_, line)| line);
        let rest = header.strip_prefix("flf2a").ok_or("wrong signature")?;
        let hardblank = rest.chars().next().ok_or("no hardblank")?;
        let numbers: Vec<i64> = rest[hardblank.len_utf8()..]
            .strip_prefix(' ')
            .and_then(|rest| rest.split(' ').map(|n| n.parse().ok()).collect())
            .ok_or_else(|| format!("bad header {header:?}"))?;
        let [
            height,
            baseline,
            max_length,
            old_layout,
            comments,
            direction,
            full_layout,
            tags,
        ] = numbers[..]
        else {
            return Err(format!("{} numbers in the header, not 8", numbers.len()));
        };
        if !(1..=1000).contains(&height) || !(1..=height).contains(&baseline) {
            return Err(format!("height {height} with baseline {baseline}"));
        }
        let comments = (0..comments)
            .map(|_| lines.next().map(|(_, line)| line))
            .collect::<Option<_>>()
            .ok_or("the comments end early")?;

        let mut font = Self {
            hardblank,
            height: height as usize,
            baseline: baseline as i32,
            max_length: usize::try_from(max_length).map_err(|e| e.to_string())?,
            old_layout,
            direction,
            full_layout,
            comments,
            letters: Vec::new(),
            longest: 0,
        };
        for codepoint in (32..=126).chain(UMLAUTS) {
            font.letter(codepoint, &mut lines)?;
        }
        while let Some((index, tag)) = lines.next() {
            let codepoint = code(tag).map_err(|what| format!("line {}: {what}", index + 1))?;
            font.letter(codepoint, &mut lines)?;
        }
        let tagged = font.letters.len() - REQUIRED;
        report.check("Codetag_Count", tags, tagged as i64);
        Ok(font)
    }

    fn letter(
        &mut self,
        codepoint: u32,
        lines: &mut impl Iterator<Item = (usize, &'a str)>,
    ) -> Result<(), String> {
        let mut letter = Letter {
            codepoint,
            lines: Vec::new(),
        };
        for row in 1..=self.height {
            let (index, line) = lines
                .next()
                .ok_or_else(|| format!("U+{codepoint:04X} ends early"))?;
            self.longest = self.longest.max(line.chars().count());
            // figlet removes as many of the last character as there are, whatever it is.
            let ink = (line.chars().next_back()).map_or("", |mark| line.trim_end_matches(mark));
            let marks = if row == self.height { "@@" } else { "@" };
            if line.strip_prefix(ink) != Some(marks) {
                return Err(format!("line {}: should end with {marks}", index + 1));
            }
            letter.lines.push(ink);
        }
        self.letters.push(letter);
        Ok(())
    }

    fn check_header(&self, expected: &Font, report: &mut Report) {
        report.check("Hardblank", self.hardblank, '$');
        report.check("Max_Length", self.max_length, self.longest);
        report.check("Old_Layout", self.old_layout, -1);
        report.check("Print_Direction", self.direction, 0);
        let layout = self.full_layout;
        if !(0..=32767).contains(&layout) || layout & FITTING_OR_SMUSHING != 0 {
            report.file(format!("Full_Layout {layout} isn't for full width"));
        }
        // No rules at all would mean that letters cover each other.
        if layout & SMUSHING_RULES == 0 || layout & HARMFUL_RULES != 0 {
            report.file(format!("Full_Layout {layout} lets letters lose pixels"));
        }
        let name = expected.full_name();
        let title = self.comments.first().copied().unwrap_or_default();
        if !title.starts_with(&name) {
            report.file(format!("the first comment is {title:?}, expected {name:?}"));
        }
    }
}

/// The codepoint in a code tag. Only hex, because toilet misreads octal.
fn code(tag: &str) -> Result<u32, String> {
    if tag.len() > LONGEST_TAG {
        return Err("the code tag is too long".into());
    }
    let number = tag.split(' ').next().unwrap_or_default();
    (number.strip_prefix("0x"))
        .filter(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .filter(|&codepoint| char::from_u32(codepoint).is_some())
        .ok_or_else(|| format!("{tag:?} isn't a code tag"))
}
