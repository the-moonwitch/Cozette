//! What someone wants their Cozette to be like, and how to build it.
//!
//! The command line tool and the website read the same recipes through this code, so the same
//! recipe gives the same file from either.

use std::{collections::BTreeMap, fmt::Write as _};

use serde::Deserialize;
use unicode_properties::{EmojiStatus, UnicodeEmoji};

use crate::{Font, Format, Glyph, GlyphMap, GlyphSet, PsfSubset, font::Weight, format};

const LAST_CODEPOINT: u32 = char::MAX as u32;

/// The variant with drawings for bold fonts. Bold uses it by itself, so nobody has to pick it.
pub const BOLD: &str = "bold";

/// Emoji to Unicode, but prompts and terminal programs use them as plain text symbols, so leaving
/// out emoji keeps them.
const TEXT_AFTER_ALL: [char; 7] = ['⚡', '◽', '◾', '⚪', '⚫', '⬛', '⬜'];

/// One font file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub format: Format,
    /// `None` is the name a release would use.
    #[serde(default)]
    pub family: Option<String>,
    /// Take glyphs from the [`BOLD`] variant, and smear the ones it doesn't have. Not for
    /// [`Format::Ttc`], which always has both weights.
    #[serde(default)]
    pub bold: bool,
    /// Draw every pixel as a block of this many by this many. Only for bitmap formats, up to
    /// [`Format::max_scale`].
    #[serde(default = "one")]
    pub scale: u32,
    /// Variants to take glyphs from. The last one that draws a character wins.
    #[serde(default)]
    pub alternates: Vec<String>,
    /// Draw characters like `->` as one shape.
    #[serde(default)]
    pub ligatures: bool,
    /// Inclusive codepoint ranges to keep. `None` keeps everything.
    #[serde(default)]
    pub ranges: Option<Vec<(u32, u32)>>,
    #[serde(default = "yes")]
    pub emoji: bool,
    #[serde(default = "yes")]
    pub icons: bool,
}

/// Whether a variant has bold drawings: [`BOLD`] itself, or ones for another variant, like
/// `slashed-zero-bold`. Bold fonts use them by themselves, so they aren't alternates.
fn is_bold(variant: &str) -> bool {
    variant == BOLD || variant.ends_with("-bold")
}

/// Whether bold makes a character's strokes thicker. Shapes that fill their cell or line up with the
/// next one stay the same: box drawing, blocks, braille and powerline separators. Otherwise double
/// lines and shades would fill up. Unicode has its own heavy lines. Weather icons stay the same too,
/// because sunrise and sunset would look alike, and the gaps between raindrops would close.
pub fn thickens(codepoint: u32) -> bool {
    !matches!(
        codepoint,
        0x23BA..=0x23BD
            | 0x2500..=0x259F
            | 0x2800..=0x28FF
            | 0xE0B0..=0xE0D4
            | 0xE300..=0xE3E3
            | 0x1CC00..=0x1CEBF
            | 0x1FB00..=0x1FBEF
    )
}

fn yes() -> bool {
    true
}

fn one() -> u32 {
    1
}

/// Characters a recipe can leave out in one go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Emoji,
    Icons,
}

impl Group {
    pub fn of(codepoint: u32) -> Option<Self> {
        let c = char::from_u32(codepoint)?;
        if matches!(codepoint, 0xE000..=0xF8FF | 0xF_0000..) {
            return Some(Self::Icons);
        }
        if TEXT_AFTER_ALL.contains(&c) {
            return None;
        }
        let emoji = match c.emoji_status() {
            // Unicode says these are colorful pictures unless something asks for text.
            EmojiStatus::EmojiPresentation
            | EmojiStatus::EmojiPresentationAndModifierBase
            | EmojiStatus::EmojiPresentationAndEmojiComponent
            | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent => true,
            // And these are text unless something asks for a picture. From here on that's 🌶 and
            // 🖥, which nobody thinks of as text. Before it, it's digits, arrows, ™ and ☀.
            EmojiStatus::EmojiOther
            | EmojiStatus::EmojiModifierBase
            | EmojiStatus::EmojiOtherAndEmojiComponent => codepoint >= 0x1F300,
            _ => false,
        };
        emoji.then_some(Self::Emoji)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Emoji => "emoji",
            Self::Icons => "icons",
        }
    }
}

