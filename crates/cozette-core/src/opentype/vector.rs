use write_fonts::{
    BuilderError, FontBuilder,
    read::tables::glyf::CurvePoint,
    tables::{
        gasp::{Gasp, GaspRange, GaspRangeBehavior},
        glyf::{Bbox, Contour, GlyfLocaBuilder, SimpleGlyph},
        head::Flags,
        loca::LocaFormat,
        maxp::Maxp,
    },
    types::Tag,
};

use super::{cff, sfnt::Face, trace::trace};
use crate::Font;

pub fn write_ttf(font: &Font) -> Result<Vec<u8>, String> {
    truetype(font, Flags::empty())
}

/// The TrueType build as it has to look inside a WOFF2 file.
pub fn ttf_for_woff2(font: &Font) -> Result<Vec<u8>, String> {
    truetype(font, Flags::LOSSLESS_TRANSFORMED_FONT_DATA)
}

pub fn write_otf(font: &Font) -> Result<Vec<u8>, String> {
    let face = Face::new(font)?;
    let maxp = Maxp::new(face.glyph_count() as u16);
    let mut tables = face.tables(Flags::empty(), LocaFormat::Short, maxp)?;
    tables.add_raw(Tag::new(b"CFF "), cff::write(font, &face));
    add_gasp(&mut tables, font)?;
    Ok(tables.build())
}

fn truetype(font: &Font, extra_flags: Flags) -> Result<Vec<u8>, String> {
    let face = Face::new(font)?;
    let mut outlines = GlyfLocaBuilder::new();
    let (mut max_points, mut max_contours) = (0, 0);
    for glyph in face.glyphs() {
        // TrueType wants the ink on the right of the path, the other way round from the tracer.
        let contours: Vec<Contour> = trace(glyph)
            .into_iter()
            .map(|contour| {
                let points = contour.into_iter().rev();
                points
                    .map(|(x, y)| CurvePoint::on_curve(x * face.unit, y * face.unit))
                    .collect::<Vec<_>>()
                    .into()
            })
            .collect();
        max_points = max_points.max(contours.iter().map(Contour::len).sum());
        max_contours = max_contours.max(contours.len());
        let mut outline = SimpleGlyph {
            contours,
            ..Default::default()
        };
        if !glyph.is_blank() {
            let (left, top) = (i16::from(glyph.left()), i16::from(glyph.top()) + 1);
            outline.bbox = Bbox {
                x_min: left * face.unit,
                y_min: (top - glyph.height() as i16) * face.unit,
                x_max: (left + i16::from(glyph.width())) * face.unit,
                y_max: top * face.unit,
            };
        }
        outlines.add_glyph(&outline).map_err(|e| e.to_string())?;
    }
    let (glyf, loca, loca_format) = outlines.build();
    let maxp = face.truetype_maxp(max_points as u16, max_contours as u16);
    let mut tables = face.tables(extra_flags, loca_format, maxp)?;
    let mut add = || -> Result<(), BuilderError> {
        tables.add_table(&glyf)?.add_table(&loca)?;
        Ok(())
    };
    add().map_err(|e| e.to_string())?;
    add_gasp(&mut tables, font)?;
    Ok(tables.build())
}

/// At multiples of the native size every edge falls on a pixel boundary, and smoothing could only
/// blur it (ClearType's filter does), so those sizes ask for plain black and white. In between,
/// black and white would make stems uneven, so everything else is smoothed.
fn add_gasp(tables: &mut FontBuilder, font: &Font) -> Result<(), String> {
    const CRISP_MULTIPLES: u16 = 8;
    let native = u16::from(font.line_height());
    let smooth = GaspRangeBehavior::GASP_DOGRAY | GaspRangeBehavior::GASP_SYMMETRIC_SMOOTHING;
    let crisp = GaspRangeBehavior::GASP_GRIDFIT;
    let mut ranges = Vec::new();
    for multiple in 1..=CRISP_MULTIPLES {
        ranges.push(GaspRange::new(native * multiple - 1, smooth));
        ranges.push(GaspRange::new(native * multiple, crisp));
    }
    ranges.push(GaspRange::new(u16::MAX, smooth));
    tables
        .add_table(&Gasp::new(1, ranges.len() as u16, ranges))
        .map_err(|e| e.to_string())?;
    Ok(())
}
