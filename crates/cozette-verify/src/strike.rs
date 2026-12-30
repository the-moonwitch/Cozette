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
        let format = u16_at(self.eblc, subtable.offset + 2).ok_or_else(truncated)?;
        let Some((start, end)) = self.data_range(subtable, glyph)? else {
            return Ok(None);
        };
        let data = self.ebdt.get(start..end).ok_or("bitmap is outside EBDT")?;
        if data.is_empty() {
            return Ok(None);
        }
        // Where the advance is, and how many bytes come before the pixels.
        let (advance, header) = match format {
            1 | 2 => (data.get(4), 5),
            5 => (self.eblc.get(subtable.offset + 16), 0),
            6 | 7 => (data.get(4), 8),
            _ => return Err(format!("unsupported bitmap format {format}")),
        };
        Ok(Some(Bitmap {
            advance: *advance.ok_or_else(truncated)?,
            len: data
                .len()
                .checked_sub(header)
                .ok_or("bitmap is smaller than its metrics")?,
        }))
    }

    /// Where the glyph's data is in `EBDT`.
    fn data_range(
        &self,
        subtable: &Subtable,
        glyph: u16,
    ) -> Result<Option<(usize, usize)>, String> {
        let format = u16_at(self.eblc, subtable.offset);
        let range = || {
            let base = usize_at(self.eblc, subtable.offset + 4)?;
            let body = subtable.offset + 8;
            let index = usize::from(glyph - subtable.first);
            let slots = |index: usize| {
                let size = usize_at(self.eblc, body)?;
                Some((base + index * size, base + (index + 1) * size))
            };
            let short = |at| u16_at(self.eblc, at).map(usize::from);
            Some(match format? {
                1 => {
                    let at = body + index * 4;
                    let (start, end) = (usize_at(self.eblc, at)?, usize_at(self.eblc, at + 4)?);
                    Some((base + start, base + end))
                }
                2 => Some(slots(index)?),
                3 => {
                    let at = body + index * 2;
                    Some((base + short(at)?, base + short(at + 2)?))
                }
                4 => {
                    let mut pairs = (0..usize_at(self.eblc, body)?).map(|i| body + 4 + i * 4);
                    match pairs.find(|&at| u16_at(self.eblc, at) == Some(glyph)) {
                        Some(at) => Some((base + short(at + 2)?, base + short(at + 6)?)),
                        None => None,
                    }
                }
                5 => {
                    let ids = body + 12;
                    let mut slot = 0..usize_at(self.eblc, ids)?;
                    match slot.find(|i| u16_at(self.eblc, ids + 4 + i * 2) == Some(glyph)) {
                        Some(index) => Some(slots(index)?),
                        None => None,
                    }
                }
                _ => return None,
            })
        };
        range().ok_or_else(|| format!("bitmap index (format {format:?}) is malformed"))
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