impl Recipe {
    /// The whole font in `format`, the way a release has it.
    pub fn new(format: Format) -> Self {
        Self {
            format,
            family: None,
            bold: false,
            scale: 1,
            alternates: Vec::new(),
            ligatures: false,
            ranges: None,
            emoji: true,
            icons: true,
        }
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("can't read the recipe: {e}"))
    }

    pub fn build(&self, set: &GlyphSet, console: &PsfSubset) -> Result<Vec<u8>, String> {
        // Bold ink ends one pixel further right, which for nearly every letter is the next cell.
        if self.format == Format::Psf && self.bold {
            return Err(
                "console fonts (psf) can't be bold, because bold letters are wider than \
                        the console's cells"
                    .into(),
            );
        }
        if self.format == Format::Ttc && self.bold {
            return Err("ttc files always have both regular and bold, so leave out bold".into());
        }
        if self.ligatures && !self.format.has_ligatures() {
            return Err(format!(
                "{} fonts can't have ligatures; otb, ttf, ttc, otf and woff2 can",
                self.format.extension()
            ));
        }
        let fonts = self.fonts(set)?;
        if self.format == Format::Psf {
            let listed = console.codepoints();
            if !(fonts.iter())
                .flat_map(|font| font.glyphs.keys())
                .any(|codepoint| listed.contains(codepoint))
            {
                return Err("console fonts (psf) only have room for the characters in \
                            psf-subset.txt, and this recipe leaves all of them out"
                    .into());
            }
        }
        format::build(&fonts, self.format, console)
    }

    /// Everything that goes into the file: one font, or for [`Format::Ttc`] one for each weight.
    pub fn fonts(&self, set: &GlyphSet) -> Result<Vec<Font>, String> {
        if self.format != Format::Ttc {
            return Ok(vec![self.font(set)?]);
        }
        let weight = |bold| {
            let recipe = Self {
                bold,
                ..self.clone()
            };
            recipe.font(set)
        };
        Ok(vec![weight(false)?, weight(true)?])
    }

    fn checked_scale(&self) -> Result<u8, String> {
        let (format, most) = (self.format.extension(), self.format.max_scale());
        if self.format.is_vector() && self.scale != 1 {
            return Err(format!(
                "{format} fonts work at any size, so they can't be scaled; otb, bdf, psf and flf can"
            ));
        }
        if self.scale == 0 {
            return Err("the scale can't be 0; 1 is the normal size".into());
        }
        (u8::try_from(self.scale).ok())
            .filter(|&scale| scale <= most)
            .ok_or_else(|| {
                format!(
                    "a scale of {} is too large; the largest for {format} fonts is {most}",
                    self.scale
                )
            })
    }

    /// The glyphs and names of one weight.
    fn font(&self, set: &GlyphSet) -> Result<Font, String> {
        let scale = self.checked_scale()?;
        self.check_ranges()?;
        let alternates = self
            .alternates
            .iter()
            .map(|name| {
                let found = set.variants.get(name).filter(|_| !is_bold(name));
                found.ok_or_else(|| {
                    let names = set.variants.keys().map(String::as_str);
                    let known: Vec<_> = names.filter(|name| !is_bold(name)).collect();
                    format!(
                        "there's no alternate called {name:?}; there is {}",
                        known.join(", ")
                    )
                })
            })
            .collect::<Result<Vec<&GlyphMap>, String>>()?;
        let drawn_bold = |name: &str| set.variants.get(name).filter(|_| self.bold);
        let bold_alternates =
            (self.alternates.iter()).map(|name| drawn_bold(&format!("{name}-bold")));
        // Each with whether it's already bold, best one first.
        let mut drawings: Vec<(&GlyphMap, bool)> = (alternates.into_iter().zip(bold_alternates))
            .rev()
            .flat_map(|(plain, bold)| {
                bold.map(|bold| (bold, true))
                    .into_iter()
                    .chain([(plain, false)])
            })
            .collect();
        drawings.extend(drawn_bold(BOLD).map(|bold| (bold, true)));

        let mut glyphs = GlyphMap::new();
        for (&codepoint, base) in &set.base {
            if !self.keeps(codepoint) {
                continue;
            }
            let (glyph, is_bold) = (drawings.iter())
                .find_map(|&(glyphs, is_bold)| Some((glyphs.get(&codepoint)?, is_bold)))
                .unwrap_or((base, false));
            let smear = self.bold && !is_bold && thickens(codepoint);
            check_size(codepoint, glyph, smear, scale)?;
            let glyph = if smear {
                glyph.emboldened()
            } else {
                glyph.clone()
            };
            glyphs.insert(codepoint, glyph);
        }
        if glyphs.is_empty() {
            return Err(
                "this recipe leaves every character out, so there's nothing to build".into(),
            );
        }

        let font = Font {
            weight: if self.bold {
                Weight::Bold
            } else {
                Weight::Regular
            },
            ligatures: self.cut_ligatures(set, &glyphs),
            ..Font::new(self.family(), glyphs)
        };
        // Bold comes first so that strokes get thicker by a whole pixel of the drawing.
        Ok(if scale == 1 { font } else { font.scaled(scale) })
    }

    /// The ligatures whose characters are all in the font, in pieces of one cell.
    fn cut_ligatures(&self, set: &GlyphSet, glyphs: &GlyphMap) -> BTreeMap<Vec<u32>, Vec<Glyph>> {
        (set.ligatures.iter())
            .filter(|_| self.ligatures)
            .filter(|(text, _)| text.iter().all(|codepoint| glyphs.contains_key(codepoint)))
            .map(|(text, glyph)| {
                let count = text.len() as u8;
                let parts = if self.bold {
                    glyph.emboldened().split(count)
                } else {
                    glyph.split(count)
                };
                (text.clone(), parts)
            })
            .collect()
    }

    fn family(&self) -> String {
        match &self.family {
            Some(family) => family.trim().into(),
            None if self.format.is_vector() => "CozetteVector".into(),
            None => format!("Cozette{}", self.size_name()),
        }
    }

    /// What tells fonts with different scales apart.
    fn size_name(&self) -> String {
        match self.scale {
            1 => String::new(),
            2 => "HiDpi".into(),
            scale => format!("{scale}x"),
        }
    }

    /// What the file is called when nobody picks a name. Only meant for recipes that build.
    pub fn file_name(&self) -> String {
        let mut size = self.size_name();
        let (stem, bold) = match &self.family {
            Some(family) => (family.replace(' ', ""), "Bold"),
            None if self.format.is_vector() => ("CozetteVector".into(), "Bold"),
            None => {
                if !size.is_empty() {
                    size = format!("_{}", size.to_lowercase());
                }
                ("cozette".into(), "_bold")
            }
        };
        // The family can have it in its name already.
        if stem.ends_with(&size) {
            size.clear();
        }
        let bold = if self.bold { bold } else { "" };
        format!("{stem}{size}{bold}.{}", self.format.extension())
    }

    /// The command that builds the same file from a checkout of the repo.
    pub fn command(&self) -> String {
        let mut out = format!(
            "cargo run --release -- build --format {}",
            self.format.extension()
        );
        if let Some(family) = &self.family {
            write!(out, " --family {}", quoted(family)).unwrap();
        }
        if self.bold {
            out.push_str(" --bold");
        }
        if self.scale != 1 {
            write!(out, " --scale {}", self.scale).unwrap();
        }
        for name in &self.alternates {
            write!(out, " --alternate {}", quoted(name)).unwrap();
        }
        if self.ligatures {
            out.push_str(" --ligatures");
        }
        if let Some(ranges) = &self.ranges {
            let ranges: Vec<_> = ranges
                .iter()
                .map(|(first, last)| format!("{first:04X}-{last:04X}"))
                .collect();
            write!(out, " --ranges {}", quoted(&ranges.join(","))).unwrap();
        }
        for (kept, flag) in [(self.emoji, " --no-emoji"), (self.icons, " --no-icons")] {
            if !kept {
                out.push_str(flag);
            }
        }
        out
    }

    fn keeps(&self, codepoint: u32) -> bool {
        let in_range = |&(first, last): &(u32, u32)| (first..=last).contains(&codepoint);
        self.ranges
            .as_ref()
            .is_none_or(|ranges| ranges.iter().any(in_range))
            && match Group::of(codepoint) {
                Some(Group::Emoji) => self.emoji,
                Some(Group::Icons) => self.icons,
                None => true,
            }
    }

    fn check_ranges(&self) -> Result<(), String> {
        for &(first, last) in self.ranges.iter().flatten() {
            if first > last {
                return Err(format!(
                    "the range {first:04X}-{last:04X} is backwards; put the smaller number first"
                ));
            }
            if last > LAST_CODEPOINT {
                return Err(format!(
                    "the range {first:04X}-{last:04X} goes past the last character there is, \
                     {LAST_CODEPOINT:X}"
                ));
            }
        }
        Ok(())
    }
}

