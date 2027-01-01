//! Assembles minimal sfnt files by hand, following the OpenType, CFF and WOFF2 specs.

mod common;

use common::{assert_blames, assert_mentions, expected, glyph};
use cozette_core::{Font, Glyph, GlyphMap, font::Weight};
use cozette_verify::{Problem, verify_otb, verify_otf, verify_ttc, verify_ttf, verify_woff2};

const PIXEL: i16 = 128;
const EM: u16 = 1664;

type Tables = Vec<([u8; 4], Vec<u8>)>;
type Verify = fn(&[u8], &Font) -> Vec<Problem>;

fn glyphs() -> GlyphMap {
    [
        (0x20, glyph(6, &[])),
        (
            0x41,
            glyph(6, &[(0, 1), (2, 1), (4, 1), (1, 0), (2, 0), (3, 0)]),
        ),
        (0x191, glyph(6, &[(5, -2), (-1, -3)])),
        (0x1F600, glyph(12, &[(0, 9), (11, 9)])),
    ]
    .into()
}

macro_rules! be {
    ($out:expr, $($value:expr),+ $(,)?) => {{ $($out.extend($value.to_be_bytes());)+ }};
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes.chunks(4).fold(0, |sum, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

fn sfnt(version: u32, tables: &Tables) -> Vec<u8> {
    let mut out = Vec::new();
    be!(out, version, tables.len() as u16, 0u16, 0u16, 0u16);
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in tables {
        out.extend(tag);
        be!(out, checksum(data), offset as u32, data.len() as u32);
        offset += data.len().next_multiple_of(4);
    }
    let mut head = 0;
    for (tag, data) in tables {
        if tag == b"head" {
            head = out.len();
        }
        out.extend(data);
        pad(&mut out);
    }
    let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
    out[head + 8..head + 12].copy_from_slice(&adjustment.to_be_bytes());
    out
}

/// Stores tables without compression or transforms.
fn woff2(flavour: u32, tables: &Tables) -> Vec<u8> {
    let (mut directory, mut data) = (Vec::new(), Vec::new());
    // glyf and loca have to be neighbours.
    let mut tables: Vec<_> = tables.iter().collect();
    tables.sort_by_key(|(tag, _)| (tag == b"loca", tag == b"glyf"));
    tables.sort_by_key(|(tag, _)| tag != b"glyf" && tag != b"loca");
    for (tag, table) in &tables {
        let null_transform = if tag == b"glyf" || tag == b"loca" {
            3
        } else {
            0
        };
        directory.push(null_transform << 6 | 63);
        directory.extend(tag);
        let length = table.len();
        if length >= 128 {
            assert!(length < 128 * 128);
            directory.push(0x80 | (length >> 7) as u8);
        }
        directory.push(length as u8 & 0x7F);
        data.extend(table);
    }
    // One uncompressed brotli meta-block, then an empty last one.
    let block = (data.len() as u32 - 1) << 4 | 1 << 20;
    let mut stream = block.to_le_bytes()[..3].to_vec();
    stream.extend(&data);
    stream.push(3);

    let mut out = b"wOF2".to_vec();
    let compressed = stream.len();
    let total = (48 + directory.len() + compressed).next_multiple_of(4);
    be!(out, flavour, total as u32, tables.len() as u16, 0u16);
    be!(
        out,
        sfnt(flavour, &tables.iter().map(|&t| t.clone()).collect()).len() as u32
    );
    be!(out, compressed as u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    out.extend(directory);
    out.extend(stream);
    pad(&mut out);
    out
}

fn cmap(glyphs: &GlyphMap) -> Vec<u8> {
    // Glyph 0 is .notdef, so glyph IDs count from 1.
    let ids: Vec<_> = glyphs.keys().zip(1u16..).collect();
    let bmp: Vec<_> = ids.iter().filter(|(c, _)| **c < 0x10000).collect();
    let segments = bmp.len() as u16 + 1;
    let mut four = Vec::new();
    be!(
        four,
        4u16,
        16 + segments * 8,
        0u16,
        segments * 2,
        0u16,
        0u16,
        0u16
    );
    bmp.iter().for_each(|(c, _)| be!(four, **c as u16));
    be!(four, 0xFFFFu16, 0u16);
    bmp.iter().for_each(|(c, _)| be!(four, **c as u16));
    be!(four, 0xFFFFu16);
    bmp.iter()
        .for_each(|(c, id)| be!(four, id.wrapping_sub(**c as u16)));
    be!(four, 1u16);
    (0..segments).for_each(|_| be!(four, 0u16));

    let mut out = Vec::new();
    be!(
        out,
        0u16,
        2u16,
        3u16,
        1u16,
        20u32,
        3u16,
        10u16,
        20 + four.len() as u32
    );
    out.extend(four);
    let count = ids.len() as u32;
    be!(out, 12u16, 0u16, 16 + count * 12, 0u32, count);
    for (&codepoint, id) in ids {
        be!(out, codepoint, codepoint, u32::from(id));
    }
    out
}

fn name(bold: bool) -> Vec<u8> {
    let style = if bold { "Bold" } else { "Regular" };
    let postscript = format!("Cozette-{style}");
    let texts = [
        (1u16, "Cozette"),
        (2, style),
        (4, &postscript),
        (6, &postscript),
    ];
    let (mut out, mut strings) = (Vec::new(), Vec::new());
    be!(out, 0u16, 4u16, 6u16 + 4 * 12);
    for (id, text) in texts {
        let length = text.len() as u16 * 2;
        be!(out, 3u16, 1u16, 0x409u16, id, length, strings.len() as u16);
        text.encode_utf16().for_each(|unit| be!(strings, unit));
    }
    out.extend(strings);
    out
}

/// The left side bearing, in units.
fn bearing(glyph: &Glyph) -> i16 {
    i16::from(glyph.left()) * PIXEL
}

/// Everything but the glyphs themselves. Glyph 0 is blank.
fn common_tables(glyphs: &GlyphMap, bold: bool) -> Tables {
    let count = glyphs.len() as u16 + 1;
    let mut head = Vec::new();
    be!(
        head,
        0x10000u32,
        0u32,
        0u32,
        0x5F0F_3CF5u32,
        0u16,
        EM,
        3_700_000_000u64, // created in 2021
        3_800_000_000u64  // modified in 2024
    );
    be!(
        head,
        0u16,
        0u16,
        0u16,
        0u16,
        u16::from(bold),
        6u16,
        2u16,
        1u16,
        0u16
    );
    let mut hhea = Vec::new();
    be!(hhea, 0x10000u32, 10 * PIXEL, -3 * PIXEL, 0u16);
    hhea.extend([0; 24]);
    be!(hhea, count);
    let mut maxp = Vec::new();
    be!(maxp, 0x5000u32, count);
    let mut hmtx = Vec::new();
    be!(hmtx, 6 * PIXEL, 0i16);
    for glyph in glyphs.values() {
        be!(hmtx, i16::from(glyph.advance()) * PIXEL, bearing(glyph));
    }
    let mut os2 = vec![0; 96];
    os2[1] = 4;
    let (weight, selection) = if bold {
        (700u16, 1u16 << 5)
    } else {
        (400, 1 << 6)
    };
    os2[4..6].copy_from_slice(&weight.to_be_bytes());
    os2[62..64].copy_from_slice(&selection.to_be_bytes());
    for (at, value) in [(2, 6), (68, 10), (70, -3), (74, 10), (76, 3)] {
        os2[at..at + 2].copy_from_slice(&i16::to_be_bytes(value * PIXEL));
    }
    let mut post = vec![0; 32];
    post[1] = 3;
    post[15] = 1;
    vec![
        (*b"OS/2", os2),
        (*b"cmap", cmap(glyphs)),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"maxp", maxp),
        (*b"name", name(bold)),
        (*b"post", post),
    ]
}

fn with(mut tables: Tables, extra: Tables) -> Tables {
    tables.extend(extra);
    tables.sort();
    tables
}

/// One square contour per pixel.
fn squares(glyph: &Glyph) -> Vec<[(i16, i16); 4]> {
    glyph
        .pixels()
        .map(|(x, y)| {
            let (x, y) = (x as i16 * PIXEL, y as i16 * PIXEL);
            [
                (x, y),
                (x, y + PIXEL),
                (x + PIXEL, y + PIXEL),
                (x + PIXEL, y),
            ]
        })
        .collect()
}

fn truetype_tables(glyphs: &GlyphMap, bold: bool) -> Tables {
    let (mut glyf, mut loca) = (Vec::new(), Vec::new());
    be!(loca, 0u32, 0u32);
    for glyph in glyphs.values() {
        let squares = squares(glyph);
        if !squares.is_empty() {
            let points = squares.as_flattened();
            let range =
                |values: Vec<i16>| (*values.iter().min().unwrap(), *values.iter().max().unwrap());
            let (left, right) = range(points.iter().map(|p| p.0).collect());
            let (bottom, top) = range(points.iter().map(|p| p.1).collect());
            be!(glyf, squares.len() as i16, left, bottom, right, top);
            (0..squares.len() as u16).for_each(|i| be!(glyf, i * 4 + 3));
            be!(glyf, 0u16);
            // On-curve points with two-byte deltas.
            glyf.extend(std::iter::repeat_n(1u8, points.len()));
            for axis in [|p: &(i16, i16)| p.0, |p: &(i16, i16)| p.1] {
                let mut last = 0;
                for value in points.iter().map(axis) {
                    be!(glyf, value - last);
                    last = value;
                }
            }
            pad(&mut glyf);
        }
        be!(loca, glyf.len() as u32);
    }
    with(
        common_tables(glyphs, bold),
        vec![(*b"glyf", glyf), (*b"loca", loca)],
    )
}

fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    be!(out, items.len() as u16);
    if !items.is_empty() {
        out.push(2);
        let mut offset = 1u16;
        be!(out, offset);
        for item in items {
            offset += item.len() as u16;
            be!(out, offset);
        }
        out.extend(items.concat());
    }
    out
}

fn cff(glyphs: &GlyphMap, matrix: bool, fudge: i16) -> Vec<u8> {
    let number = |out: &mut Vec<u8>, value: i16| {
        out.push(28);
        be!(out, value);
    };
    let mut charstrings = vec![vec![14]];
    for glyph in glyphs.values() {
        let mut code = Vec::new();
        // The width goes in front of the first operator's arguments.
        number(&mut code, i16::from(glyph.advance()) * PIXEL);
        let mut last = (0, 0);
        for (x, y) in squares(glyph).iter().map(|square| square[0]) {
            number(&mut code, x - last.0);
            number(&mut code, y - last.1);
            code.push(21); // rmoveto
            number(&mut code, PIXEL);
            number(&mut code, PIXEL - fudge);
            number(&mut code, -PIXEL);
            code.push(7); // vlineto, alternating
            last = (x + PIXEL - fudge, y);
        }
        code.push(14); // endchar
        charstrings.push(code);
    }
    let charstrings = index(&charstrings);
    let mut charset = vec![0];
    (1..=glyphs.len() as u16).for_each(|sid| be!(charset, sid));

    let top = |charset: i32, charstrings: i32, private: i32| {
        let mut dict = Vec::new();
        if matrix {
            for part in 0..6 {
                if part % 3 == 0 {
                    // 1 / 1664, as packed decimal digits.
                    dict.extend([30, 0xA0, 0x00, 0x60, 0x09, 0x61, 0x53, 0x8F]);
                } else {
                    dict.push(139);
                }
            }
            dict.extend([12, 7]);
        }
        for (values, operator) in [
            (vec![charset], 15),
            (vec![charstrings], 17),
            (vec![0, private], 18),
        ] {
            for value in values {
                dict.push(29);
                be!(dict, value);
            }
            dict.push(operator);
        }
        dict
    };
    let assemble = |dict| {
        let mut out = vec![1, 0, 4, 2];
        out.extend(index(&[b"Cozette-Regular".to_vec()]));
        out.extend(index(&[dict]));
        out.extend(index(&[]));
        out.extend(index(&[]));
        out
    };
    let start = assemble(top(0, 0, 0)).len();
    let charstrings_at = start + charset.len();
    let end = charstrings_at + charstrings.len();
    let mut out = assemble(top(start as i32, charstrings_at as i32, end as i32));
    out.extend(charset);
    out.extend(charstrings);
    out
}

fn cff_tables(glyphs: &GlyphMap) -> Tables {
    with(
        common_tables(glyphs, false),
        vec![(*b"CFF ", cff(glyphs, true, 0))],
    )
}

fn strike_tables(glyphs: &GlyphMap) -> Tables {
    let mut ebdt = Vec::new();
    be!(ebdt, 0x20000u32);
    let mut offsets = Vec::new();
    for glyph in glyphs.values() {
        offsets.push(ebdt.len() as u32 - 4);
        if glyph.is_blank() {
            // Left without data, which is one of the two ways to store a blank glyph.
            continue;
        }
        let (width, height) = (glyph.width(), glyph.height() as u8);
        ebdt.extend([height, width, glyph.left() as u8, (glyph.top() + 1) as u8]);
        ebdt.push(glyph.advance());
        for row in glyph.rows() {
            ebdt.extend(&row.to_be_bytes()[..usize::from(width).div_ceil(8)]);
        }
    }
    offsets.push(ebdt.len() as u32 - 4);

    let last = glyphs.len() as u16;
    let mut subtable = Vec::new();
    be!(subtable, 1u16, 1u16, 4u32);
    offsets.iter().for_each(|offset| be!(subtable, *offset));
    let mut eblc = Vec::new();
    be!(
        eblc,
        0x20000u32,
        1u32,
        56u32,
        8 + subtable.len() as u32,
        1u32,
        0u32
    );
    for _ in 0..2 {
        eblc.extend([10, -3i8 as u8, 12]);
        eblc.extend([0; 9]);
    }
    be!(eblc, 1u16, last);
    eblc.extend([13, 13, 1, 1]);
    be!(eblc, 1u16, last, 8u32);
    eblc.extend(subtable);
    with(
        common_tables(glyphs, false),
        vec![(*b"EBDT", ebdt), (*b"EBLC", eblc)],
    )
}

fn ttf(tables: &Tables) -> Vec<u8> {
    sfnt(0x10000, tables)
}

fn otf(tables: &Tables) -> Vec<u8> {
    sfnt(0x4F54_544F, tables)
}

/// Fonts one after the other, with nothing shared.
fn ttc(fonts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    be!(out, 0x10000u32, fonts.len() as u32);
    let mut start = out.len() + 4 * fonts.len();
    for font in fonts {
        be!(out, start as u32);
        start += font.len();
    }
    for font in fonts {
        let start = out.len() as u32;
        out.extend(font);
        let count = usize::from(font[5]);
        for record in out[start as usize + 12..].chunks_mut(16).take(count) {
            let offset = u32::from_be_bytes(*record[8..].first_chunk().unwrap());
            record[8..12].copy_from_slice(&(start + offset).to_be_bytes());
        }
    }
    out
}

fn table<'a>(tables: &'a mut Tables, tag: &[u8; 4]) -> &'a mut Vec<u8> {
    &mut tables.iter_mut().find(|(t, _)| t == tag).unwrap().1
}

