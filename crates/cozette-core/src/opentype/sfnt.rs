//! The tables every OpenType flavor shares, whatever its glyphs are stored as.

use std::iter::once;

use write_fonts::{
    BuilderError, FontBuilder,
    tables::{
        cmap::Cmap,
        head::{Flags, Head, MacStyle},
        hhea::Hhea,
        hmtx::{Hmtx, LongMetric},
        loca::LocaFormat,
        maxp::Maxp,
        name::{Name, NameRecord},
        os2::{Os2, SelectionFlags},
        post::Post,
    },
    types::{Fixed, GlyphId, LongDateTime, NameId, Tag, Version16Dot16},
};

use super::{coverage, ligature};
use crate::{
    Font, Glyph,
    common::{UNDERLINE_GAP, UNDERLINE_THICKNESS, glyph_name, ink_height},
    font::{
        ASCENT, CELL_WIDTH, COPYRIGHT, CREATED, DESCENT, FOUNDRY, LICENSE, LICENSE_URL, RELEASED,
        URL, VERSION, Weight,
    },
};

/// Font units per 1x pixel, if the scale divides it. Otherwise it's the next smaller number that
/// does, so that pixel edges are always whole units.
const PIXEL: i16 = 128;

/// Extremes over all inked glyphs, in the font's own pixels. `right` and `top` are the far edges.
#[derive(Default)]
struct Bounds {
    left: i16,
    right: i16,
    bottom: i16,
    top: i16,
    min_right_bearing: i16,
}

/// A font together with its glyph order: `.notdef`, then every codepoint in ascending order, then
/// the parts of each ligature.
pub struct Face<'a> {
    font: &'a Font,
    /// Font units per pixel of `font`.
    pub unit: i16,
    /// Font units per pixel of the drawings, which are smaller than `font` if it's scaled.
    pub pixel: i16,
    bounds: Bounds,
    notdef: Glyph,
}

impl<'a> Face<'a> {
    pub fn new(font: &'a Font) -> Result<Self, String> {
        let scale = i16::from(font.scale);
        let unit = PIXEL / scale;
        let mut face = Self {
            font,
            unit,
            pixel: unit * scale,
            bounds: Bounds::default(),
            notdef: notdef(font),
        };
        if face.glyph_count() > usize::from(u16::MAX) {
            return Err("the font has more glyphs than OpenType allows".into());
        }
        face.bounds = face
            .glyphs()
            .filter(|glyph| !glyph.is_blank())
            .map(|glyph| {
                let (left, top) = (i16::from(glyph.left()), i16::from(glyph.top()) + 1);
                let right = left + i16::from(glyph.width());
                Bounds {
                    left,
                    right,
                    bottom: top - glyph.height() as i16,
                    top,
                    min_right_bearing: i16::from(glyph.advance()) - right,
                }
            })
            .reduce(|a, b| Bounds {
                left: a.left.min(b.left),
                right: a.right.max(b.right),
                bottom: a.bottom.min(b.bottom),
                top: a.top.max(b.top),
                min_right_bearing: a.min_right_bearing.min(b.min_right_bearing),
            })
            .unwrap_or_default();
        Ok(face)
    }

    /// Glyphs in glyph order.
    pub fn glyphs(&self) -> impl Iterator<Item = &Glyph> {
        once(&self.notdef)
            .chain(self.font.glyphs.values())
            .chain(self.font.ligatures.values().flatten())
    }

    /// PostScript names in glyph order, except for `.notdef`.
    pub fn glyph_names(&self) -> impl Iterator<Item = String> {
        let parts = self.font.ligatures.keys().flat_map(|text| {
            let all: Vec<_> = text.iter().map(|&c| glyph_name(c)).collect();
            let joined = all.join("_");
            // Readers ignore what comes after the first dot, so copying text out of a PDF still
            // gives the characters.
            (0..)
                .zip(all)
                .map(move |(index, name): (usize, _)| format!("{name}.{joined}.{index}"))
        });
        let characters = self.font.glyphs.keys().map(|&c| glyph_name(c));
        characters.chain(parts)
    }

