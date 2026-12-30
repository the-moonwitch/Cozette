mod release;
mod sfd;
mod sources;

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use cozette_core::{GlyphMap, GlyphSet, PsfSubset, source};
use cozette_review::{Entries, Review, State};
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
    Build {
        /// Build every file of a release.
        #[arg(long, required = true)]
        all: bool,
        #[arg(long, default_value = "dist")]
        out: PathBuf,
    },
    /// Check that built release files match the source, pixel for pixel.
    Verify { dir: PathBuf },
    /// Look at proposed glyph changes and approve or reject them.
    Review {
        #[command(subcommand)]
        command: ReviewCommand,
    },
    /// Freeze the glyphs of a FontForge source as the review baseline.
    ImportSfd {
        sfd: PathBuf,
        /// A variant's source, as `name=path`. Can be repeated.
        #[arg(long = "variant", value_parser = parse_variant)]
        variants: Vec<(String, PathBuf)>,
        /// The commit the sources were taken from, recorded in the output.
        #[arg(long)]
        commit: String,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum ReviewCommand {
    /// Fail unless every glyph is reviewed and every change is approved.
    Check,
    /// Copy approved redraws into the source files.
    Apply,
    /// Open the review page on this machine.
    Serve {
        #[arg(long, default_value_t = 6013)]
        port: u16,
    },
}

fn parse_variant(arg: &str) -> Result<(String, PathBuf), String> {
    let (name, path) = arg.split_once('=').ok_or("expected name=path")?;
    Ok((name.to_owned(), path.into()))
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Build { all: _, out } => {
            inputs().and_then(|(glyphs, subset)| release::build_all(&glyphs, &subset, &out))
        }
        Command::Verify { dir } => {
            inputs().and_then(|(glyphs, subset)| release::verify_all(&glyphs, &subset, &dir))
        }
        Command::Review { command } => match command {
            ReviewCommand::Check => check_review(),
            ReviewCommand::Apply => apply_review(),
            ReviewCommand::Serve { port } => read_baseline()
                .and_then(|baseline| cozette_review::serve(&baseline, Path::new(REVIEW), port)),
        },
        Command::ImportSfd {
            sfd,
            variants,
            commit,
            out,
        } => import_sfd(sfd, variants, &commit, out),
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

fn inputs() -> Result<(GlyphMap, PsfSubset), String> {
    let glyphs = Sources::read()?.glyphs()?.base;
    Ok((glyphs, PsfSubset::parse(&read(PSF_SUBSET)?)?))
}

fn apply_review() -> Result<(), String> {
    let sources = Sources::read()?;
    let current = sources.glyphs()?;
    let review = Review::parse(&read(REVIEW)?)?;
    let mut changed = 0;
    let mut apply = |variant: Option<&str>, glyphs: &GlyphMap, entries: &Entries| {
        for (&codepoint, entry) in entries {
            let State::Approved(glyph) = &entry.state else {
                continue;
            };
            if glyphs.get(&codepoint) == Some(glyph) {
                continue;
            }
            let path = sources
                .path(variant, codepoint)
                .ok_or_else(|| format!("U+{codepoint:04X} has no source file"))?;
            fs::write(path, source::draw(glyph)).map_err(|e| format!("{path}: {e}"))?;
            changed += 1;
        }
        Ok::<(), String>(())
    };
    apply(None, &current.base, &review.base)?;
    for (name, entries) in &review.variants {
        let glyphs = current.variants.get(name).cloned().unwrap_or_default();
        apply(Some(name), &glyphs, entries)?;
    }
    println!("{changed} glyphs updated");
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

fn import_sfd(
    sfd: PathBuf,
    variants: Vec<(String, PathBuf)>,
    commit: &str,
    out: PathBuf,
) -> Result<(), String> {
    let mut provenance = vec![format!("Cozette glyph baseline, commit {commit}")];
    let mut read = |path: &PathBuf| {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        provenance.push(format!("sha256 {}  {}", sha256(&text), path.display()));
        sfd::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut baseline = GlyphSet {
        base: read(&sfd)?,
        ..GlyphSet::default()
    };
    for (name, path) in &variants {
        baseline.variants.insert(name.clone(), read(path)?);
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&out, baseline.to_text(&provenance))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: {} glyphs", out.display(), baseline.base.len());
    for (name, glyphs) in &baseline.variants {
        println!("  {name}: {} glyphs", glyphs.len());
    }
    Ok(())
}
