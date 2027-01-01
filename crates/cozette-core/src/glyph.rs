use std::collections::BTreeMap;

/// Glyphs by codepoint. Codepoints are plain `u32`s because fonts may map values that aren't
/// `char`s.
pub type GlyphMap = BTreeMap<u32, Glyph>;

/// Drawings for several characters in a row, by those characters.
pub type LigatureMap = BTreeMap<Vec<u32>, Glyph>;

/// Everything Cozette is drawn as.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlyphSet {
    pub base: GlyphMap,
    /// By name. A variant only has the glyphs that are different from the base font.
    pub variants: BTreeMap<String, GlyphMap>,
    pub ligatures: LigatureMap,
}

/// A bitmap glyph, cropped to its ink.
///
/// Coordinates are pixels relative to the origin: `x` grows to the right, `y` grows upwards, and
/// `y == 0` is the row sitting directly on the baseline. The crop is canonical, so two glyphs
/// compare equal exactly when they have the same advance and the same pixels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Glyph {
    advance: u8,
    left: i8,
    top: i8,
    width: u8,
    /// Top to bottom; the leftmost pixel is the most significant bit.
    rows: Vec<u128>,
}

/// The bit for the leftmost pixel of a row.
pub(crate) const LEFTMOST: u128 = 1 << (u128::BITS - 1);

impl Glyph {
    /// The widest ink a drawing can have.
    pub const MAX_WIDTH: usize = 32;
    /// The widest ink there's room for once a drawing is scaled.
    pub const MAX_SCALED_WIDTH: usize = u128::BITS as usize;

    /// Builds a glyph from ink pixels in any order. Returns `None` if the ink is wider than
    /// [`Self::MAX_WIDTH`] or a coordinate doesn't fit the model.
    pub fn from_pixels(advance: u8, pixels: &[(i32, i32)]) -> Option<Self> {
        let Some(&(x0, y0)) = pixels.first() else {
            return Some(Self {
                advance,
                left: 0,
                top: 0,
                width: 0,
                rows: Vec::new(),
            });
        };
        let (mut left, mut right, mut bottom, mut top) = (x0, x0, y0, y0);
        for &(x, y) in pixels {
            left = left.min(x);
            right = right.max(x);
            bottom = bottom.min(y);
            top = top.max(y);
        }
        i8::try_from(bottom).ok()?;
        let width = usize::try_from(right.checked_sub(left)?).ok()? + 1;
        if width > Self::MAX_WIDTH {
            return None;
        }
        let mut rows = vec![0; (top - bottom) as usize + 1];
        for &(x, y) in pixels {
            rows[(top - y) as usize] |= LEFTMOST >> (x - left);
        }
        Some(Self {
            advance,
            left: left.try_into().ok()?,
            top: top.try_into().ok()?,
            width: width as u8,
            rows,
        })
    }

    pub fn advance(&self) -> u8 {
        self.advance
    }

    /// Leftmost ink column.
    pub fn left(&self) -> i8 {
        self.left
    }

    /// Topmost ink row.
    pub fn top(&self) -> i8 {
        self.top
    }

    pub fn width(&self) -> u8 {
        self.width
    }

    pub fn height(&self) -> usize {
        self.rows.len()
    }

    /// Ink rows, top to bottom, with the leftmost pixel in the most significant bit.
    pub fn rows(&self) -> &[u128] {
        &self.rows
    }

    pub fn is_blank(&self) -> bool {
        self.rows.is_empty()
    }

    /// Every pixel becomes a block of `scale` by `scale`. The result has to fit the model: ink at
    /// most [`Self::MAX_SCALED_WIDTH`] wide, and coordinates in an `i8`.
    pub fn scaled(&self, scale: u8) -> Self {
        let width = usize::from(self.width) * usize::from(scale);
        assert!(
            scale > 0 && width <= Self::MAX_SCALED_WIDTH,
            "ink too wide to scale"
        );
        let block = u128::MAX << (u128::BITS - u32::from(scale).min(u128::BITS));
        let spread = |bits: u128| {
            (0..u32::from(self.width))
                .filter(|&x| bits & (LEFTMOST >> x) != 0)
                .fold(0, |out, x| out | block >> (x * u32::from(scale)))
        };
        let side = scale.cast_signed();
        Self {
            advance: self.advance * scale,
            left: self.left * side,
            // The top source row covers several rows, and the highest of those is the new top.
            top: if self.is_blank() {
                0
            } else {
                self.top * side + (side - 1)
            },
            width: width as u8,
            rows: (self.rows.iter())
                .flat_map(|&bits| std::iter::repeat_n(spread(bits), scale.into()))
                .collect(),
        }
    }

