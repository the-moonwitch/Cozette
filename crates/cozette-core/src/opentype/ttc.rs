use std::collections::HashMap;

use write_fonts::read::FontRef;

use super::vector;
use crate::Font;

/// Puts the TrueType builds of several fonts into one file. Tables that are the same in more than
/// one of them, like the character map of a regular and a bold font, are only stored once.
pub fn write(fonts: &[Font]) -> Result<Vec<u8>, String> {
    // The version and number of tables, and then a record for each table.
    const DIRECTORY_LEN: usize = 12;
    const RECORD_LEN: usize = 16;

    let files = (fonts.iter())
        .map(vector::write_ttf)
        .collect::<Result<Vec<_>, _>>()?;
    let parsed = (files.iter())
        .map(|file| FontRef::new(file).map_err(|e| format!("ttc: {e}")))
        .collect::<Result<Vec<_>, _>>()?;

    let mut out = b"ttcf\0\x01\0\0".to_vec();
    out.extend_from_slice(&(files.len() as u32).to_be_bytes());
    let mut end = out.len() + 4 * files.len();
    for font in &parsed {
        out.extend_from_slice(&(end as u32).to_be_bytes());
        end += DIRECTORY_LEN + RECORD_LEN * font.table_directory().table_records().len();
    }

    let mut tables = Vec::with_capacity(files.iter().map(Vec::len).sum());
    let mut stored = HashMap::new();
    for (file, font) in files.iter().zip(&parsed) {
        out.extend_from_slice(&file[..DIRECTORY_LEN]);
        for record in font.table_directory().table_records() {
            let start = record.offset() as usize;
            let table = &file[start..start + record.length() as usize];
            let offset = *stored.entry(table).or_insert_with(|| {
                let offset = end + tables.len();
                tables.extend_from_slice(table);
                tables.resize(tables.len().next_multiple_of(4), 0);
                offset as u32
            });
            out.extend_from_slice(&record.tag().to_be_bytes());
            for field in [record.checksum(), offset, record.length()] {
                out.extend_from_slice(&field.to_be_bytes());
            }
        }
    }
    out.append(&mut tables);
    Ok(out)
}
