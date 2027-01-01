use brotli::enc::{BrotliEncoderParams, backward_references::BrotliEncoderMode};
use write_fonts::{
    read::{FontRef, ReadError, TableProvider, tables::glyf::Glyph},
    types::{GlyphId, Tag},
};

use super::vector;
use crate::Font;

/// The start of WOFF2's list of tags that are stored as an index. The rest aren't used here.
const KNOWN_TAGS: [&[u8; 4]; 29] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB",
];

/// Wraps the TrueType build in WOFF2, with the glyphs rearranged the way the format does it to make
/// them compress better.
pub fn write(font: &Font) -> Result<Vec<u8>, String> {
    let sfnt = vector::ttf_for_woff2(font)?;
    let fail = |error: &dyn std::fmt::Display| format!("woff2: {error}");
    let parsed = FontRef::new(&sfnt).map_err(|e| fail(&e))?;
    let mut records: Vec<_> = parsed.table_directory().table_records().iter().collect();
    // Decoders insist on loca directly following glyf; otherwise the sfnt's order stays.
    let (glyf, loca) = (Tag::new(b"glyf"), Tag::new(b"loca"));
    records.sort_by_key(|record| match record.tag() {
        tag if tag == loca => (glyf, 1),
        tag => (tag, 0),
    });

    let mut entries = Vec::new();
    let mut tables = Vec::with_capacity(sfnt.len());
    for record in &records {
        let tag = record.tag();
        let index = KNOWN_TAGS
            .iter()
            .position(|known| tag == **known)
            .expect("every table the vector writer makes is known") as u8;
        // Version 0 means transformed for glyf and loca, and stored as it is for everything else.
        entries.push(index);
        write_base128(&mut entries, record.length());
        if tag == glyf {
            let transformed = transform_glyphs(&parsed).map_err(|e| fail(&e))?;
            write_base128(&mut entries, transformed.len() as u32);
            tables.extend_from_slice(&transformed);
        } else if tag == loca {
            // Decoders work it out from the glyphs.
            write_base128(&mut entries, 0);
        } else {
            let start = record.offset() as usize;
            tables.extend_from_slice(&sfnt[start..start + record.length() as usize]);
        }
    }

    let params = BrotliEncoderParams {
        quality: 11,
        mode: BrotliEncoderMode::BROTLI_MODE_FONT,
        size_hint: tables.len(),
        ..Default::default()
    };
    let mut compressed = Vec::new();
    brotli::BrotliCompress(&mut tables.as_slice(), &mut compressed, &params)
        .map_err(|e| fail(&e))?;

    const HEADER_LEN: usize = 48;
    let length = (HEADER_LEN + entries.len() + compressed.len()).next_multiple_of(4);
    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(b"wOF2");
    out.extend_from_slice(&sfnt[..4]); // flavor
    out.extend_from_slice(&(length as u32).to_be_bytes());
    out.extend_from_slice(&(records.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0; 2]);
    // Some decoders stop at this size, and they pad every glyph to 4 bytes.
    let decoded = sfnt.len() + 3 * usize::from(parsed.maxp().map_err(|e| fail(&e))?.num_glyphs());
    out.extend_from_slice(&(decoded as u32).to_be_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    // The file's own version, then the absent metadata and private blocks.
    out.resize(HEADER_LEN, 0);
    out.extend_from_slice(&entries);
    out.extend_from_slice(&compressed);
    out.resize(length, 0);
    Ok(out)
}

/// The transformed `glyf` table: one stream for each kind of data instead of one record for each
/// glyph. This only knows what the vector writer makes, which has no composite glyphs, no
/// instructions, and boxes that fit the points exactly.
fn transform_glyphs(font: &FontRef) -> Result<Vec<u8>, ReadError> {
    let (glyf, loca) = (font.glyf()?, font.loca(None)?);
    let count = font.maxp()?.num_glyphs();
    let mut contour_counts = Vec::new();
    let mut point_counts = Vec::new();
    let mut flags = Vec::new();
    let mut coordinates = Vec::new();
    for id in 0..count {
        let outline = match loca.get_glyf(GlyphId::from(id), &glyf)? {
            Some(Glyph::Simple(outline)) => outline,
            Some(Glyph::Composite(_)) => unreachable!("the vector writer makes no composites"),
            None => {
                contour_counts.extend_from_slice(&[0; 2]);
                continue;
            }
        };
        contour_counts.extend_from_slice(&outline.number_of_contours().to_be_bytes());
        let mut start = 0;
        for end in outline.end_pts_of_contours() {
            let end = end.get() + 1;
            write_255(&mut point_counts, end - start);
            start = end;
        }
        let mut pen = (0, 0);
        for point in outline.points() {
            write_step(
                &mut flags,
                &mut coordinates,
                point.x - pen.0,
                point.y - pen.1,
            );
            pen = (point.x, point.y);
        }
        write_255(&mut coordinates, 0); // no instructions
    }
    // A bit for each glyph whose box has to be written down, and then those boxes.
    let boxes = vec![0; usize::from(count).div_ceil(32) * 4];

    let mut out = Vec::new();
    for field in [
        0,
        0,
        count,
        font.head()?.index_to_loc_format().cast_unsigned(),
    ] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    let (composites, instructions) = (Vec::new(), Vec::new());
    let streams = [
        contour_counts,
        point_counts,
        flags,
        coordinates,
        composites,
        boxes,
        instructions,
    ];
    for stream in &streams {
        out.extend_from_slice(&(stream.len() as u32).to_be_bytes());
    }
    out.extend(streams.into_iter().flatten());
    Ok(out)
}

/// How far a point is from the one before it. The flag says how many bytes that takes, which way it
/// goes, and some of the highest bits. All points are on the curve.
fn write_step(flags: &mut Vec<u8>, coordinates: &mut Vec<u8>, dx: i16, dy: i16) {
    let sign = |d: i16| u16::from(d >= 0);
    let (x, y) = (dx.unsigned_abs(), dy.unsigned_abs());
    let signs = sign(dx) + 2 * sign(dy);
    let mut put = |bytes: &[u8]| coordinates.extend_from_slice(bytes);
    let flag = match (x, y) {
        (0, ..1280) => {
            put(&[y as u8]);
            (y >> 8) * 2 + sign(dy)
        }
        (..1280, 0) => {
            put(&[x as u8]);
            10 + (x >> 8) * 2 + sign(dx)
        }
        (1..=64, 1..=64) => {
            let (x, y) = (x - 1, y - 1);
            put(&[(x << 4 | y & 0xF) as u8]);
            20 + (x >> 4) * 16 + (y >> 4) * 4 + signs
        }
        (1..=768, 1..=768) => {
            let (x, y) = (x - 1, y - 1);
            put(&[x as u8, y as u8]);
            84 + (x >> 8) * 12 + (y >> 8) * 4 + signs
        }
        (..4096, ..4096) => {
            put(&[(x >> 4) as u8, (x << 4 | y >> 8) as u8, y as u8]);
            120 + signs
        }
        _ => {
            put(&x.to_be_bytes());
            put(&y.to_be_bytes());
            124 + signs
        }
    };
    flags.push(flag as u8);
}

/// WOFF2's `255UInt16`: one byte for small numbers, and a marker in front of bigger ones.
fn write_255(out: &mut Vec<u8>, value: u16) {
    match value {
        0..253 => out.push(value as u8),
        253..506 => out.extend_from_slice(&[255, (value - 253) as u8]),
        506..762 => out.extend_from_slice(&[254, (value - 506) as u8]),
        _ => {
            out.push(253);
            out.extend_from_slice(&value.to_be_bytes());
        }
    }
}

/// Big-endian groups of seven bits, all but the last with the high bit set.
fn write_base128(out: &mut Vec<u8>, value: u32) {
    let groups = (32 - value.leading_zeros()).div_ceil(7).max(1);
    for group in (0..groups).rev() {
        let more = if group > 0 { 0x80 } else { 0 };
        out.push((value >> (7 * group)) as u8 & 0x7F | more);
    }
}