    /// Smears the ink one pixel to the right. The advance stays, so bold keeps to the same grid.
    pub fn emboldened(&self) -> Self {
        if self.is_blank() {
            return self.clone();
        }
        assert!(
            usize::from(self.width) < Self::MAX_WIDTH,
            "ink too wide to embolden"
        );
        Self {
            width: self.width + 1,
            rows: self.rows.iter().map(|&bits| bits | bits >> 1).collect(),
            ..self.clone()
        }
    }

    /// Cuts the glyph into this many equally wide ones, which show the same pixels when they're set
    /// next to each other. Ink outside the advance stays with the first or last one.
    pub fn split(&self, count: u8) -> Vec<Self> {
        let advance = self.advance / count;
        let width = i32::from(advance);
        (0..i32::from(count))
            .map(|part| {
                let first = part == 0;
                let last = part + 1 == i32::from(count);
                let ink: Vec<_> = self
                    .pixels()
                    .map(|(x, y)| (x - part * width, y))
                    .filter(|&(x, _)| (first || x >= 0) && (last || x < width))
                    .collect();
                Self::from_pixels(advance, &ink).expect("a part is no bigger than the whole")
            })
            .collect()
    }

    /// Ink pixels, top to bottom and left to right.
    pub fn pixels(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.rows.iter().enumerate().flat_map(move |(r, &bits)| {
            (0..i32::from(self.width))
                .filter(move |x| bits & (LEFTMOST >> x) != 0)
                .map(move |x| (i32::from(self.left) + x, i32::from(self.top) - r as i32))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_is_canonical_and_keeps_negative_offsets() {
        let ink = [(-1, -3), (5, 9), (0, 0)];
        let mut reversed = ink;
        reversed.reverse();
        let glyph = Glyph::from_pixels(6, &ink).unwrap();
        assert_eq!(glyph, Glyph::from_pixels(6, &reversed).unwrap());
        assert_eq!((glyph.left(), glyph.top()), (-1, 9));
        assert_eq!((glyph.width(), glyph.height()), (7, 13));
        let mut pixels: Vec<_> = glyph.pixels().collect();
        pixels.sort();
        assert_eq!(pixels, [(-1, -3), (0, 0), (5, 9)]);
    }

    #[test]
    fn transforms_match_their_pixel_definitions() {
        let ink = [(-1, -3), (0, 0), (5, 9)];
        let glyph = Glyph::from_pixels(6, &ink).unwrap();
        for scale in 1..=10 {
            let side = i32::from(scale);
            let mut blocks: Vec<_> = ink
                .iter()
                .flat_map(|&(x, y)| {
                    (0..side * side).map(move |i| (side * x + i % side, side * y + i / side))
                })
                .collect();
            let scaled = glyph.scaled(scale);
            let mut pixels: Vec<_> = scaled.pixels().collect();
            blocks.sort();
            pixels.sort();
            assert_eq!(pixels, blocks);
            assert_eq!(scaled.advance(), 6 * scale);
            assert_eq!(i32::from(scaled.left()), -side);
            assert_eq!(i32::from(scaled.top()), 10 * side - 1);
            assert_eq!(
                (scaled.width(), scaled.height()),
                (7 * scale, 13 * side as usize)
            );
        }
        let bold: Vec<_> = ink
            .iter()
            .flat_map(|&(x, y)| [(x, y), (x + 1, y)])
            .collect();
        assert_eq!(glyph.emboldened(), Glyph::from_pixels(6, &bold).unwrap());
        let blank = Glyph::from_pixels(6, &[]).unwrap();
        assert_eq!(blank.scaled(3), Glyph::from_pixels(18, &[]).unwrap());
    }

    #[test]
    fn parts_next_to_each_other_show_the_whole() {
        let mut ink = [(-1, 0), (0, 1), (5, 2), (6, 2), (17, 9), (18, -3)];
        let parts = Glyph::from_pixels(18, &ink).unwrap().split(3);
        assert!(parts.iter().all(|part| part.advance() == 6));
        assert!((0..6).contains(&parts[1].left()));
        let mut pixels: Vec<_> = (0..)
            .zip(&parts)
            .flat_map(|(i, part)| part.pixels().map(move |(x, y)| (x + 6 * i, y)))
            .collect();
        pixels.sort();
        ink.sort();
        assert_eq!(pixels, ink);
    }

    #[test]
    fn ink_wider_than_a_row_is_rejected() {
        assert!(Glyph::from_pixels(6, &[(0, 0), (31, 0)]).is_some());
        assert!(Glyph::from_pixels(6, &[(0, 0), (32, 0)]).is_none());
    }
}
