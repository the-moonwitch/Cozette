//! Every glyph file in one, for the website to download.
//!
//! Underneath the compression it's text. `= folder` and the name of a Unicode block start a
//! folder, and each of its files has a line with the codepoint, its name and the glyph. Files that
//! aren't called what [`source::path`] would call them have that at the end. In the folder with the
//! ligatures, the lines are just the file name and the glyph. After a line with `---` comes the list
//! of characters for console fonts.

use std::{collections::BTreeMap, fmt::Write as _};

use crate::{
    Glyph, GlyphSet, PsfSubset,
    glyph_set::{parse_glyph, write_glyph},
    source::{self, Place},
};

const CONSOLE: &str = "---\n";
const LIGATURES: &str = "ligatures";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// `None` for the base font.
    pub variant: Option<String>,
    pub codepoint: u32,
    /// The Unicode name in lowercase, or the file's own if Unicode has none.
    pub name: String,
    pub block: String,
    pub path: String,
    pub glyph: Glyph,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligature {
    /// The characters it's for.
    pub text: Vec<u32>,
    pub path: String,
    pub glyph: Glyph,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub entries: Vec<Entry>,
    pub ligatures: Vec<Ligature>,
    pub console: PsfSubset,
}

impl Pack {
    pub fn glyph_set(&self) -> GlyphSet {
        let mut set = GlyphSet::default();
        for entry in &self.entries {
            let glyphs = match &entry.variant {
                Some(name) => set.variants.entry(name.clone()).or_default(),
                None => &mut set.base,
            };
            glyphs.insert(entry.codepoint, entry.glyph.clone());
        }
        for ligature in &self.ligatures {
            let (text, glyph) = (ligature.text.clone(), ligature.glyph.clone());
            set.ligatures.insert(text, glyph);
        }
        set
    }
}

/// Packs glyph files, given as `/`-separated paths relative to the repo root and their contents.
pub fn write<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    psf_subset: &str,
) -> Result<Vec<u8>, String> {
    let mut folders: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    let mut ligatures = String::new();
    for (path, text) in files {
        let glyph = source::read(text).map_err(|e| format!("{path}: {e}"))?;
        let (folder, file) = path.rsplit_once('/').unwrap_or_default();
        let codepoint = match source::locate(path)? {
            Place::Glyph { codepoint, .. } => codepoint,
            Place::Ligature(_) => {
                write!(ligatures, "{file}\t").unwrap();
                write_glyph(&mut ligatures, &glyph);
                ligatures.push('\n');
                continue;
            }
        };
        let name = match fontoxide_unicodedata::name(codepoint) {
            Some(name) => name.to_lowercase(),
            None => own_name(file).to_owned(),
        };
        let mut line = format!("{codepoint:04X}\t{name}\t");
        write_glyph(&mut line, &glyph);
        if file != source::file_name(codepoint, &name) {
            write!(line, "\t{file}").unwrap();
        }
        let block = fontoxide_unicodedata::block(codepoint);
        folders.entry((folder, block)).or_default().push(line);
    }
    let mut out = String::new();
    for ((folder, block), lines) in folders {
        let block = match block {
            "No_Block" => "no block".into(),
            block => block.to_lowercase(),
        };
        writeln!(out, "= {folder}\t{block}").unwrap();
        for line in lines {
            writeln!(out, "{line}").unwrap();
        }
    }
    if !ligatures.is_empty() {
        writeln!(out, "= {LIGATURES}\t").unwrap();
        out.push_str(&ligatures);
    }
    out.push_str(CONSOLE);
    out.push_str(psf_subset);

    let mut compressed = Vec::new();
    brotli::BrotliCompress(&mut out.as_bytes(), &mut compressed, &Default::default())
        .map_err(|e| e.to_string())?;
    Ok(compressed)
}

/// What comes after the codepoint in a file name.
fn own_name(file: &str) -> &str {
    let stem = file.strip_suffix(".txt").unwrap_or(file);
    stem.split_once('-').map_or("", |(_, name)| name)
}

pub fn read(packed: &[u8]) -> Result<Pack, String> {
    let mut text = Vec::new();
    brotli::BrotliDecompress(&mut &packed[..], &mut text)
        .map_err(|e| format!("the glyph data is damaged: {e}"))?;
    let text = String::from_utf8(text).map_err(|_| "the glyph data isn't text")?;
    let (glyphs, console) = text
        .split_once(CONSOLE)
        .ok_or("the glyph data is cut short")?;
    let (mut folder, mut block) = ("", "");
    let (mut entries, mut ligatures) = (Vec::new(), Vec::new());
    for (index, line) in glyphs.lines().enumerate() {
        let known = if let Some(header) = line.strip_prefix("= ") {
            header
                .split_once('\t')
                .map(|header| (folder, block) = header)
        } else if folder == LIGATURES {
            read_ligature(line).map(|ligature| ligatures.push(ligature))
        } else {
            read_entry(folder, block, line).map(|entry| entries.push(entry))
        };
        known.ok_or_else(|| format!("glyph data line {}: malformed", index + 1))?;
    }
    Ok(Pack {
        entries,
        ligatures,
        console: PsfSubset::parse(console)?,
    })
}

fn read_ligature(line: &str) -> Option<Ligature> {
    let (file, glyph) = line.split_once('\t')?;
    let path = format!("{LIGATURES}/{file}");
    let Place::Ligature(text) = source::locate(&path).ok()? else {
        return None;
    };
    Some(Ligature {
        text,
        glyph: parse_glyph(glyph)?,
        path,
    })
}

fn read_entry(folder: &str, block: &str, line: &str) -> Option<Entry> {
    let mut fields = line.split('\t');
    let codepoint = u32::from_str_radix(fields.next()?, 16).ok()?;
    let name = fields.next()?;
    let glyph = parse_glyph(fields.next()?)?;
    let path = match fields.next() {
        Some(file) => format!("{folder}/{file}"),
        None => format!("{folder}/{}", source::file_name(codepoint, name)),
    };
    let Place::Glyph { variant, .. } = source::locate(&path).ok()? else {
        return None;
    };
    Some(Entry {
        variant: variant.map(str::to_owned),
        codepoint,
        name: name.to_owned(),
        block: block.to_owned(),
        glyph,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_with_their_paths_and_names() {
        let dot = "+#.....+\n";
        let files = [
            (
                "glyphs/0000-basic-latin/0041-latin-capital-letter-a.txt",
                "latin capital letter a",
            ),
            (
                "glyphs/0000-basic-latin/0042-bee.txt",
                "latin capital letter b",
            ),
            (
                "glyphs/E000-private-use-area/E0A0-pl-branch.txt",
                "pl-branch",
            ),
            ("variants/crossed-seven/1E090-no-block/1E0A7.txt", ""),
        ];
        let arrow = ("ligatures/002D-003E-arrow.txt", "+..########..+\n");
        let sources = || {
            files
                .map(|(path, _)| (path, dot))
                .into_iter()
                .chain([arrow])
        };
        let packed = write(sources(), "41 # a\n").unwrap();
        let pack = read(&packed).unwrap();
        let found: Vec<_> = (pack.entries.iter())
            .map(|entry| (&*entry.path, &*entry.name))
            .collect();
        assert_eq!(found, files);
        assert_eq!(pack.entries[3].block, "no block");
        assert_eq!(pack.ligatures[0].path, arrow.0);
        assert_eq!(pack.console, PsfSubset::parse("41").unwrap());
        assert_eq!(pack.glyph_set(), source::assemble(sources()).unwrap());
        assert!(read(&packed[..packed.len() / 2]).is_err());
    }
}
