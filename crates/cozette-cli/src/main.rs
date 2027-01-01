mod build;
mod changelog;
mod images;
mod lint;
mod output;
mod preview;
mod release;
mod scan;
mod sources;

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use cozette_core::{GlyphSet, PsfSubset, pack};
use sources::Sources;

const PSF_SUBSET: &str = "psf-subset.txt";
const GROUPS: &str = "groups.txt";

#[derive(Parser)]
#[command(name = "cozette", about = "Builds and checks the Cozette font")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build the font files.
    Build(build::Args),
    /// Pack every glyph into one file for the website.
    Pack {
        #[arg(long)]
        out: PathBuf,
    },
    /// Check that built release files match the source, pixel for pixel.
    Verify { dir: PathBuf },
    /// Check that every glyph fits the room terminals give it.
    Lint,
    /// Redraw the pictures and the character map in `img`.
    Images,
    /// List the glyphs that were added, changed and removed since a tag, branch or commit.
    Changelog { since: String },
    /// Show every glyph that changed since a tag, branch or commit, before and after, as markdown.
    Preview {
        since: String,
        /// Also draw all of them in one picture.
        #[arg(long, value_name = "FILE")]
        png: Option<PathBuf>,
    },
    /// List characters in a file or folder that Cozette doesn't have.
    Scan {
        path: PathBuf,
        /// Also say which files each character is in.
        #[arg(short = 's', long)]
        print_source_files: bool,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Build(args) => {
            inputs().and_then(|(glyphs, subset)| build::run(args, &glyphs, &subset))
        }
        Command::Pack { out } => pack_sources(&out),
        Command::Verify { dir } => {
            inputs().and_then(|(glyphs, subset)| release::verify_all(&glyphs, &subset, &dir))
        }
        Command::Lint => {
            Sources::read().and_then(|sources| lint::run(&sources, &read(lint::EXCEPTIONS)?))
        }
        Command::Images => {
            glyphs().and_then(|glyphs| images::save(&glyphs, &read(GROUPS)?, Path::new("img")))
        }
        Command::Changelog { since } => {
            glyphs().and_then(|glyphs| changelog::print(&glyphs, &since))
        }
        Command::Preview { since, png } => {
            Sources::read().and_then(|sources| preview::print(&sources, &since, png.as_deref()))
        }
        Command::Scan {
            path,
            print_source_files,
        } => glyphs().and_then(|glyphs| scan::print(&glyphs.base, &path, print_source_files)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e} (run this from the repo root)"))
}

fn inputs() -> Result<(GlyphSet, PsfSubset), String> {
    Ok((glyphs()?, PsfSubset::parse(&read(PSF_SUBSET)?)?))
}

fn pack_sources(out: &Path) -> Result<(), String> {
    let packed = pack::write(Sources::read()?.files(), &read(PSF_SUBSET)?)?;
    output::save(out, &packed)
}

fn glyphs() -> Result<GlyphSet, String> {
    Sources::read()?.glyphs()
}