/// Cozette's own glyphs fit every scale there is, but drawings from the website's editor can be
/// anything.
fn check_size(codepoint: u32, glyph: &Glyph, smear: bool, scale: u8) -> Result<(), String> {
    let widest = Glyph::MAX_WIDTH.min(Glyph::MAX_SCALED_WIDTH / usize::from(scale));
    let widest = widest - usize::from(smear);
    let width = usize::from(glyph.width());
    if width > widest {
        let style = match (smear, scale) {
            (false, 1) => String::new(),
            (true, 1) => "in bold ".into(),
            (false, scale) => format!("at a scale of {scale} "),
            (true, scale) => format!("in bold at a scale of {scale} "),
        };
        return Err(format!(
            "the drawing for U+{codepoint:04X} is {width} pixels wide, but {style}it can only be \
             {widest}"
        ));
    }
    // Coordinates that still fit an `i8` after scaling, with a row to spare.
    let reach = i32::from(128 / scale.max(2));
    let (left, top) = (i32::from(glyph.left()), i32::from(glyph.top()));
    let bottom = top - glyph.height() as i32;
    if left < -reach
        || left + width as i32 >= reach
        || bottom < -reach
        || top >= reach - 1
        || i32::from(glyph.advance()) >= reach
    {
        return Err(format!(
            "the drawing for U+{codepoint:04X} reaches too far from its cell"
        ));
    }
    Ok(())
}

