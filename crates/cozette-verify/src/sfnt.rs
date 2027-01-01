use std::collections::BTreeMap;

use cozette_core::{
    Font, Glyph,
    font::{ASCENT, CELL_WIDTH, DESCENT},
};
use ttf_parser::{
    CFFError, Face, GlyphId, PlatformId, RasterImageFormat, Tag, cmap::Format, fonts_in_collection,
    name_id,
};

use crate::{
    Problem, Report,
    ligature::check_ligatures,
    outline::Outline,
    strike::{Strike, u16_at, u32_at},
};

const TRUETYPE: u32 = 0x0001_0000;
const OPENTYPE_CFF: u32 = u32::from_be_bytes(*b"OTTO");

/// Checks a TrueType-flavoured vector font.
pub fn verify_ttf(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    check_flavour(bytes, TRUETYPE, &mut report);
    check_vector(bytes, 0, expected, &mut report);
    report.problems
}

/// Checks several TrueType-flavoured vector fonts in one file, in the order of `expected`.
pub fn verify_ttc(bytes: &[u8], expected: &[Font]) -> Vec<Problem> {
    let mut report = Report::default();
    let count = fonts_in_collection(bytes);
    report.check("number of fonts", count, Some(expected.len() as u32));
    for (index, expected) in (0..count.unwrap_or(0)).zip(expected) {
        let mut own = Report::default();
        // The offsets of the fonts come after the tag, the version and the count.
        let start = u32_at(bytes, 12 + 4 * index as usize).unwrap_or(u32::MAX) as usize;
        check_flavour(bytes.get(start..).unwrap_or(&[]), TRUETYPE, &mut own);
        check_vector(bytes, index, expected, &mut own);
        report
            .problems
            .extend(own.problems.into_iter().map(|p| Problem {
                message: format!("font {index}: {}", p.message),
                ..p
            }));
    }
    report.problems
}

/// Checks a CFF-flavoured vector font.
pub fn verify_otf(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    check_flavour(bytes, OPENTYPE_CFF, &mut report);
    check_vector(bytes, 0, expected, &mut report);
    report.problems
}

/// Checks a compressed vector font of either flavour.
pub fn verify_woff2(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    match wuff::decompress_woff2(bytes) {
        Ok(sfnt) => {
            // Some decoders stop when a font turns out bigger than its header says.
            if u32_at(bytes, 16).is_none_or(|size| (size as usize) < sfnt.len()) {
                report.file("the size in the WOFF2 header is too small");
            }
            check_vector(&sfnt, 0, expected, &mut report);
        }
        // The decoder's errors carry no detail.
        Err(_) => report.file("not a readable WOFF2"),
    }
    report.problems
}

/// Checks a bitmap-only OpenType font.
pub fn verify_otb(bytes: &[u8], expected: &Font) -> Vec<Problem> {
    let mut report = Report::default();
    if let Some(face) = open(bytes, 0, expected, &mut report) {
        check_strike(&face, expected, &mut report);
    }
    report.problems
}

fn check_flavour(bytes: &[u8], expected: u32, report: &mut Report) {
    if u32_at(bytes, 0) != Some(expected) {
        report.file(format!("sfnt version isn't {expected:#010x}"));
    }
}

/// Does the checks that all sfnt fonts share.
fn open<'a>(bytes: &'a [u8], index: u32, expected: &Font, report: &mut Report) -> Option<Face<'a>> {
    let face = match Face::parse(bytes, index) {
        Ok(face) => face,
        Err(error) => {
            report.file(format!("not a readable font: {error}"));
            return None;
        }
    };
    check_directory(&face, report);
    check_dates(&face, report);
    check_names(&face, expected, report);
    check_style(&face, expected.is_bold(), report);
    check_metrics(&face, report);
    Some(face)
}

