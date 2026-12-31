//! Cozette's own drawings, for tests that need real glyphs.

use std::{fs, path::Path};

use crate::{GlyphSet, source};

pub fn all() -> GlyphSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for folder in ["glyphs", "variants", "ligatures"] {
        collect(&root, folder, &mut files);
    }
    source::assemble(files.iter().map(|(path, text)| (&**path, &**text))).unwrap()
}

fn collect(root: &Path, folder: &str, files: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(root.join(folder)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{folder}/{name}");
        if entry.file_type().unwrap().is_dir() {
            collect(root, &path, files);
        } else {
            let text = fs::read_to_string(entry.path()).unwrap();
            files.push((path, text));
        }
    }
}
