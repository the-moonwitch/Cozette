//! Runs `cozette preview` in a small git repo of its own.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const DOT: &str = "|......|\n+#.....+\n|......|\n";
const DASH: &str = "|......|\n+.####.+\n|......|\n";
const WIDE: &str = "|............|\n+..########..+\n|............|\n";
const MARK: &str = "..#.||\n....++\n";

fn repo(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for folder in ["glyphs/a", "variants/alt", "ligatures"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    git(&root, &["init", "--quiet"]);
    root
}

/// Without anyone's own settings, which could ask for a signature.
fn git(root: &Path, args: &[&str]) {
    let identity = ["-c", "user.name=test", "-c", "user.email=test@localhost"];
    let status = Command::new("git")
        .args(identity)
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", root.join("no-config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(status.success(), "{args:?}");
}

fn commit(root: &Path) {
    git(root, &["add", "--all"]);
    git(root, &["commit", "--quiet", "--message", "test"]);
}

fn preview(root: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_cozette"))
        .args(["preview", "HEAD", "--png", "preview.png"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn shows_before_and_after_without_breaking_the_markdown() {
    let root = repo("preview");
    let write = |path: &str, text: &str| fs::write(root.join(path), text).unwrap();
    write("glyphs/a/0060-grave.txt", DOT);
    write("glyphs/a/0061-a.txt", DOT);
    write("glyphs/a/F0079-md-battery.txt", DOT);
    commit(&root);
    assert_eq!(preview(&root), "No glyphs changed.\n");
    assert!(!root.join("preview.png").exists());

    write("glyphs/a/0060-grave.txt", WIDE);
    fs::remove_file(root.join("glyphs/a/F0079-md-battery.txt")).unwrap();
    write("glyphs/a/0301-acute.txt", MARK);
    write("glyphs/a/202E-override.txt", DASH);
    // Anyone can call a file whatever they like.
    write("glyphs/a/E000-`@everyone` <img> [x](y).txt", DASH);
    write("variants/alt/0061-a.txt", DASH);
    let expected = "\
## Glyphs

4 added, 1 changed, 1 removed

### Added

**U+0301** `◌\u{301}` COMBINING ACUTE ACCENT, 0 pixels wide

```
▀ ││
```

**U+202E** RIGHT-TO-LEFT OVERRIDE, 6 pixels wide

```
│ ▄▄▄▄ │
```

**U+E000** everyone img xy, 6 pixels wide

```
│ ▄▄▄▄ │
```

**U+0061** `a` LATIN SMALL LETTER A, 6 pixels wide, in alt

```
│ ▄▄▄▄ │
```

### Changed

**U+0060** `` ` `` GRAVE ACCENT, 6 → 12 pixels wide

```
before     after
│▄     │   │  ▄▄▄▄▄▄▄▄  │
```

### Removed

**U+F0079** md-battery, 6 pixels wide

```
│▄     │
```

";
    // Every drawing has the empty rows of a whole line of text, which aren't interesting here.
    let is_empty = |line: &&str| line.contains('│') && !line.contains(['▀', '▄']);
    let output = preview(&root);
    let shown = |text: &str| {
        let lines = text.lines().filter(|line| !is_empty(line));
        lines.collect::<Vec<_>>().join("\n")
    };
    assert_eq!(shown(&output), shown(expected), "{output}");
    assert_eq!(
        output.lines().filter(|line| line.contains('│')).count(),
        6 * 7
    );
    let picture = fs::read(root.join("preview.png")).unwrap();
    assert!(picture.starts_with(b"\x89PNG"));
}