    /// Index of a character's glyph.
    fn glyph_id(&self, codepoint: u32) -> u16 {
        1 + self.font.glyphs.range(..codepoint).count() as u16
    }

    pub fn glyph_count(&self) -> usize {
        self.first_ligature_part() + self.font.ligatures.values().map(Vec::len).sum::<usize>()
    }

    /// Index of the first glyph that belongs to a ligature.
    fn first_ligature_part(&self) -> usize {
        1 + self.font.glyphs.len()
    }

    pub fn units_per_em(&self) -> u16 {
        u16::from(ASCENT + DESCENT) * self.pixel.cast_unsigned()
    }

    /// Top edge of the underline.
    pub fn underline_position(&self) -> i16 {
        -i16::from(UNDERLINE_GAP) * self.pixel
    }

    pub fn advance(&self, glyph: &Glyph) -> u16 {
        u16::from(glyph.advance()) * self.unit.cast_unsigned()
    }

    pub fn max_advance(&self) -> u16 {
        let advances = self.glyphs().map(|glyph| self.advance(glyph));
        advances.max().unwrap_or_default()
    }

    /// Left, bottom, right and top of the box around all the ink, in font units.
    pub fn ink_box(&self) -> [i16; 4] {
        let Bounds {
            left,
            bottom,
            right,
            top,
            ..
        } = self.bounds;
        [left, bottom, right, top].map(|edge| edge * self.unit)
    }

    pub fn postscript_name(&self) -> String {
        format!(
            "{}-{}",
            self.font.family.replace(' ', ""),
            self.font.style()
        )
    }

    /// The `maxp` of a TrueType font without instructions or composite glyphs.
    pub fn truetype_maxp(&self, max_points: u16, max_contours: u16) -> Maxp {
        Maxp {
            num_glyphs: self.glyph_count() as u16,
            max_points: Some(max_points),
            max_contours: Some(max_contours),
            max_composite_points: Some(0),
            max_composite_contours: Some(0),
            max_zones: Some(1),
            max_twilight_points: Some(0),
            max_storage: Some(0),
            max_function_defs: Some(0),
            max_instruction_defs: Some(0),
            max_stack_elements: Some(0),
            max_size_of_instructions: Some(0),
            max_component_elements: Some(0),
            max_component_depth: Some(0),
        }
    }

