//! Reviewing glyph changes against the frozen baseline. Agents propose, ines decides.

mod check;
mod desk;
mod review;
mod server;

pub use check::check;
pub use review::{Entries, Entry, Proposal, Review, State};
pub use server::{Server, serve};
