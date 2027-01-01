use write_fonts::{
    tables::{head::Flags, loca::LocaFormat},
    types::Tag,
};

use super::sfnt::Face;
use crate::Font;

/// Writes an OpenType bitmap font: one 1-bit strike in `EBLC`/`EBDT` and no outlines.
///
/// `glyf` is there but empty, and `loca` says so for every glyph. That is what FontForge and
/// fonttosfnt write, so it's the shape FreeType, fontconfig and Pango are known to accept: they
/// treat the zero-length table as "no outlines" and offer the strike as a fixed size.
pub fn write(font: &Font) -> Result<Vec<u8>, String> {
    let face = Face::new(font)?;
    let (location, data) = strike(font, &face)?;
    let mut tables = face.tables(Flags::empty(), LocaFormat::Short, face.truetype_maxp(0, 0))?;
    tables
        .add_raw(Tag::new(b"EBLC"), location)
        .add_raw(Tag::new(b"EBDT"), data)
        .add_raw(Tag::new(b"glyf"), Vec::new())
        .add_raw(Tag::new(b"loca"), vec![0; (face.glyph_count() + 1) * 2]);
    Ok(tables.build())
}

/// The `EBLC` and `EBDT` tables.
fn strike(font: &Font, face: &Face) -> Result<(Vec<u8>, Vec<u8>), String> {
    const VERSION: u32 = 0x0002_0000;
    // Small metrics followed by byte-aligned rows.
    const IMAGE_FORMAT: u16 = 1;

    let mut data = VERSION.to_be_bytes().to_vec();
    let mut offsets = Vec::with_capacity(face.glyph_count() + 1);
    let images_start = data.len();
    for glyph in face.glyphs() {
        offsets.push((data.len() - images_start) as u32);
        let above_baseline = if glyph.is_blank() { 0 } else { glyph.top() + 1 };
        data.extend_from_slice(&[
            u8::try_from(glyph.height()).map_err(|_| "a glyph is too tall for a bitmap strike")?,
            glyph.width(),
            glyph.left().cast_unsigned(),
            above_baseline.cast_unsigned(),
            glyph.advance(),
        ]);
        let row_bytes = usize::from(glyph.width()).div_ceil(8);
        for bits in glyph.rows() {
            data.extend_from_slice(&bits.to_be_bytes()[..row_bytes]);
        }
    }
    offsets.push((data.len() - images_start) as u32);

    let last_glyph = face.glyph_count() as u16 - 1;
    let [_, bottom, _, top] = face.ink_box();
    // Strikes are measured in pixels, and don't have room for more than this.
    let pixels = |units: i16| (units / face.unit).clamp(i8::MIN.into(), i8::MAX.into()) as i8;
    let horizontal = [
        font.ascent().cast_signed(),
        -font.descent().cast_signed(),
        pixels(face.max_advance().cast_signed()),
        1, // caret slope numerator: upright
        0, // caret slope denominator
        0, // caret offset
        // The smallest left and right bearings. FreeType adds these to the width above to get the
        // font's widest advance, and xterm makes its cells from that, so overhang can't go here.
        0,
        0,
        pixels(top),
        pixels(bottom),
        0,
        0,
    ]
    .map(i8::cast_unsigned);
    let vertical = [0; 12];

    // Header, one size record, then its only index subtable: the array entry pointing at it and
    // the offset of every glyph's image.
    const SIZES_END: u32 = 8 + 48;
    const ARRAY_LEN: u32 = 8;
    let subtable_len = 8 + 4 * offsets.len() as u32;
    let mut location = Vec::with_capacity((SIZES_END + ARRAY_LEN + subtable_len) as usize);
    for field in [VERSION, 1, SIZES_END, ARRAY_LEN + subtable_len, 1, 0] {
        location.extend_from_slice(&field.to_be_bytes());
    }
    location.extend_from_slice(&horizontal);
    location.extend_from_slice(&vertical);
    for field in [0, last_glyph] {
        location.extend_from_slice(&field.to_be_bytes());
    }
    let (bit_depth, horizontal_metrics) = (1, 1);
    location.extend_from_slice(&[
        font.line_height(),
        font.line_height(),
        bit_depth,
        horizontal_metrics,
    ]);
    for field in [0, last_glyph] {
        location.extend_from_slice(&field.to_be_bytes());
    }
    location.extend_from_slice(&ARRAY_LEN.to_be_bytes());
    let index_format: u16 = 1;
    location.extend_from_slice(&index_format.to_be_bytes());
    location.extend_from_slice(&IMAGE_FORMAT.to_be_bytes());
    location.extend_from_slice(&(images_start as u32).to_be_bytes());
    for offset in offsets {
        location.extend_from_slice(&offset.to_be_bytes());
    }
    Ok((location, data))
}