/// The mistakes that every format has to show, as edits of the glyphs that get written.
fn mistakes(good: &GlyphMap, codepoint: u32) -> Vec<(&'static str, u32, GlyphMap)> {
    let original = &good[&codepoint];
    let with = |glyph| {
        let mut glyphs = good.clone();
        glyphs.insert(codepoint, glyph);
        glyphs
    };
    let mut pixels: Vec<_> = original.pixels().collect();
    let last = pixels.pop().unwrap();
    let lost = glyph(original.advance(), &pixels);
    pixels.extend([last, (last.0 + 1, last.1)]);
    let gained = glyph(original.advance(), &pixels);
    pixels.pop();
    let wide = glyph(original.advance() + 1, &pixels);
    let mut missing = good.clone();
    missing.remove(&codepoint);
    let mut extra = good.clone();
    extra.insert(codepoint + 1, original.clone());
    vec![
        ("lost pixel", codepoint, with(lost)),
        ("gained pixel", codepoint, with(gained)),
        ("wrong advance", codepoint, with(wide)),
        ("missing glyph", codepoint, missing),
        ("extra glyph", codepoint + 1, extra),
    ]
}

#[track_caller]
fn check_format(build: impl Fn(&GlyphMap) -> Vec<u8>, verify: Verify) {
    let expected = expected(glyphs());
    assert_eq!(verify(&build(&expected.glyphs), &expected), []);
    for codepoint in [0x41, 0x191, 0x1F600] {
        for (what, blamed, glyphs) in mistakes(&expected.glyphs, codepoint) {
            assert_blames(&verify(&build(&glyphs), &expected), blamed, what);
        }
    }
}