    /// Everything but the glyph data itself.
    pub fn tables(
        &self,
        extra_flags: Flags,
        loca_format: LocaFormat,
        maxp: Maxp,
    ) -> Result<FontBuilder<'static>, String> {
        let cmap = Cmap::from_mappings(self.font.glyphs.keys().zip(1..).filter_map(|(&c, id)| {
            // `build` has already turned away fonts that map anything but characters.
            Some((char::from_u32(c)?, GlyphId::new(id)))
        }))
        .map_err(|e| e.to_string())?;
        let mut builder = FontBuilder::new();
        let mut add = || -> Result<(), BuilderError> {
            builder
                .add_table(&self.head(extra_flags, loca_format))?
                .add_table(&self.hhea())?
                .add_table(&maxp)?
                .add_table(&self.os2())?
                .add_table(&self.hmtx())?
                .add_table(&cmap)?
                .add_table(&self.name())?
                .add_table(&self.post())?;
            if !self.font.ligatures.is_empty() {
                builder.add_table(&ligature::substitutions(
                    self.font,
                    |codepoint| self.glyph_id(codepoint),
                    self.first_ligature_part() as u16,
                ))?;
            }
            Ok(())
        };
        add().map_err(|e| e.to_string())?;
        Ok(builder)
    }

    fn head(&self, extra_flags: Flags, loca_format: LocaFormat) -> Head {
        let [x_min, y_min, x_max, y_max] = self.ink_box();
        Head {
            font_revision: revision(),
            checksum_adjustment: 0, // the builder fills this in
            flags: Flags::BASELINE_AT_Y_0
                | Flags::LSB_AT_X_0
                | Flags::FORCE_INTEGER_PPEM
                | extra_flags,
            units_per_em: self.units_per_em(),
            created: midnight(CREATED),
            modified: midnight(RELEASED),
            x_min,
            y_min,
            x_max,
            y_max,
            mac_style: match self.font.weight {
                Weight::Regular => MacStyle::empty(),
                Weight::Bold => MacStyle::BOLD,
            },
            lowest_rec_ppem: self.font.line_height().into(),
            index_to_loc_format: loca_format as i16,
            ..Default::default()
        }
    }

    fn hhea(&self) -> Hhea {
        Hhea {
            ascender: (i16::from(ASCENT) * self.pixel).into(),
            descender: (-i16::from(DESCENT) * self.pixel).into(),
            line_gap: 0.into(),
            advance_width_max: self.max_advance().into(),
            min_left_side_bearing: (self.bounds.left * self.unit).into(),
            min_right_side_bearing: (self.bounds.min_right_bearing * self.unit).into(),
            x_max_extent: (self.bounds.right * self.unit).into(),
            caret_slope_rise: 1,
            caret_slope_run: 0,
            caret_offset: 0,
            number_of_h_metrics: self.glyph_count() as u16,
        }
    }

    fn hmtx(&self) -> Hmtx {
        let metric = |glyph: &Glyph| LongMetric {
            advance: self.advance(glyph),
            side_bearing: i16::from(glyph.left()) * self.unit,
        };
        Hmtx::new(self.glyphs().map(metric).collect(), Vec::new())
    }

    fn os2(&self) -> Os2 {
        let ranges = coverage::unicode_ranges(&self.font.glyphs);
        let pages = coverage::code_pages(&self.font.glyphs);
        let height = |letter| ink_height(self.font, letter).unwrap_or_default() * self.unit;
        let bmp = |codepoint: Option<&u32>| {
            codepoint.map_or(0, |&c| u16::try_from(c).unwrap_or(u16::MAX))
        };
        let mut vendor = [b' '; 4];
        for (to, from) in vendor.iter_mut().zip(FOUNDRY.bytes()) {
            *to = from.to_ascii_uppercase();
        }
        let (weight_class, panose_weight, style) = match self.font.weight {
            Weight::Regular => (400, 5, SelectionFlags::REGULAR),
            Weight::Bold => (700, 8, SelectionFlags::BOLD),
        };
        let (latin_text, normal_sans, monospaced) = (2, 11, 9);
        Os2 {
            // The spec asks for the mean advance, but its main reader is GDI, where terminals take
            // it for the width of a cell. The mean here mostly counts emoji.
            x_avg_char_width: i16::from(CELL_WIDTH) * self.pixel,
            us_weight_class: weight_class,
            us_width_class: 5,
            fs_type: 0, // may be embedded freely
            y_subscript_x_size: 8 * self.pixel,
            y_subscript_y_size: 8 * self.pixel,
            y_subscript_x_offset: 0,
            y_subscript_y_offset: self.pixel,
            y_superscript_x_size: 8 * self.pixel,
            y_superscript_y_size: 8 * self.pixel,
            y_superscript_x_offset: 0,
            y_superscript_y_offset: 5 * self.pixel,
            y_strikeout_size: self.pixel,
            y_strikeout_position: 4 * self.pixel, // the row the hyphen is in
            s_family_class: 0,
            panose_10: [
                latin_text,
                normal_sans,
                panose_weight,
                monospaced,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            ul_unicode_range_1: ranges as u32,
            ul_unicode_range_2: (ranges >> 32) as u32,
            ul_unicode_range_3: (ranges >> 64) as u32,
            ul_unicode_range_4: (ranges >> 96) as u32,
            ach_vend_id: Tag::new(&vendor),
            fs_selection: style | SelectionFlags::USE_TYPO_METRICS | SelectionFlags::WWS,
            us_first_char_index: bmp(self.font.glyphs.keys().next()),
            us_last_char_index: bmp(self.font.glyphs.keys().next_back()),
            s_typo_ascender: i16::from(ASCENT) * self.pixel,
            s_typo_descender: -i16::from(DESCENT) * self.pixel,
            s_typo_line_gap: 0,
            // Not the full ink extent: GDI makes lines this tall, and box drawing has to join up.
            us_win_ascent: (i16::from(ASCENT) * self.pixel).cast_unsigned(),
            us_win_descent: (i16::from(DESCENT) * self.pixel).cast_unsigned(),
            ul_code_page_range_1: Some(pages as u32),
            ul_code_page_range_2: Some((pages >> 32) as u32),
            sx_height: Some(height('x')),
            s_cap_height: Some(height('H')),
            us_default_char: Some(0),
            us_break_char: Some(0x20),
            us_max_context: Some(ligature::max_context(self.font)),
            us_lower_optical_point_size: None,
            us_upper_optical_point_size: None,
        }
    }

    fn name(&self) -> Name {
        let unique = format!("{VERSION};{FOUNDRY};{}", self.postscript_name());
        let (windows, unicode_bmp, us_english) = (3, 1, 0x409);
        let record = |(id, text): (NameId, String)| {
            NameRecord::new(windows, unicode_bmp, us_english, id, text.into())
        };
        // The table has to be sorted by id.
        let names = [
            (NameId::COPYRIGHT_NOTICE, COPYRIGHT.into()),
            (NameId::FAMILY_NAME, self.font.family.clone()),
            (NameId::SUBFAMILY_NAME, self.font.style().into()),
            (NameId::UNIQUE_ID, unique),
            (NameId::FULL_NAME, self.font.full_name()),
            (NameId::VERSION_STRING, format!("Version {VERSION}")),
            (NameId::POSTSCRIPT_NAME, self.postscript_name()),
            (NameId::MANUFACTURER, FOUNDRY.into()),
            (NameId::DESIGNER, FOUNDRY.into()),
            (NameId::VENDOR_URL, URL.into()),
            (NameId::LICENSE_DESCRIPTION, LICENSE.trim_end().into()),
            (NameId::LICENSE_URL, LICENSE_URL.into()),
        ];
        Name::new(names.map(record).into())
    }

    fn post(&self) -> Post {
        Post {
            version: Version16Dot16::VERSION_3_0,
            underline_position: self.underline_position().into(),
            underline_thickness: (i16::from(UNDERLINE_THICKNESS) * self.pixel).into(),
            // Wide glyphs take exactly two cells, so in the sense that matters to the programs
            // reading this (may a terminal offer this font?) the pitch is fixed. MS Gothic and
            // other half and full width fonts say the same.
            is_fixed_pitch: 1,
            ..Default::default()
        }
    }
}

