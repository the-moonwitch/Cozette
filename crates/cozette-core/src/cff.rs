//! The `CFF ` table. `write-fonts` can't write one, but a font without hints, subroutines or
//! curves only needs a small part of the format.

use crate::{
    common::{UNDERLINE_THICKNESS, glyph_name, ligature_part_name},
    font::CELL_WIDTH,
    sfnt::{Face, PIXEL, UNDERLINE_POSITION, UNITS_PER_EM},
    trace::{Contour, trace},
};

/// Strings below this id are built into the format.
const FIRST_CUSTOM_STRING: u16 = 391;
/// Type 2 charstrings may only push this many numbers before an operator.
const MAX_STACK: usize = 48;

pub fn write(face: &Face) -> Vec<u8> {
    let default_width = i16::from(CELL_WIDTH) * PIXEL;
    let charstrings: Vec<_> = face
        .glyphs()
        .map(|glyph| {
            let advance = face.advance(glyph).cast_signed();
            let width = (advance != default_width).then_some(advance);
            charstring(width, &trace(glyph), face.unit)
        })
        .collect();

    let mut strings = vec![
        face.font.full_name().into_bytes(),
        face.font.family.clone().into_bytes(),
        face.font.style().as_bytes().to_vec(),
    ];
    let [full_name, family, weight] = [0, 1, 2].map(|i| FIRST_CUSTOM_STRING + i);
    let first_glyph_name = FIRST_CUSTOM_STRING + strings.len() as u16;
    strings.extend(face.font.glyphs.keys().map(|&c| glyph_name(c).into_bytes()));
    for text in face.font.ligatures.keys() {
        strings.extend((0..text.len()).map(|i| ligature_part_name(text, i).into_bytes()));
    }

    // One run of names covers every glyph after .notdef, which isn't listed.
    let mut charset = vec![2];
    charset.extend_from_slice(&first_glyph_name.to_be_bytes());
    charset.extend_from_slice(&(face.glyph_count() as u16 - 2).to_be_bytes());

    let mut private = Vec::new();
    push_number(&mut private, default_width);
    private.push(20); // defaultWidthX; nominalWidthX stays 0

    let charstrings = index(&charstrings);
    let header = [1, 0, 4, 4];
    let names = index(&[face.postscript_name().into_bytes()]);
    let strings = index(&strings);
    let global_subroutines = index(&[]);

    let bounds = &face.bounds;
    let top_dict = |charset_at: usize, charstrings_at: usize, private_at: usize| {
        let mut dict = Vec::new();
        let mut entry = |operands: &[i16], operator: &[u8]| {
            for &operand in operands {
                push_number(&mut dict, operand);
            }
            dict.extend_from_slice(operator);
        };
        entry(&[full_name.cast_signed()], &[2]);
        entry(&[family.cast_signed()], &[3]);
        entry(&[weight.cast_signed()], &[4]);
        entry(&[1], &[12, 1]); // isFixedPitch, as in post
        // Unlike post, CFF measures to the middle of the underline.
        let thickness = i16::from(UNDERLINE_THICKNESS) * PIXEL;
        entry(&[UNDERLINE_POSITION - thickness / 2], &[12, 3]);
        entry(&[thickness], &[12, 4]);
        let bbox = [bounds.left, bounds.bottom, bounds.right, bounds.top];
        entry(&bbox.map(|edge| edge * face.unit), &[5]);
        // FontMatrix. Readers assume 1000 units per em without it, whatever head says.
        let scale = real(&format!("{:.12}", 1.0 / f64::from(UNITS_PER_EM)));
        let zero = [139];
        for part in [&scale[..], &zero, &zero, &scale, &zero, &zero] {
            dict.extend_from_slice(part);
        }
        dict.extend_from_slice(&[12, 7]);
        push_offset(&mut dict, charset_at);
        dict.push(15);
        push_offset(&mut dict, charstrings_at);
        dict.push(17);
        push_offset(&mut dict, private.len());
        push_offset(&mut dict, private_at);
        dict.push(18);
        index(&[dict])
    };
    // Offsets always take five bytes, so the dict is as long with placeholders as with real ones.
    let charset_at = header.len()
        + names.len()
        + top_dict(0, 0, 0).len()
        + strings.len()
        + global_subroutines.len();
    let charstrings_at = charset_at + charset.len();
    let private_at = charstrings_at + charstrings.len();
    [
        &header,
        &names[..],
        &top_dict(charset_at, charstrings_at, private_at),
        &strings,
        &global_subroutines,
        &charset,
        &charstrings,
        &private,
    ]
    .concat()
}

