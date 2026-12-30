//! Finds the glyph files in a checkout.

use std::{fs, path::Path};

use cozette_core::{
    GlyphSet,
    source::{self, Place},
};

/// Every glyph and ligature file, as a path relative to the repo root and its contents.
pub struct Sources {
    files: Vec<(String, String)>,
}

impl Sources {
    pub fn new(files: Vec<(String, String)>) -> Self {
        Self { files }
    }

    pub fn read() -> Result<Self, String> {
        let mut files = Vec::new();
        for folder in ["glyphs", "variants", "ligatures"] {
            collect(folder, &mut files)?;
        }
        files.sort();
        Ok(Self::new(files))
    }

    #[cfg(test)]
    pub fn from_files<const N: usize>(files: [(&str, &str); N]) -> Self {
        let files = files.map(|(path, text)| (path.into(), text.into())).into();
        Self { files }
    }

    pub fn glyphs(&self) -> Result<GlyphSet, String> {
        source::assemble(self.files())
    }

    /// Paths and contents.
    pub fn files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(path, text)| (&**path, &**text))
    }

    /// The file a glyph is drawn in.
    pub fn path(&self, variant: Option<&str>, codepoint: u32) -> Option<&str> {
        self.files
            .iter()
            .map(|(path, _)| &**path)
            .find(|path| source::locate(path) == Ok(Place::Glyph { variant, codepoint }))
    }
}

fn collect(folder: &str, files: &mut Vec<(String, String)>) -> Result<(), String> {
    let fail = |path: &str, e| format!("{path}: {e} (run this from the repo root)");
    for entry in fs::read_dir(Path::new(folder)).map_err(|e| fail(folder, e))? {
        let entry = entry.map_err(|e| fail(folder, e))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{folder}: a file name isn't valid text"))?;
        // Finder and editors leave these around.
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{folder}/{name}");
        if entry.file_type().map_err(|e| fail(&path, e))?.is_dir() {
            collect(&path, files)?;
        } else {
            let text = fs::read_to_string(&path).map_err(|e| fail(&path, e))?;
            files.push((path, text));
        }
    }
    Ok(())
}