#[test]
fn ttf_glyphs_are_checked() {
    check_format(|glyphs| ttf(&truetype_tables(glyphs, false)), verify_ttf);
}

#[test]
fn every_font_in_a_collection_is_checked() {
    let regular = expected(glyphs());
    let bold = Font {
        weight: Weight::Bold,
        ..regular.clone()
    };
    let good = [false, true].map(|bold| ttf(&truetype_tables(&regular.glyphs, bold)));
    let wanted = [regular.clone(), bold.clone()];
    assert_eq!(verify_ttc(&ttc(&good), &wanted), []);
    for index in [0, 1] {
        for (what, blamed, glyphs) in mistakes(&regular.glyphs, 0x41) {
            let mut fonts = good.clone();
            fonts[index] = ttf(&truetype_tables(&glyphs, index == 1));
            let problems = verify_ttc(&ttc(&fonts), &wanted);
            assert_blames(&problems, blamed, what);
            assert_mentions(&problems, &format!("font {index}: "));
        }
    }
    assert_mentions(&verify_ttc(&ttc(&good), &[bold, regular]), "weight class");
    assert_mentions(&verify_ttc(&ttc(&good[..1]), &wanted), "number of fonts");
    assert_mentions(&verify_ttc(&good[0], &wanted), "number of fonts");
    let mixed = ttc(&[good[0].clone(), otf(&cff_tables(&glyphs()))]);
    assert_mentions(&verify_ttc(&mixed, &wanted), "font 1: sfnt version");
}

