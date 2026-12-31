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
use cozette_core::{
    GlyphMap, GlyphSet, PsfSubset, pack,
    source::{self, Place},
};
use cozette_review::{Entries, Proposal, Review, State};
use sha2::{Digest, Sha256};
use sources::Sources;

const BASELINE: &str = "review/baseline.txt";
/// Reviews only mean something against the glyphs they were made for, so the baseline is pinned.
const BASELINE_SHA256: &str = "5c12fb3b93dc42eefaa7758c2afea33ea3f8ee8f3525228837385e87e1ae0f16";
const REVIEW: &str = "review/glyphs.tsv";
const PSF_SUBSET: &str = "psf-subset.txt";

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
    /// Look at proposed glyph changes and approve or reject them.
    Review {
        #[command(subcommand)]
        command: ReviewCommand,
    },
    /// Redraw the pictures and character lists in `img`.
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

#[derive(Subcommand)]
enum ReviewCommand {
    /// Fail unless every glyph is reviewed and every change is approved.
    Check,
    /// Redraw, add and remove source files the way it was approved.
    Apply,
    /// Open the review page on this machine.
    Serve {
        #[arg(long, default_value_t = 6013)]
        port: u16,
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
        Command::Review { command } => match command {
            ReviewCommand::Check => check_review(),
            ReviewCommand::Apply => apply_review(),
            ReviewCommand::Serve { port } => read_baseline()
                .and_then(|baseline| cozette_review::serve(&baseline, Path::new(REVIEW), port)),
        },
        Command::Images => glyphs().and_then(|glyphs| images::save(&glyphs.base, Path::new("img"))),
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

fn sha256(text: &str) -> String {
    Sha256::digest(text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read_baseline() -> Result<GlyphSet, String> {
    let text = read(BASELINE)?;
    if sha256(&text) != BASELINE_SHA256 {
        return Err(format!("{BASELINE} was changed; restore it from git"));
    }
    GlyphSet::parse(&text)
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

fn apply_review() -> Result<(), String> {
    let sources = Sources::read()?;
    let current = sources.glyphs()?;
    let review = Review::parse(&read(REVIEW)?)?;
    let (mut redrawn, mut added, mut removed) = (0, 0, 0);
    let mut apply = |variant: Option<&str>, glyphs: &GlyphMap, entries: &Entries| {
        for (&codepoint, entry) in entries {
            let State::Approved(proposal) = &entry.state else {
                continue;
            };
            match (proposal, sources.path(variant, codepoint)) {
                (Proposal::Draw(glyph), _) if glyphs.get(&codepoint) == Some(glyph) => {}
                (Proposal::Draw(glyph), Some(path)) => {
                    fs::write(path, source::draw(glyph)).map_err(|e| format!("{path}: {e}"))?;
                    redrawn += 1;
                }
                (Proposal::Draw(glyph), None) => {
                    let path = source::path(variant, codepoint, None);
                    if source::locate(&path) != Ok(Place::Glyph { variant, codepoint }) {
                        return Err(format!("U+{codepoint:04X} can't have a source file"));
                    }
                    let folder = Path::new(&path).parent().unwrap_or(Path::new(""));
                    fs::create_dir_all(folder)
                        .and_then(|()| fs::write(&path, source::draw(glyph)))
                        .map_err(|e| format!("{path}: {e}"))?;
                    println!("added {path}");
                    added += 1;
                }
                (Proposal::Remove, Some(path)) => {
                    fs::remove_file(path).map_err(|e| format!("{path}: {e}"))?;
                    println!("removed {path}");
                    removed += 1;
                }
                (Proposal::Remove, None) => {}
            }
        }
        Ok::<(), String>(())
    };
    apply(None, &current.base, &review.base)?;
    for (name, entries) in &review.variants {
        let glyphs = current.variants.get(name).cloned().unwrap_or_default();
        apply(Some(name), &glyphs, entries)?;
    }
    println!("{redrawn} glyphs redrawn, {added} added, {removed} removed");
    Ok(())
}

fn check_review() -> Result<(), String> {
    let baseline = read_baseline()?;
    let current = Sources::read()?.glyphs()?;
    let review = Review::parse(&read(REVIEW)?)?;
    let problems = cozette_review::check(&baseline, &current, &review);
    for problem in &problems {
        println!("{problem}");
    }
    match problems.len() {
        0 => {
            println!("every glyph is reviewed and every change is approved");
            Ok(())
        }
        count => Err(format!("{count} glyphs still need attention")),
    }
}
