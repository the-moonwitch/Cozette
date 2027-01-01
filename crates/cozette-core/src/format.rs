use serde::Deserialize;

use crate::{
    Font, bdf, flf,
    font::{ASCENT, CELL_WIDTH, DESCENT},
    opentype, psf,
    psf::PsfSubset,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Otb,
    Bdf,
    Psf,
    Ttf,
    /// A regular and a bold `ttf` in one file.
    Ttc,
    Otf,
    Woff2,
    /// Big letters made of text, for `figlet` and `toilet`.
    Flf,
}

impl Format {
    pub const ALL: [Self; 8] = [
        Self::Otb,
        Self::Bdf,
        Self::Psf,
        Self::Ttf,
        Self::Ttc,
        Self::Otf,
        Self::Woff2,
        Self::Flf,
    ];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Otb => "otb",
            Self::Bdf => "bdf",
            Self::Psf => "psf",
            Self::Ttf => "ttf",
            Self::Ttc => "ttc",
            Self::Otf => "otf",
            Self::Woff2 => "woff2",
            Self::Flf => "flf",
        }
    }

    /// Whether the format can say that characters look different next to each other.
    pub fn has_ligatures(self) -> bool {
        !matches!(self, Self::Bdf | Self::Psf | Self::Flf)
    }

    /// Whether the glyphs are outlines rather than bitmaps.
    pub fn is_vector(self) -> bool {
        matches!(self, Self::Ttf | Self::Ttc | Self::Otf | Self::Woff2)
    }

    /// The most pixels that one pixel of a drawing can become in each direction.
    pub fn max_scale(self) -> u8 {
        match self {
            // The largest cell Linux takes is 64x128: `max_font_width` and `max_font_height` in
            // drivers/tty/vt/vt.c.
            Self::Psf => (64 / CELL_WIDTH).min(128 / (ASCENT + DESCENT)),
            // Bold emoji are 13 pixels wide, and a row of a glyph has room for 128. The metrics
            // of otb strikes are single bytes, which would be enough for 12.
            Self::Otb | Self::Bdf | Self::Flf => 9,
            Self::Ttf | Self::Ttc | Self::Otf | Self::Woff2 => 1,
        }
    }
}

/// Writes a complete font file. The same input always gives the same bytes.
///
/// Only [`Format::Ttc`] has room for more than one font. `psf_subset` only matters for
/// [`Format::Psf`], which can't hold the whole font.
pub fn build(fonts: &[Font], format: Format, psf_subset: &PsfSubset) -> Result<Vec<u8>, String> {
    for font in fonts {
        check_family(font)?;
        if let Some(codepoint) = font.glyphs.keys().find(|&&c| char::from_u32(c).is_none()) {
            return Err(format!("{codepoint:#X} is not a Unicode character"));
        }
    }
    let only = || match fonts {
        [font] => Ok(font),
        _ => Err(format!("a {} file holds one font", format.extension())),
    };
    match format {
        Format::Otb => opentype::write_otb(only()?),
        Format::Bdf => Ok(bdf::write(only()?).into_bytes()),
        Format::Psf => psf::write(only()?, psf_subset),
        Format::Ttf => opentype::write_ttf(only()?),
        Format::Ttc => opentype::write_ttc(fonts),
        Format::Otf => opentype::write_otf(only()?),
        Format::Woff2 => opentype::write_woff2(only()?),
        Format::Flf => Ok(flf::write(only()?).into_bytes()),
    }
}

fn check_family(font: &Font) -> Result<(), String> {
    // Windows cuts off family names after this, and has trouble with full names beyond it.
    const LONGEST: usize = 31;

    if font.family.trim().is_empty() {
        return Err("the font needs a name".into());
    }
    // The family ends up in XLFD fields, PostScript names and BDF strings, which between them
    // allow little else.
    let plain = |c: &char| c.is_ascii_alphanumeric() || *c == ' ';
    if let Some(odd) = font.family.chars().find(|c| !plain(c)) {
        return Err(format!(
            "{odd:?} can't be in a font's name; use plain letters (a to z), digits and spaces"
        ));
    }
    let full_name = font.full_name();
    if let Some(extra @ 1..) = full_name.len().checked_sub(LONGEST) {
        return Err(format!(
            "the name is too long: windows takes up to {LONGEST} characters, and {full_name:?} \
             has {}; make it {extra} shorter",
            full_name.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Glyph, drawings, font::Weight};

    #[test]
    fn building_twice_gives_the_same_bytes() {
        let subset = PsfSubset::parse(include_str!("../../../psf-subset.txt")).unwrap();
        let font = Font::new("Cozette", drawings::all().base);
        // Brotli takes most of a minute on the whole font without optimizations.
        let small = Font {
            glyphs: font
                .glyphs
                .range(..0x250)
                .map(|(&c, g)| (c, g.clone()))
                .collect(),
            ..font.clone()
        };
        let hidpi = font.scaled(2);
        let bold = Font {
            weight: Weight::Bold,
            ..font.clone()
        };
        let both = [font.clone(), bold.clone()];
        let [font, small, hidpi, bold] = [[font], [small], [hidpi], [bold]];
        for (fonts, format) in [
            (&font[..], Format::Otb),
            (&font, Format::Bdf),
            (&font, Format::Psf),
            (&font, Format::Ttf),
            (&font, Format::Otf),
            (&small, Format::Woff2),
            (&font, Format::Flf),
            (&hidpi, Format::Otb),
            (&hidpi, Format::Bdf),
            (&hidpi, Format::Psf),
            (&bold, Format::Ttf),
            (&bold, Format::Otf),
            (&both, Format::Ttc),
        ] {
            let bytes = build(fonts, format, &subset).unwrap();
            assert!(
                bytes == build(fonts, format, &subset).unwrap(),
                "{format:?}"
            );
        }
    }

    #[test]
    fn a_tiny_font_without_the_usual_landmarks_builds() {
        let dot = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let font = Font::new("Tiny", [(0x1F600, dot)].into());
        let subset = PsfSubset::parse("1F600").unwrap();
        for format in Format::ALL {
            build(std::slice::from_ref(&font), format, &subset).unwrap();
        }
    }

    #[test]
    fn names_that_would_corrupt_a_header_are_rejected() {
        let dot = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        for family in ["", "A-B", "A\nENDFONT", "A\"B"] {
            let font = Font::new(family, [(0x41, dot.clone())].into());
            assert!(build(&[font], Format::Bdf, &PsfSubset::default()).is_err());
        }
    }

    #[test]
    fn the_style_counts_towards_the_longest_name() {
        let dot = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let builds = |length: usize, bold: bool| {
            let mut font = Font::new("a".repeat(length), [(0x41, dot.clone())].into());
            if bold {
                font.weight = Weight::Bold;
            }
            build(&[font], Format::Ttf, &PsfSubset::default()).is_ok()
        };
        assert!(builds(23, false) && !builds(24, false));
        assert!(builds(26, true) && !builds(27, true));
    }
}
