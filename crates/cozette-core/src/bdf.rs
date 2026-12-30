use std::fmt::Write as _;

use crate::{
    Font, Glyph,
    common::{UNDERLINE_GAP, UNDERLINE_THICKNESS, glyph_name, ink_height},
    font::{COPYRIGHT, FOUNDRY, LICENSE, URL, VERSION, Weight},
};

const RESOLUTION: u32 = 75;

/// Writes BDF 2.1 with the X11 property set.
pub fn write(font: &Font) -> String {
    let pixel_size = u32::from(font.line_height());
    // Whole points, like the 12pt that 13px at 75dpi has always been published as.
    let points = pixel_size * 72 / RESOLUTION;
    let swidth = |advance: u8| u32::from(advance) * 72_000 / (points * RESOLUTION);
    let weight = match font.weight {
        Weight::Regular => "Medium",
        Weight::Bold => "Bold",
    };
    // Only honest about one width: Xft believes M, and then spaces every character as far apart as
    // the widest one.
    let mut advances = font.glyphs.values().map(Glyph::advance);
    let first = advances.next();
    let one_width = advances.all(|advance| Some(advance) == first);
    let spacing = if one_width { "M" } else { "P" };
    // The cell rather than the mean, which would mostly measure how many emoji there are.
    let average_width = u32::from(font.cell_width()) * 10;

    let quoted = |text: &str| format!("\"{text}\"");
    let mut properties = vec![
        ("FOUNDRY", quoted(FOUNDRY)),
        ("FAMILY_NAME", quoted(&font.family)),
        ("WEIGHT_NAME", quoted(weight)),
        ("SLANT", quoted("R")),
        ("SETWIDTH_NAME", quoted("Normal")),
        ("ADD_STYLE_NAME", quoted("")),
        ("PIXEL_SIZE", pixel_size.to_string()),
        ("POINT_SIZE", (points * 10).to_string()),
        ("RESOLUTION_X", RESOLUTION.to_string()),
        ("RESOLUTION_Y", RESOLUTION.to_string()),
        ("SPACING", quoted(spacing)),
        ("AVERAGE_WIDTH", average_width.to_string()),
        ("CHARSET_REGISTRY", quoted("ISO10646")),
        ("CHARSET_ENCODING", quoted("1")),
        ("FONT_ASCENT", font.ascent().to_string()),
        ("FONT_DESCENT", font.descent().to_string()),
        (
            "UNDERLINE_POSITION",
            (UNDERLINE_GAP * font.scale).to_string(),
        ),
        (
            "UNDERLINE_THICKNESS",
            (UNDERLINE_THICKNESS * font.scale).to_string(),
        ),
        ("FONT_VERSION", quoted(VERSION)),
        ("COPYRIGHT", quoted(COPYRIGHT)),
        ("HOMEPAGE", quoted(URL)),
    ];
    for (name, letter) in [("X_HEIGHT", 'x'), ("CAP_HEIGHT", 'H')] {
        if let Some(height) = ink_height(font, letter) {
            properties.push((name, height.to_string()));
        }
    }
    // Cozette draws U+0000 as the box X servers show for characters a font doesn't have.
    if font.glyphs.contains_key(&0) {
        properties.push(("DEFAULT_CHAR", "0".into()));
    }

    let mut out = String::from("STARTFONT 2.1\n");
    for line in LICENSE.lines() {
        writeln!(out, "{}", format!("COMMENT {line}").trim_end()).unwrap();
    }
    writeln!(
        out,
        "FONT -{FOUNDRY}-{}-{weight}-R-Normal--{pixel_size}-{}-{RESOLUTION}-{RESOLUTION}-{spacing}-{average_width}-ISO10646-1",
        font.family,
        points * 10,
    )
    .unwrap();
    writeln!(out, "SIZE {points} {RESOLUTION} {RESOLUTION}").unwrap();
    let (left, bottom, right, top) = font_bounds(font);
    writeln!(
        out,
        "FONTBOUNDINGBOX {} {} {left} {bottom}",
        right - left,
        top - bottom
    )
    .unwrap();
    writeln!(out, "STARTPROPERTIES {}", properties.len()).unwrap();
    for (name, value) in &properties {
        writeln!(out, "{name} {value}").unwrap();
    }
    out.push_str("ENDPROPERTIES\n");
    writeln!(out, "CHARS {}", font.glyphs.len()).unwrap();

    for (&codepoint, glyph) in &font.glyphs {
        let height = glyph.height() as i32;
        let bottom = if glyph.is_blank() {
            0
        } else {
            i32::from(glyph.top()) + 1 - height
        };
        write!(
            out,
            "STARTCHAR {}\nENCODING {codepoint}\nSWIDTH {} 0\nDWIDTH {} 0\nBBX {} {height} {} {bottom}\nBITMAP\n",
            glyph_name(codepoint),
            swidth(glyph.advance()),
            glyph.advance(),
            glyph.width(),
            glyph.left(),
        )
        .unwrap();
        for bits in glyph.rows() {
            for byte in &bits.to_be_bytes()[..usize::from(glyph.width()).div_ceil(8)] {
                write!(out, "{byte:02X}").unwrap();
            }
            out.push('\n');
        }
        out.push_str("ENDCHAR\n");
    }
    out.push_str("ENDFONT\n");
    out
}

/// Left, bottom, right and top edges of all ink laid over one origin.
fn font_bounds(font: &Font) -> (i32, i32, i32, i32) {
    font.glyphs
        .values()
        .filter(|glyph| !glyph.is_blank())
        .map(|glyph| {
            let (left, top) = (i32::from(glyph.left()), i32::from(glyph.top()) + 1);
            let right = left + i32::from(glyph.width());
            (left, top - glyph.height() as i32, right, top)
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
        .unwrap_or_default()
}