/// `text` as one shell word. Family names can only be letters, digits and spaces, and double
/// quotes around those work in every shell, Windows ones included. Anything else is a mistake, but
/// it still shouldn't be able to run something when pasted.
fn quoted(text: &str) -> String {
    let all =
        |allowed: &str| (text.chars()).all(|c| c.is_ascii_alphanumeric() || allowed.contains(c));
    if !text.is_empty() && all("-_,") {
        text.into()
    } else if all(" -_,") {
        format!("\"{text}\"")
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(width: i32) -> Glyph {
        let ink: Vec<_> = (0..width).map(|x| (x, 0)).collect();
        Glyph::from_pixels(6, &ink).unwrap()
    }

    fn arrow() -> Glyph {
        Glyph::from_pixels(12, &[(4, 0), (5, 0), (6, 0), (10, 0)]).unwrap()
    }

    fn set() -> GlyphSet {
        GlyphSet {
            base: [0x31, 0x37, 0x41, 0x2192, 0xE0B0, 0x1F600]
                .map(|codepoint| (codepoint, dot(1)))
                .into(),
            variants: [
                ("a".into(), [(0x37, dot(2)), (0x1E0A7, dot(2))].into()),
                ("b".into(), [(0x37, dot(3))].into()),
                (BOLD.into(), [(0x37, dot(5)), (0x41, dot(5))].into()),
                ("b-bold".into(), [(0x37, dot(6))].into()),
            ]
            .into(),
            ligatures: [(vec![0x31, 0x37], arrow()), (vec![0x31, 0x2D], arrow())].into(),
        }
    }

    fn parse(json: &str) -> Recipe {
        Recipe::parse(json).unwrap()
    }

    fn error(json: &str) -> String {
        let subset = PsfSubset::parse("41").unwrap();
        parse(json).build(&set(), &subset).unwrap_err()
    }

    #[test]
    fn default_file_names_are_the_release_ones() {
        let name = |rest: &str| parse(&format!("{{\"format\":{rest}}}")).file_name();
        assert_eq!(name(r#""otb""#), "cozette.otb");
        assert_eq!(name(r#""psf","scale":2"#), "cozette_hidpi.psf");
        assert_eq!(
            name(r#""otb","scale":3,"bold":true"#),
            "cozette_3x_bold.otb"
        );
        assert_eq!(
            name(r#""bdf","scale":4,"family":"My Font""#),
            "MyFont4x.bdf"
        );
        assert_eq!(name(r#""bdf","scale":4,"family":"My 4x""#), "My4x.bdf");
        assert_eq!(name(r#""woff2""#), "CozetteVector.woff2");
        assert_eq!(name(r#""ttf","bold":true"#), "CozetteVectorBold.ttf");
        assert_eq!(name(r#""ttc""#), "CozetteVector.ttc");
        assert_eq!(name(r#""otf","family":" My Font ""#), "MyFont.otf");
        assert_eq!(
            name(r#""otb","scale":2,"family":"My HiDpi""#),
            "MyHiDpi.otb"
        );
    }

    #[test]
    fn alternates_replace_glyphs_but_never_add_any() {
        let font = |json| parse(json).font(&set()).unwrap().glyphs;
        let glyphs = font(r#"{"format":"otb","alternates":["b","a"]}"#);
        assert_eq!(glyphs[&0x37], dot(2));
        assert!(!glyphs.contains_key(&0x1E0A7));
        let glyphs = font(r#"{"format":"otb","alternates":["a"],"ranges":[[65,65]]}"#);
        assert_eq!(glyphs.into_keys().collect::<Vec<_>>(), [0x41]);
    }

    #[test]
    fn bold_drawings_win_over_the_smear_but_not_over_alternates() {
        let font = |json| parse(json).font(&set()).unwrap();
        let bold = font(r#"{"format":"otb","bold":true}"#);
        assert_eq!(bold.weight, Weight::Bold);
        let widths = |font: &Font| [0x31, 0x37, 0x41].map(|c| font.glyphs[&c].width());
        assert_eq!(widths(&bold), [2, 5, 5]);
        let mixed = font(r#"{"format":"otb","bold":true,"alternates":["a"]}"#);
        assert_eq!(widths(&mixed), [2, 3, 5]);
        // An alternate can have its own bold drawings, but the last alternate still wins.
        let own = font(r#"{"format":"otb","bold":true,"alternates":["a","b"]}"#);
        assert_eq!(widths(&own), [2, 6, 5]);
        let last = font(r#"{"format":"otb","bold":true,"alternates":["b","a"]}"#);
        assert_eq!(widths(&last), [2, 3, 5]);
        let regular = font(r#"{"format":"otb","alternates":["b"]}"#);
        assert_eq!(widths(&regular), [1, 3, 1]);
        assert_eq!(widths(&font(r#"{"format":"otb"}"#)), [1, 1, 1]);
    }

    #[test]
    fn shapes_that_would_fill_up_are_the_same_in_bold() {
        let glyphs =
            [0x41, 0x2551, 0x2592, 0x28FF, 0xE0B0, 0xE34C].map(|codepoint| (codepoint, dot(2)));
        let set = GlyphSet {
            base: glyphs.into(),
            ..GlyphSet::default()
        };
        let bold = parse(r#"{"format":"otb","bold":true}"#).font(&set).unwrap();
        let widths: Vec<_> = bold.glyphs.values().map(Glyph::width).collect();
        assert_eq!(widths, [3, 2, 2, 2, 2, 2]);
    }

    #[test]
    fn ligatures_are_cut_after_everything_else_happened_to_them() {
        let ligatures = |json| parse(json).font(&set()).unwrap().ligatures;
        assert!(ligatures(r#"{"format":"otb"}"#).is_empty());
        // The other one needs a hyphen, which this font doesn't have.
        let plain = ligatures(r#"{"format":"otb","ligatures":true}"#);
        assert_eq!(plain, [(vec![0x31, 0x37], arrow().split(2))].into());
        let both = ligatures(r#"{"format":"otb","ligatures":true,"bold":true,"scale":3}"#);
        let whole = arrow().emboldened().scaled(3);
        assert_eq!(both.into_values().next(), Some(whole.split(2)));
        let subset = r#"{"format":"otb","ligatures":true,"ranges":[[49,49]]}"#;
        assert!(ligatures(subset).is_empty());
    }

    #[test]
    fn dropping_a_group_keeps_everything_else() {
        let kept = |json| {
            let font = parse(json).font(&set()).unwrap();
            font.glyphs.into_keys().collect::<Vec<_>>()
        };
        assert_eq!(
            kept(r#"{"format":"otb","emoji":false}"#),
            [0x31, 0x37, 0x41, 0x2192, 0xE0B0]
        );
        assert_eq!(
            kept(r#"{"format":"otb","icons":false}"#),
            [0x31, 0x37, 0x41, 0x2192, 0x1F600]
        );
    }

    #[test]
    fn emoji_are_pictures_and_not_text_that_can_look_like_one() {
        for c in "😀🌶🖥🏽🇪✅❌✨⌛⭕🔲🃏🆗".chars() {
            assert_eq!(Group::of(c.into()), Some(Group::Emoji), "{c}");
        }
        for c in "#0©™→↔↩⌘☀☎✔❤▶★🅰🖎A⚡◽◾⚪⚫⬛⬜".chars() {
            assert_eq!(Group::of(c.into()), None, "{c}");
        }
        for codepoint in [0xE000, 0xF8FF, 0xF0000, 0x10FFFD] {
            assert_eq!(Group::of(codepoint), Some(Group::Icons));
        }
    }

    #[test]
    fn mistakes_are_explained() {
        for (json, expected) in [
            (
                r#"{"format":"otb","ranges":[[66,65]]}"#,
                "0042-0041 is backwards",
            ),
            (
                r#"{"format":"otb","ranges":[[0,1114112]]}"#,
                "past the last character",
            ),
            (r#"{"format":"otb","ranges":[]}"#, "nothing to build"),
            (r#"{"format":"otb","ranges":[[1,2]]}"#, "nothing to build"),
            (r#"{"format":"psf","ranges":[[49,49]]}"#, "psf-subset.txt"),
            (r#"{"format":"psf","bold":true}"#, "can't be bold"),
            (r#"{"format":"ttc","bold":true}"#, "always have both"),
            (r#"{"format":"ttf","scale":3}"#, "can't be scaled"),
            (r#"{"format":"ttf","scale":0}"#, "can't be scaled"),
            (r#"{"format":"otb","scale":0}"#, "can't be 0"),
            (
                r#"{"format":"otb","scale":10}"#,
                "largest for otb fonts is 9",
            ),
            (
                r#"{"format":"bdf","scale":10}"#,
                "largest for bdf fonts is 9",
            ),
            (
                r#"{"format":"psf","scale":258}"#,
                "largest for psf fonts is 9",
            ),
            (r#"{"format":"psf","ligatures":true}"#, "psf fonts can't"),
            (r#"{"format":"bdf","ligatures":true}"#, "bdf fonts can't"),
            (r#"{"format":"flf","ligatures":true}"#, "flf fonts can't"),
            (r#"{"format":"otb","alternates":["c"]}"#, "there is a, b"),
            (r#"{"format":"otb","alternates":["bold"]}"#, "there is a, b"),
            (
                r#"{"format":"otb","alternates":["b-bold"]}"#,
                "there is a, b",
            ),
            (r#"{"format":"otb","family":"  "}"#, "needs a name"),
            (r#"{"format":"otb","family":"Cozétte"}"#, "'é' can't be in"),
            (
                r#"{"format":"otb","family":"Twenty Six Characters Long"}"#,
                "make it 3 shorter",
            ),
        ] {
            let error = error(json);
            assert!(error.contains(expected), "{json}: {error}");
        }
        assert!(Recipe::parse(r#"{"format":"otb","blod":true}"#).is_err());
        assert!(Recipe::parse("{}").is_err());
    }

    #[test]
    fn drawings_that_would_overflow_a_format_are_errors() {
        let build = |glyph: Glyph, bold, scale| {
            let set = GlyphSet {
                base: [(0x41, glyph)].into(),
                ..GlyphSet::default()
            };
            let formats = Format::ALL.into_iter();
            formats
                // A ttc is two of the ttf files.
                .filter(|&format| format != Format::Ttc && !(bold && format == Format::Psf))
                .filter(|format| scale == 1 || !format.is_vector())
                .map(|format| {
                    let recipe = Recipe {
                        bold,
                        scale,
                        ..Recipe::new(format)
                    };
                    recipe.build(&set, &PsfSubset::parse("41\nclip 41").unwrap())
                })
                .collect::<Vec<_>>()
        };
        for (bold, scale, widest) in [
            (false, 1, 32),
            (true, 1, 31),
            (false, 2, 32),
            (true, 2, 31),
            (false, 5, 25),
            (true, 5, 24),
            (true, 8, 15),
        ] {
            // Centered, because the reach is smaller than this at large scales.
            let bar = |width: i32| {
                let ink: Vec<_> = (0..width).map(|x| (x - width / 2, 0)).collect();
                Glyph::from_pixels(6, &ink).unwrap()
            };
            assert!(build(bar(widest), bold, scale).iter().all(Result::is_ok));
            if widest < 32 {
                let wider = build(bar(widest + 1), bold, scale);
                assert!(wider.iter().all(Result::is_err));
            }
        }
        // The corners of what's allowed have to survive every format, and one step further has to
        // be refused.
        for scale in 1..=9 {
            let reach = 128 / scale.max(2) as i32;
            let (first, last) = (-reach, reach - 2);
            for ink in [
                [(first, first + 1), (first + 3, last)],
                [(last - 3, first + 1), (last, last)],
            ] {
                let glyph = Glyph::from_pixels(reach as u8 - 1, &ink).unwrap();
                for bold in [false, true] {
                    for result in build(glyph.clone(), bold, scale) {
                        result.unwrap();
                    }
                }
            }
            for ink in [(first - 1, 0), (last + 2, 0), (0, last + 1), (0, first)] {
                let glyph = Glyph::from_pixels(6, &[ink]).unwrap();
                assert!(
                    build(glyph, false, scale).iter().all(Result::is_err),
                    "{ink:?} at {scale}"
                );
            }
        }
    }

    #[test]
    fn commands_only_quote_what_they_have_to() {
        let command = |json| {
            let command = parse(json).command();
            command.split_once("--format ").unwrap().1.to_owned()
        };
        assert_eq!(
            command(
                r#"{"format":"otb","family":"My Font","bold":true,"scale":3,
                "alternates":["a"],"ligatures":true,"ranges":[[0,591],[128512,128512]],
                "emoji":false,"icons":false}"#
            ),
            "otb --family \"My Font\" --bold --scale 3 --alternate a --ligatures \
             --ranges 0000-024F,1F600-1F600 --no-emoji --no-icons"
        );
        assert_eq!(
            command(r#"{"format":"psf","family":"$(ls)'"}"#),
            r"psf --family '$(ls)'\'''"
        );
    }
}