/// Reads the line height and cell width everywhere a system could take them from.
fn check_metrics(face: &Face, report: &mut Report) {
    let height = u16::from(ASCENT + DESCENT);
    let em = face.units_per_em();
    if !em.is_multiple_of(height) {
        report.file(format!(
            "{em} units per em don't divide into {height} pixels"
        ));
        return;
    }
    let units = |pixels: u8| i32::from(em / height) * i32::from(pixels);
    let (ascent, descent) = (units(ASCENT), units(DESCENT));
    for (tag, name, at, expected) in [
        (b"hhea", "hhea ascender", 4, ascent),
        (b"hhea", "hhea descender", 6, -descent),
        (b"hhea", "hhea line gap", 8, 0),
        (b"OS/2", "average width", 2, units(CELL_WIDTH)),
        (b"OS/2", "typo ascender", 68, ascent),
        (b"OS/2", "typo descender", 70, -descent),
        (b"OS/2", "typo line gap", 72, 0),
        (b"OS/2", "Windows ascent", 74, ascent),
        (b"OS/2", "Windows descent", 76, descent),
    ] {
        let table = face.raw_face().table(Tag::from_bytes(tag));
        let actual = table.and_then(|table| u16_at(table, at));
        report.check(
            name,
            actual.map(|value| value.cast_signed().into()),
            Some(expected),
        );
    }
    let post = face.raw_face().table(Tag::from_bytes(b"post"));
    let fixed_pitch = post.and_then(|post| u32_at(post, 12));
    report.check("fixed pitch", fixed_pitch.map(|flag| flag != 0), Some(true));
}

/// `ttf-parser` doesn't look at checksums or table order, but operating systems do.
fn check_directory(face: &Face, report: &mut Report) {
    let raw = face.raw_face();
    let mut previous = None;
    for record in raw.table_records {
        let tag = record.tag;
        if previous.is_some_and(|previous| previous >= tag) {
            report.file(format!("table {tag} is out of order"));
        }
        previous = Some(tag);
        if record.offset % 4 != 0 {
            report.file(format!("table {tag} isn't aligned to 4 bytes"));
        }
        let Some(table) = raw.table(tag) else {
            report.file(format!("table {tag} is outside the file"));
            continue;
        };
        let mut sum = checksum(table);
        if tag == Tag::from_bytes(b"head") {
            sum = sum.wrapping_sub(u32_at(table, 8).unwrap_or_default());
        }
        if sum != record.check_sum {
            report.file(format!("table {tag} has the wrong checksum"));
        }
    }
    // Summing the file with the adjustment in place has to give the magic number. Collections
    // can't do that for every font, so there it means nothing.
    if fonts_in_collection(raw.data).is_none() && checksum(raw.data) != 0xB1B0_AFBA {
        report.file("the file has the wrong checksum adjustment");
    }
}