#[test]
fn otf_glyphs_are_checked() {
    check_format(|glyphs| otf(&cff_tables(glyphs)), verify_otf);
}

#[test]
fn woff2_glyphs_are_checked() {
    check_format(
        |glyphs| woff2(0x10000, &truetype_tables(glyphs, false)),
        verify_woff2,
    );
    check_format(
        |glyphs| woff2(0x4F54_544F, &cff_tables(glyphs)),
        verify_woff2,
    );
}

#[test]
fn otb_glyphs_are_checked() {
    check_format(|glyphs| ttf(&strike_tables(glyphs)), verify_otb);
}

#[test]
fn metrics_are_checked_everywhere_they_are() {
    let expected = expected(glyphs());
    for (tag, at, about) in [
        (b"hhea", 5, "hhea ascender"),
        (b"hhea", 7, "hhea descender"),
        (b"hhea", 9, "hhea line gap"),
        (b"OS/2", 3, "average width"),
        (b"OS/2", 69, "typo ascender"),
        (b"OS/2", 71, "typo descender"),
        (b"OS/2", 73, "typo line gap"),
        (b"OS/2", 75, "Windows ascent"),
        (b"OS/2", 77, "Windows descent"),
        (b"post", 15, "fixed pitch"),
    ] {
        let mut tables = truetype_tables(&expected.glyphs, false);
        table(&mut tables, tag)[at] ^= 1;
        let problems = verify_ttf(&ttf(&tables), &expected);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_mentions(&problems, about);
    }
}

