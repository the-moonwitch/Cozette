//! Finds the glyph files in a checkout.

use std::path::Path;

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
        source::load(Path::new(""), &source::FOLDERS)
            .map(Self::new)
            .map_err(|e| format!("{e} (run this from the repo root)"))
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
