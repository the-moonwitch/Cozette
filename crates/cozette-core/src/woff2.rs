use brotli::enc::{BrotliEncoderParams, backward_references::BrotliEncoderMode};
use write_fonts::{read::FontRef, types::Tag};

use crate::{Font, vector};

/// The start of WOFF2's list of tags that are stored as an index. The rest aren't used here.
const KNOWN_TAGS: [&[u8; 4]; 18] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp",
];

/// Wraps the TrueType build in WOFF2.
///
/// `glyf` and `loca` are stored as they are. The format's optional transform for them is built
/// around curves and would need a second glyph encoder here.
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
        // Version 3 is "not transformed" for glyf and loca, version 0 for everything else.
        let transform = if tag == glyf || tag == loca { 3 } else { 0 };
        entries.push(transform << 6 | index);
        write_base128(&mut entries, record.length());
        let start = record.offset() as usize;
        tables.extend_from_slice(&sfnt[start..start + record.length() as usize]);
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
    out.extend_from_slice(&(sfnt.len() as u32).to_be_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    // The file's own version, then the absent metadata and private blocks.
    out.resize(HEADER_LEN, 0);
    out.extend_from_slice(&entries);
    out.extend_from_slice(&compressed);
    out.resize(length, 0);
    Ok(out)
}

/// Big-endian groups of seven bits, all but the last with the high bit set.
fn write_base128(out: &mut Vec<u8>, value: u32) {
    let groups = (32 - value.leading_zeros()).div_ceil(7).max(1);
    for group in (0..groups).rev() {
        let more = if group > 0 { 0x80 } else { 0 };
        out.push((value >> (7 * group)) as u8 & 0x7F | more);
    }
}
