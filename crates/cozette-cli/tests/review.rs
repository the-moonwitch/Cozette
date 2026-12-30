//! Runs `cozette review apply` in a small checkout of its own.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const OLD: &str = ".|......|\n.+.####.+\n";
const DRAWN: &str = "6 1 0 5 F8";
/// How `DRAWN` looks at the full line height.
const ROW: &str = "+.#####+";

fn checkout(name: &str, files: &[&str], review: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for folder in ["glyphs", "ligatures", "variants", "review"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, OLD).unwrap();
    }
    fs::write(root.join("review/glyphs.tsv"), review).unwrap();
    root
}

fn apply(root: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_cozette"))
        .args(["review", "apply"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Every glyph file, with whether it still has its old drawing.
fn drawings(root: &Path) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let mut folders = vec![root.join("glyphs"), root.join("variants")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            assert!(text == OLD || text.contains(ROW), "{text}");
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            found.push((name.replace('\\', "/"), text == OLD));
        }
    }
    found.sort();
    found
}

#[test]
fn only_approved_changes_reach_the_files() {
    let review = format!(
        "\
0041\tA\tapproved\t{DRAWN}\t0\t-\t-
0042\tB\tapproved\tremove\t0\t-\t-
0043\tC\tapproved\t{DRAWN}\t0\t-\t-
0044\tD\tproposed\tremove\t0\t-\t-
0045\tE\trejected\tremove\t1\t-\t-
0046\tF\tproposed\t{DRAWN}\t0\t-\t-
0047\tG\trejected\t{DRAWN}\t1\t-\t-
E0A0\t\u{E0A0}\tapproved\t{DRAWN}\t0\t-\t-
[alt]
0041\tA\tapproved\tremove\t0\t-\t-
0042\tB\tapproved\t{DRAWN}\t0\t-\t-
[brand-new]
0041\tA\tapproved\t{DRAWN}\t0\t-\t-
"
    );
    let root = checkout(
        "review-apply",
        &[
            // A name someone picked by hand has to survive a redraw.
            "glyphs/0000-basic-latin/0041-my-a.txt",
            "glyphs/0000-basic-latin/0042-latin-capital-letter-b.txt",
            "glyphs/0000-basic-latin/0044-latin-capital-letter-d.txt",
            "glyphs/0000-basic-latin/0045-latin-capital-letter-e.txt",
            "variants/alt/0000-basic-latin/0041-latin-capital-letter-a.txt",
        ],
        &review,
    );
    let output = apply(&root);
    let expected = [
        ("glyphs/0000-basic-latin/0041-my-a.txt", false),
        (
            "glyphs/0000-basic-latin/0043-latin-capital-letter-c.txt",
            false,
        ),
        (
            "glyphs/0000-basic-latin/0044-latin-capital-letter-d.txt",
            true,
        ),
        (
            "glyphs/0000-basic-latin/0045-latin-capital-letter-e.txt",
            true,
        ),
        ("glyphs/E000-private-use-area/E0A0.txt", false),
        (
            "variants/alt/0000-basic-latin/0042-latin-capital-letter-b.txt",
            false,
        ),
        (
            "variants/brand-new/0000-basic-latin/0041-latin-capital-letter-a.txt",
            false,
        ),
    ];
    assert_eq!(
        drawings(&root),
        expected.map(|(path, old)| (path.to_owned(), old))
    );
    assert!(output.contains("added glyphs/E000-private-use-area/E0A0.txt\n"));
    assert!(output.ends_with("1 glyphs redrawn, 4 added, 2 removed\n"));

    // Nothing is left to do the second time.
    assert_eq!(apply(&root), "0 glyphs redrawn, 0 added, 0 removed\n");
}