#[test]
fn a_woff2_header_has_to_leave_room_for_the_font() {
    let expected = expected(glyphs());
    let mut bytes = woff2(0x10000, &truetype_tables(&expected.glyphs, false));
    bytes[16..20].copy_from_slice(&100u32.to_be_bytes());
    assert_mentions(&verify_woff2(&bytes, &expected), "WOFF2 header");
}

#[test]
fn weight_must_match_everywhere() {
    let regular = expected(glyphs());
    let bold = Font {
        weight: Weight::Bold,
        ..regular.clone()
    };
    let bytes = ttf(&truetype_tables(&bold.glyphs, true));
    assert_eq!(verify_ttf(&bytes, &bold), []);
    let problems = verify_ttf(&bytes, &regular);
    for about in [
        "name 2",
        "name 6",
        "weight class",
        "fsSelection",
        "macStyle",
    ] {
        assert_mentions(&problems, about);
    }
    let other = Font {
        family: "CozetteVector".into(),
        ..bold
    };
    assert_mentions(&verify_ttf(&bytes, &other), "name 1");
}

#[test]
fn flavours_are_not_interchangeable() {
    let expected = expected(glyphs());
    let bytes = ttf(&truetype_tables(&expected.glyphs, false));
    assert_mentions(&verify_otf(&bytes, &expected), "sfnt version");
}