/// Placeholder dates like 1970 show up in font managers.
fn check_dates(face: &Face, report: &mut Report) {
    // 2020, the year Cozette was made, in seconds since 1904.
    const EARLIEST: u64 = 3_660_681_600;

    let head = face.raw_face().table(Tag::from_bytes(b"head"));
    let date = |at| {
        let field = head?.get(at..)?.first_chunk()?;
        Some(u64::from_be_bytes(*field))
    };
    let (created, modified) = (date(20), date(28));
    if created < Some(EARLIEST) || modified < created {
        report.file(format!(
            "created and modified are {created:?} and {modified:?} seconds after 1904, which can't be right"
        ));
    }
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0, |sum, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

fn check_names(face: &Face, expected: &Font, report: &mut Report) {
    let style = if expected.is_bold() {
        "Bold"
    } else {
        "Regular"
    };
    let mut on_windows = [false; 7];
    for name in face.names() {
        let (id, Some(text)) = (name.name_id, name.to_string()) else {
            continue;
        };
        if name.platform_id == PlatformId::Windows
            && let Some(seen) = on_windows.get_mut(usize::from(id))
        {
            *seen = true;
        }
        if text.trim() != text {
            report.file(format!("name {id} starts or ends with blank space"));
        }
        match id {
            name_id::FAMILY | name_id::TYPOGRAPHIC_FAMILY => {
                report.check(&format!("name {id}"), text.as_str(), &expected.family);
            }
            name_id::SUBFAMILY | name_id::TYPOGRAPHIC_SUBFAMILY => {
                report.check(&format!("name {id}"), text.as_str(), style);
            }
            name_id::FULL_NAME | name_id::POST_SCRIPT_NAME
                if !text.starts_with(&expected.family)
                    || text.contains("Bold") != expected.is_bold() =>
            {
                report.file(format!(
                    "name {id} is {text:?}, which doesn't fit {:?} {style}",
                    expected.family
                ));
            }
            _ => {}
        }
    }
    for id in [
        name_id::FAMILY,
        name_id::SUBFAMILY,
        name_id::FULL_NAME,
        name_id::POST_SCRIPT_NAME,
    ] {
        if !on_windows[usize::from(id)] {
            report.file(format!("there is no Windows name {id}"));
        }
    }
}

/// Reads the flags directly, since `ttf-parser` derives "regular" from the absence of others.
fn check_style(face: &Face, bold: bool, report: &mut Report) {
    let table = |tag| face.raw_face().table(Tag::from_bytes(tag)).unwrap_or(&[]);
    let (os2, head) = (table(b"OS/2"), table(b"head"));
    let weight = if bold { 700 } else { 400 };
    report.check("weight class", u16_at(os2, 4), Some(weight));

    const ITALIC: u16 = 1 << 0;
    const BOLD: u16 = 1 << 5;
    const REGULAR: u16 = 1 << 6;
    let style = if bold { BOLD } else { REGULAR };
    report.check(
        "fsSelection style",
        u16_at(os2, 62).map(|flags| flags & (ITALIC | BOLD | REGULAR)),
        Some(style),
    );
    report.check(
        "macStyle",
        u16_at(head, 44).map(|flags| flags & 0b11),
        Some(bold.into()),
    );
}

/// Collects the character map, making sure that it's the same whichever subtable is used.
fn mapping(face: &Face, report: &mut Report) -> BTreeMap<u32, GlyphId> {
    let mut union = BTreeMap::new();
    let mut subtables = Vec::new();
    let mut windows_limit = None;
    for subtable in face.tables().cmap.iter().flat_map(|cmap| cmap.subtables) {
        if !subtable.is_unicode() || matches!(subtable.format, Format::UnicodeVariationSequences(_))
        {
            continue;
        }
        let limit = match (subtable.platform_id, subtable.encoding_id) {
            (PlatformId::Windows, 10) | (PlatformId::Unicode, 4 | 6) => 0x10FFFF,
            _ => 0xFFFF,
        };
        if subtable.platform_id == PlatformId::Windows {
            windows_limit = windows_limit.max(Some(limit));
        }
        let mut glyphs = BTreeMap::new();
        subtable.codepoints(|codepoint| {
            // Glyph 0 is what missing characters map to.
            if let Some(glyph) = subtable.glyph_index(codepoint).filter(|glyph| glyph.0 != 0) {
                glyphs.insert(codepoint, glyph);
            }
        });
        for (&codepoint, &glyph) in &glyphs {
            if *union.entry(codepoint).or_insert(glyph) != glyph {
                report.glyph(codepoint, "cmap subtables map it to different glyphs");
            }
        }
        let name = format!("{:?} {}", subtable.platform_id, subtable.encoding_id);
        subtables.push((name, limit, glyphs));
    }
    for (name, limit, glyphs) in subtables {
        for (&codepoint, _) in union.range(..=limit) {
            if !glyphs.contains_key(&codepoint) {
                report.glyph(codepoint, format!("missing from cmap subtable {name}"));
            }
        }
    }
    let last = union.keys().next_back().copied();
    if windows_limit < last {
        report.file("no Windows cmap subtable covers the whole font");
    }
    union
}

fn check_vector(bytes: &[u8], index: u32, expected: &Font, report: &mut Report) {
    let Some(face) = open(bytes, index, expected, report) else {
        return;
    };
    let em = face.units_per_em();
    let ppem = u16::from(ASCENT + DESCENT) * u16::from(expected.scale);
    if em % ppem != 0 {
        report.file(format!("{em} units per em don't divide into {ppem} pixels"));
        return;
    }
    let pixel = em / ppem;

    let tables = face.tables();
    if tables.glyf.is_none() && tables.cff.is_none() {
        report.file("there is no glyf or CFF table");
        return;
    }
    if let Some(cff) = tables.cff {
        check_cff_header(&face, &cff, report);
    }

    let glyphs = mapping(&face, report);
    let wanted = expected.glyphs.iter().map(|(&c, g)| (c, g));
    for (codepoint, wanted, id) in report.pair(wanted, glyphs) {
        check_outline(&face, pixel, codepoint, id, wanted, report);
    }
    check_ligatures(&face, expected, report, |report, codepoint, id, wanted| {
        check_outline(&face, pixel, codepoint, id, wanted, report);
    });
}

fn check_outline(
    face: &Face,
    pixel: u16,
    codepoint: u32,
    id: GlyphId,
    wanted: &Glyph,
    report: &mut Report,
) {
    let advance = i64::from(wanted.advance()) * i64::from(pixel);
    match face.glyph_hor_advance(id) {
        Some(actual) => report.advance(codepoint, actual.into(), advance),
        None => report.glyph(codepoint, "has no advance"),
    }
    let mut outline = Outline::default();
    if let Some(cff) = face.tables().cff {
        match cff.outline(id, &mut outline) {
            Ok(_) | Err(CFFError::ZeroBBox) => {}
            Err(error) => report.glyph(codepoint, format!("broken charstring: {error:?}")),
        }
        if let Some(width) = cff.glyph_width(id)
            && i64::from(width) != advance
        {
            report.glyph(
                codepoint,
                format!("charstring width is {width}, expected {advance}"),
            );
        }
    } else {
        face.outline_glyph(id, &mut outline);
        check_glyf_box(face, codepoint, id, &outline, report);
    }
    if let Some(misfit) = outline.misfit(pixel) {
        report.glyph(codepoint, misfit);
    }
    report.ink(codepoint, outline.ink(pixel), wanted.pixels());
}

/// Rasterizers shift TrueType outlines so that the box starts at the left side bearing, so a
/// mistake in either moves the glyph.
fn check_glyf_box(
    face: &Face,
    codepoint: u32,
    id: GlyphId,
    outline: &Outline,
    report: &mut Report,
) {
    let Some(bounds) = outline.bounds() else {
        return;
    };
    let declared = face.tables().glyf.and_then(|glyf| glyf.bbox(id)).map(|b| {
        (
            f32::from(b.x_min),
            f32::from(b.y_min),
            f32::from(b.x_max),
            f32::from(b.y_max),
        )
    });
    if declared != Some(bounds) {
        report.glyph(
            codepoint,
            format!("glyph box is {declared:?}, but the outline spans {bounds:?}"),
        );
    }
    let bearing = face.glyph_hor_side_bearing(id);
    if bearing.map(f32::from) != Some(bounds.0) {
        report.glyph(
            codepoint,
            format!("left side bearing is {bearing:?}, expected {}", bounds.0),
        );
    }
}

/// CFF repeats the scale and the PostScript name, and some rasterizers believe it over the rest.
fn check_cff_header(face: &Face, cff: &ttf_parser::cff::Table, report: &mut Report) {
    let em = f32::from(face.units_per_em());
    let matrix = cff.matrix();
    let scales = |scale: f32| (scale * em - 1.0).abs() < 1e-3;
    if !scales(matrix.sx)
        || !scales(matrix.sy)
        || [matrix.kx, matrix.ky, matrix.tx, matrix.ty] != [0.0; 4]
    {
        report.file(format!("CFF {matrix:?} doesn't match {em} units per em"));
    }
    let data = face
        .raw_face()
        .table(Tag::from_bytes(b"CFF "))
        .unwrap_or(&[]);
    let name = cff_name(data).map(|name| String::from_utf8_lossy(name).into_owned());
    let expected = face
        .names()
        .into_iter()
        .filter(|name| name.name_id == name_id::POST_SCRIPT_NAME)
        .find_map(|name| name.to_string());
    report.check("CFF font name", name, expected);
}

/// The first entry of the Name INDEX, which directly follows the header.
fn cff_name(cff: &[u8]) -> Option<&[u8]> {
    let index = cff.get(usize::from(*cff.get(2)?)..)?;
    let count = usize::from(u16_at(index, 0)?);
    let offset_size = usize::from(*index.get(2)?);
    let offset = |which: usize| {
        let bytes = index.get(3 + which * offset_size..)?.get(..offset_size)?;
        Some(
            bytes
                .iter()
                .fold(0, |value, &b| value << 8 | usize::from(b)),
        )
    };
    // Offsets count from the byte before the data.
    let base = 2 + (count + 1) * offset_size;
    index.get(base + offset(0)?..base + offset(1)?)
}

fn check_strike(face: &Face, expected: &Font, report: &mut Report) {
    let table = |tag| face.raw_face().table(Tag::from_bytes(tag));
    // Any of these would be drawn instead of the strike being checked.
    for tag in [b"sbix", b"bdat", b"CBDT"] {
        if table(tag).is_some() {
            report.file(format!("unexpected table {}", Tag::from_bytes(tag)));
            return;
        }
    }
    let (Some(eblc), Some(ebdt)) = (table(b"EBLC"), table(b"EBDT")) else {
        report.file("there is no EBLC or EBDT table");
        return;
    };
    let strike = match Strike::parse(eblc, ebdt) {
        Ok(strike) => strike,
        Err(error) => {
            report.file(error);
            return;
        }
    };
    let ppem = (ASCENT + DESCENT) * expected.scale;
    report.check("strike size", strike.ppem, (ppem, ppem));
    report.check("strike bit depth", strike.bit_depth, 1);
    report.check("strike is horizontal", strike.horizontal, true);
    let scale = i16::from(expected.scale);
    report.check(
        "strike ascender",
        i16::from(strike.ascender),
        i16::from(ASCENT) * scale,
    );
    // Fonts disagree on the sign of the descender, and FreeType accepts both.
    report.check(
        "strike descender",
        i16::from(strike.descender).abs(),
        i16::from(DESCENT) * scale,
    );

    let widest = expected.glyphs.values().map(|glyph| glyph.advance()).max();
    report.check(
        "strike's widest advance",
        strike.max_advance(),
        widest.unwrap_or_default().into(),
    );

    let glyphs = mapping(face, report);
    let wanted = expected.glyphs.iter().map(|(&c, g)| (c, g));
    for (codepoint, wanted, id) in report.pair(wanted, glyphs) {
        check_bitmap(face, &strike, ppem, codepoint, id, wanted, report);
    }
    check_ligatures(face, expected, report, |report, codepoint, id, wanted| {
        check_bitmap(face, &strike, ppem, codepoint, id, wanted, report);
    });
}

fn check_bitmap(
    face: &Face,
    strike: &Strike,
    ppem: u8,
    codepoint: u32,
    id: GlyphId,
    wanted: &Glyph,
    report: &mut Report,
) {
    let em = i64::from(face.units_per_em());
    let advance = i64::from(wanted.advance());
    // The em needn't be a multiple of the strike size, so this may be rounded.
    match face.glyph_hor_advance(id).map(i64::from) {
        Some(units) if 2 * (units * i64::from(ppem) - advance * em).abs() <= i64::from(ppem) => {}
        units => report.glyph(
            codepoint,
            format!("advance is {units:?} of {em} units, expected {advance} of {ppem} pixels"),
        ),
    }
    let mut outline = Outline::default();
    face.outline_glyph(id, &mut outline);
    if !outline.is_blank() {
        report.glyph(codepoint, "has an outline as well as a bitmap");
    }
    let bitmap = match strike.bitmap(id.0) {
        Ok(Some(bitmap)) => bitmap,
        // Only blank glyphs can do without a bitmap.
        Ok(None) => return report.ink(codepoint, Vec::new(), wanted.pixels()),
        Err(error) => return report.glyph(codepoint, error),
    };
    report.advance(codepoint, bitmap.advance.into(), advance);
    match bitmap_ink(face, id, ppem, bitmap.len) {
        Some(pixels) => report.ink(codepoint, pixels, wanted.pixels()),
        None => report.glyph(codepoint, "has an unreadable bitmap"),
    }
}

fn bitmap_ink(face: &Face, id: GlyphId, ppem: u8, len: usize) -> Option<Vec<(i32, i32)>> {
    let image = face.glyph_raster_image(id, ppem.into())?;
    if image.data.len() > len {
        return None;
    }
    let (width, height) = (usize::from(image.width), usize::from(image.height));
    if image.format != RasterImageFormat::BitmapMono {
        return None;
    }
    let stride = width.next_multiple_of(8);
    let mut pixels = Vec::new();
    for row in 0..height {
        // `image.y` is the bottom of the lowest row.
        let y = i32::from(image.y) + (height - 1 - row) as i32;
        for x in 0..width {
            let bit = row * stride + x;
            if image.data[bit / 8] & 0x80 >> (bit % 8) != 0 {
                pixels.push((i32::from(image.x) + x as i32, y));
            }
        }
    }
    Some(pixels)
}