/// PostScript fills with the ink on the left of the path, which is how contours are traced.
fn charstring(width: Option<i16>, contours: &[Contour], unit: i16) -> Vec<u8> {
    const RMOVETO: u8 = 21;
    const HLINETO: u8 = 6;
    const VLINETO: u8 = 7;
    const ENDCHAR: u8 = 14;

    let mut out = Vec::new();
    // The width goes in front of whatever operator comes first.
    if let Some(width) = width {
        push_number(&mut out, width);
    }
    let mut pen = (0, 0);
    for contour in contours {
        let start = contour[0];
        push_number(&mut out, (start.0 - pen.0) * unit);
        push_number(&mut out, (start.1 - pen.1) * unit);
        out.push(RMOVETO);
        // Edges alternate between horizontal and vertical, and so do these operators' operands.
        // An even number per operator keeps every chunk starting in the same direction. The last
        // edge is left to the implicit close.
        let operator = if contour[1].1 == start.1 {
            HLINETO
        } else {
            VLINETO
        };
        let lengths: Vec<_> = contour
            .windows(2)
            .map(|edge| (edge[1].0 - edge[0].0 + edge[1].1 - edge[0].1) * unit)
            .collect();
        for chunk in lengths.chunks(MAX_STACK) {
            for &length in chunk {
                push_number(&mut out, length);
            }
            out.push(operator);
        }
        pen = contour[contour.len() - 1];
    }
    out.push(ENDCHAR);
    out
}

/// The integer encoding that dicts and charstrings share.
fn push_number(out: &mut Vec<u8>, value: i16) {
    match value {
        -107..=107 => out.push((value + 139) as u8),
        108..=1131 => {
            let [high, low] = (value - 108).to_be_bytes();
            out.extend_from_slice(&[high + 247, low]);
        }
        -1131..=-108 => {
            let [high, low] = (-value - 108).to_be_bytes();
            out.extend_from_slice(&[high + 251, low]);
        }
        _ => {
            out.push(28);
            out.extend_from_slice(&value.to_be_bytes());
        }
    }
}

fn push_offset(dict: &mut Vec<u8>, value: usize) {
    dict.push(29);
    dict.extend_from_slice(&(value as u32).to_be_bytes());
}

/// A decimal number as a dict operand: one nibble per character.
fn real(decimal: &str) -> Vec<u8> {
    let mut nibbles: Vec<u8> = decimal
        .bytes()
        .map(|c| if c == b'.' { 0xA } else { c - b'0' })
        .collect();
    nibbles.push(0xF);
    if nibbles.len() % 2 == 1 {
        nibbles.push(0xF);
    }
    let bytes = nibbles.chunks(2).map(|pair| pair[0] << 4 | pair[1]);
    std::iter::once(30).chain(bytes).collect()
}

fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = (items.len() as u16).to_be_bytes().to_vec();
    if items.is_empty() {
        return out;
    }
    // Offsets count from the byte before the data.
    let end = 1 + items.iter().map(Vec::len).sum::<usize>() as u32;
    let offset_size = 4 - end.leading_zeros() as usize / 8;
    out.push(offset_size as u8);
    let mut offset = 1u32;
    for length in std::iter::once(0).chain(items.iter().map(Vec::len)) {
        offset += length as u32;
        out.extend_from_slice(&offset.to_be_bytes()[4 - offset_size..]);
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}
