//! The OpenType formats: bitmaps in `otb`, outlines in `ttf`, `otf` and `woff2`.

mod cff;
mod coverage;
pub mod ligature;
mod otb;
mod sfnt;
mod trace;
mod vector;
mod woff2;

pub use otb::write as write_otb;
pub use vector::{write_otf, write_ttf};
pub use woff2::write as write_woff2;
