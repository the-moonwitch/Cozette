mod sfd;

use std::{fs, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use cozette_core::baseline::Baseline;
use sha2::{Digest, Sha256};

#[derive(Parser)]
#[command(name = "cozette", about = "Builds and checks the Cozette font")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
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

fn parse_variant(arg: &str) -> Result<(String, PathBuf), String> {
    let (name, path) = arg.split_once('=').ok_or("expected name=path")?;
    Ok((name.to_owned(), path.into()))
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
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

fn sha256(text: &str) -> String {
    Sha256::digest(text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
    let mut baseline = Baseline {
        base: read(&sfd)?,
        ..Baseline::default()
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