#[test]
fn corrupt_tables_are_noticed() {
    let expected = expected(glyphs());
    let mut bytes = ttf(&truetype_tables(&expected.glyphs, false));
    let length = bytes.len();
    bytes[length - 4] ^= 1;
    let problems = verify_ttf(&bytes, &expected);
    assert_mentions(&problems, "table post has the wrong checksum");
    assert_mentions(&problems, "checksum adjustment");
}

#[test]
fn a_side_bearing_that_would_shift_the_glyph_is_noticed() {
    let expected = expected(glyphs());
    let mut tables = truetype_tables(&expected.glyphs, false);
    // The third entry is U+0041, whose bearing should be 0.
    table(&mut tables, b"hmtx")[2 * 4 + 3] = 128;
    assert_blames(&verify_ttf(&ttf(&tables), &expected), 0x41, "side bearing");
}

#[test]
fn pixels_must_be_covered_completely() {
    let expected = expected(glyphs());
    let mut tables = cff_tables(&expected.glyphs);
    // Squares that are a little too narrow still cover every pixel centre.
    *table(&mut tables, b"CFF ") = cff(&expected.glyphs, true, 8);
    let problems = verify_otf(&otf(&tables), &expected);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert_mentions(&problems, "off the pixel grid");
}

#[test]
fn cff_must_agree_with_the_em() {
    let expected = expected(glyphs());
    let mut tables = cff_tables(&expected.glyphs);
    *table(&mut tables, b"CFF ") = cff(&expected.glyphs, false, 0);
    assert_mentions(&verify_otf(&otf(&tables), &expected), "units per em");
}

#[test]
fn cmap_subtables_must_agree() {
    let expected = expected(glyphs());
    let mut tables = truetype_tables(&expected.glyphs, false);
    // The delta of the format 4 segment for U+0041, after the end codes, a pad word and the start codes.
    let segments = 4;
    table(&mut tables, b"cmap")[20 + 14 + segments * 4 + 2 + 2 + 1] ^= 1;
    assert_blames(&verify_ttf(&ttf(&tables), &expected), 0x41, "cmap conflict");
}

#[test]
fn strike_advances_are_checked_apart_from_hmtx() {
    let expected = expected(glyphs());
    let good = strike_tables(&expected.glyphs);

    // U+0041 is the first bitmap, and its advance is the fifth byte.
    let mut tables = good.clone();
    table(&mut tables, b"EBDT")[4 + 4] = 7;
    assert_blames(
        &verify_otb(&ttf(&tables), &expected),
        0x41,
        "strike advance",
    );

    let mut tables = good.clone();
    table(&mut tables, b"hmtx")[2 * 4] = 7;
    assert_blames(&verify_otb(&ttf(&tables), &expected), 0x41, "hmtx advance");

    let mut tables = good;
    table(&mut tables, b"EBLC")[8 + 44] = 14;
    assert_mentions(&verify_otb(&ttf(&tables), &expected), "strike size");
}

#[test]
fn overhang_in_the_line_metrics_would_shrink_terminal_cells() {
    let expected = expected(glyphs());
    let mut tables = strike_tables(&expected.glyphs);
    // The smallest left bearing, after the ascender, the width and the caret.
    table(&mut tables, b"EBLC")[8 + 16 + 6] = -5i8 as u8;
    assert_mentions(&verify_otb(&ttf(&tables), &expected), "widest advance");
}

#[test]
fn placeholder_dates_are_noticed() {
    let expected = expected(glyphs());
    let mut tables = truetype_tables(&expected.glyphs, false);
    table(&mut tables, b"head")[20..28].fill(0);
    assert_mentions(
        &verify_ttf(&ttf(&tables), &expected),
        "created and modified",
    );
}

#[test]
fn garbage_is_a_problem_and_not_a_panic() {
    let expected = expected(glyphs());
    let good = [
        ttf(&truetype_tables(&expected.glyphs, false)),
        otf(&cff_tables(&expected.glyphs)),
        woff2(0x10000, &truetype_tables(&expected.glyphs, false)),
        ttf(&strike_tables(&expected.glyphs)),
    ];
    let verifiers: [Verify; 4] = [verify_ttf, verify_otf, verify_woff2, verify_otb];
    for (bytes, verify) in good.iter().zip(verifiers) {
        for length in 0..bytes.len() / 4 {
            assert!(!verify(&bytes[..length * 4], &expected).is_empty());
        }
    }
}
