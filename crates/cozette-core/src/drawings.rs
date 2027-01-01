//! Cozette's own drawings, for tests that need real glyphs.

use std::path::Path;

use crate::{GlyphSet, source};

pub fn all() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = source::load(&root, &source::FOLDERS).unwrap();
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}
