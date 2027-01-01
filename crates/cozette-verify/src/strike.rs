//! Reads glyph metrics from `EBLC` and `EBDT`.
//!
//! `ttf-parser` decodes the pixels, but doesn't expose a bitmap's own advance or the line metrics,
//! which are what FreeType lays text out with. It also hands out the next glyph's data for glyphs
//! whose index entry says they have none.

/// The only strike in a font.
pub struct Strike<'a> {
    pub ppem: (u8, u8),
    pub bit_depth: u8,
    pub horizontal: bool,
    pub ascender: i8,
    pub descender: i8,
    eblc: &'a [u8],
    ebdt: &'a [u8],
    subtables: Vec<Subtable>,
}

struct Subtable {
    first: u16,
    last: u16,
    offset: usize,
}

pub struct Bitmap {
    pub advance: u8,
    /// Bytes the font sets aside for the pixels.
    pub len: usize,
}

const BITMAP_SIZES: usize = 8;

impl<'a> Strike<'a> {
    /// What FreeType takes for the widest advance, which some terminals make their cells from.
    pub fn max_advance(&self) -> i16 {
        let record = &self.eblc[BITMAP_SIZES..];
        i16::from(record[18]) + i16::from(record[22] as i8) + i16::from(record[23] as i8)
    }

    pub fn parse(eblc: &'a [u8], ebdt: &'a [u8]) -> Result<Self, String> {
        let strikes = u32_at(eblc, 4).ok_or("EBLC is truncated")?;
        if strikes != 1 {
            return Err(format!("font has {strikes} strikes, expected 1"));
        }
        Self::read(eblc, ebdt).ok_or_else(|| "EBLC is truncated".into())
    }

    fn read(eblc: &'a [u8], ebdt: &'a [u8]) -> Option<Self> {
        let record = eblc.get(BITMAP_SIZES..BITMAP_SIZES + 48)?;
        let list = usize_at(record, 0)?;
        let subtables = (0..usize_at(record, 8)?)
            .map(|index| {
                let at = list + index * 8;
                Some(Subtable {
                    first: u16_at(eblc, at)?,
                    last: u16_at(eblc, at + 2)?,
                    offset: list + usize_at(eblc, at + 4)?,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            ppem: (record[44], record[45]),
            bit_depth: record[46],
            horizontal: record[47] & 1 != 0,
            ascender: record[16] as i8,
            descender: record[17] as i8,
            eblc,
            ebdt,
            subtables,
        })
    }

    /// The glyph's bitmap, or `None` if the strike doesn't have one.
    pub fn bitmap(&self, glyph: u16) -> Result<Option<Bitmap>, String> {
        let Some(subtable) = self
            .subtables
            .iter()
            .find(|table| (table.first..=table.last).contains(&glyph))
        else {
            return Ok(None);
        };
        let truncated = || String::from("bitmap index is truncated");
        let short = |at| u16_at(self.eblc, subtable.offset + at).ok_or_else(truncated);
        let long = |at| usize_at(self.eblc, subtable.offset + at).ok_or_else(truncated);
        // The only forms Cozette is written in: an offset for every glyph, and small metrics before
        // rows of whole bytes.
        let formats = (short(0)?, short(2)?);
        if formats != (1, 1) {
            return Err(format!("unsupported index and bitmap formats {formats:?}"));
        }
        let (base, slot) = (long(4)?, 8 + 4 * usize::from(glyph - subtable.first));
        let range = base + long(slot)?..base + long(slot + 4)?;
        let data = self.ebdt.get(range).ok_or("bitmap is outside EBDT")?;
        if data.is_empty() {
            return Ok(None);
        }
        const METRICS: usize = 5;
        Ok(Some(Bitmap {
            advance: *data.get(4).ok_or_else(truncated)?,
            len: (data.len().checked_sub(METRICS)).ok_or("bitmap is smaller than its metrics")?,
        }))
    }
}

pub fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..)?.first_chunk()?;
    Some(u16::from_be_bytes(*bytes))
}

pub fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..)?.first_chunk()?;
    Some(u32::from_be_bytes(*bytes))
}

fn usize_at(data: &[u8], at: usize) -> Option<usize> {
    u32_at(data, at).map(|value| value as usize)
}
