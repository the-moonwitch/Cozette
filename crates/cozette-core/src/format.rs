use crate::{Font, bdf, otb, psf, psf::PsfSubset, vector, woff2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    Otb,
    Bdf,
    Psf,
    Ttf,
    Otf,
    Woff2,
}

impl Format {
    pub const ALL: [Self; 6] = [
        Self::Otb,
        Self::Bdf,
        Self::Psf,
        Self::Ttf,
        Self::Otf,
        Self::Woff2,
    ];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Otb => "otb",
            Self::Bdf => "bdf",
            Self::Psf => "psf",
            Self::Ttf => "ttf",
            Self::Otf => "otf",
            Self::Woff2 => "woff2",
        }
    }
}

/// Writes `font` as a complete font file. The same input always gives the same bytes.
///
/// `psf_subset` only matters for [`Format::Psf`], which can't hold the whole font.
pub fn build(font: &Font, format: Format, psf_subset: &PsfSubset) -> Result<Vec<u8>, String> {
    // The family ends up in XLFD fields, PostScript names and BDF strings, which between them
    // allow little else.
    let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ';
    if font.family.trim().is_empty() || !font.family.chars().all(plain) {
        return Err(format!(
            "family name {:?} must be made of ASCII letters, digits and spaces",
            font.family
        ));
    }
    if font.glyphs.is_empty() {
        return Err("the font has no glyphs".into());
    }
    if let Some(codepoint) = font.glyphs.keys().find(|&&c| char::from_u32(c).is_none()) {
        return Err(format!("{codepoint:#X} is not a Unicode character"));
    }
    match format {
        Format::Otb => otb::write(font),
        Format::Bdf => Ok(bdf::write(font).into_bytes()),
        Format::Psf => psf::write(font, psf_subset),
        Format::Ttf => vector::write_ttf(font),
        Format::Otf => vector::write_otf(font),
        Format::Woff2 => woff2::write(font),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Glyph, glyph_set::GlyphSet};

    #[test]
    fn building_twice_gives_the_same_bytes() {
        let baseline = GlyphSet::parse(include_str!("../../../review/baseline.txt")).unwrap();
        let subset = PsfSubset::parse(include_str!("../../../psf-subset.txt")).unwrap();
        let font = Font::new("Cozette", baseline.base);
        // Brotli takes most of a minute on the whole font without optimizations.
        let small = Font {
            glyphs: font
                .glyphs
                .range(..0x250)
                .map(|(&c, g)| (c, g.clone()))
                .collect(),
            ..font.clone()
        };
        let (hidpi, bold) = (font.doubled(), font.emboldened());
        for (font, format) in [
            (&font, Format::Otb),
            (&font, Format::Bdf),
            (&font, Format::Psf),
            (&font, Format::Ttf),
            (&font, Format::Otf),
            (&small, Format::Woff2),
            (&hidpi, Format::Otb),
            (&hidpi, Format::Bdf),
            (&hidpi, Format::Psf),
            (&bold, Format::Ttf),
            (&bold, Format::Otf),
        ] {
            let bytes = build(font, format, &subset).unwrap();
            assert!(bytes == build(font, format, &subset).unwrap(), "{format:?}");
        }
    }

    #[test]
    fn a_tiny_font_without_the_usual_landmarks_builds() {
        let dot = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        let font = Font::new("Tiny", [(0x1F600, dot)].into());
        let subset = PsfSubset::parse("1F600").unwrap();
        for format in Format::ALL {
            build(&font, format, &subset).unwrap();
        }
    }

    #[test]
    fn names_that_would_corrupt_a_header_are_rejected() {
        let dot = Glyph::from_pixels(6, &[(0, 0)]).unwrap();
        for family in ["", "A-B", "A\nENDFONT", "A\"B"] {
            let font = Font::new(family, [(0x41, dot.clone())].into());
            assert!(build(&font, Format::Bdf, &PsfSubset::default()).is_err());
        }
    }
}