/// What missing characters look like: the box the font draws for U+0000, or a plain one if it was
/// subset away.
fn notdef(font: &Font) -> Glyph {
    if let Some(glyph) = font.glyphs.get(&0) {
        return glyph.clone();
    }
    let (left, right, top) = (1, i32::from(CELL_WIDTH) - 1, 8);
    let mut pixels = Vec::new();
    for y in 0..top {
        for x in left..right {
            if x == left || x == right - 1 || y == 0 || y == top - 1 {
                pixels.push((x, y));
            }
        }
    }
    let glyph = Glyph::from_pixels(CELL_WIDTH, &pixels).expect("the box is smaller than a cell");
    glyph.scaled(font.scale)
}

/// The start of a day in seconds since 1904, which is how `head` counts.
fn midnight((year, month, day): (i64, i64, i64)) -> LongDateTime {
    // Counting years from March puts the leap day at the end of one.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = |year: i64, month: i64, day: i64| {
        year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day
    };
    // January 1st, 1904 is in the March-based year 1903.
    LongDateTime::new((days(year, month, day) - days(1903, 10, 1)) * 86_400)
}

/// The version as major.minor-patch, two digits each. fontconfig picks the highest revision among
/// installed copies, so this has to grow with every release, including patch releases.
fn revision() -> Fixed {
    let mut parts = VERSION
        .split('.')
        .map(|part| part.parse::<i64>().expect("cargo versions are numeric"));
    let mut next = || parts.next().expect("cargo versions have three parts");
    let ten_thousandths = next() * 10_000 + next() * 100 + next();
    Fixed::from_bits(((ten_thousandths << 16) / 10_000) as i32)
}
