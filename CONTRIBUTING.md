# Contributing to Cozette

If Cozette is missing a character you use, or you don't like the way it's drawn, please
[open an issue][an issue]! Include the character itself if you can, and say what's wrong.

If you'd like to draw it yourself, you can do that right here on GitHub. Each glyph
is a text file. You don't need to install anything.

## What a glyph looks like

This is Ƒ, from `glyphs/0180-latin-extended-b/0191-latin-capital-letter-f-with-hook.txt`:

```
.|......|
.|......|
.|.#####|
.|.#....|
.|.#....|
.|.####.|
.|.#....|
.|.#....|
.|.#....|
.+.#....+
.|.#....|
.|.#....|
#|#.....|
```

`#` is a pixel and `.` is a blank. Count the spots between the two `|`s and you get
the width of the character, in this case 6 pixels. Now look at the bottom row.
The hook on the Ƒ sticks out one pixel to the left, into the previous character's cell.

The bars have to line up all the way down. On the baseline, replace them with `+`.
That's the row most letters stand on. The tail of a `g`, for example, hangs below it.

Of the 13 rows in a line of text, 9 are above the baseline, one is the baseline
and 3 are below it. Capitals are usually 8 pixels tall and lowercase letters 6.

## Fixing a glyph

1. Press `t` on GitHub and start typing the character's name or codepoint (`0191` for Ƒ).
   You can look up the codepoint in [the character map](./img/charmap.txt), or browse
   [`glyphs`](./glyphs) by Unicode block.
2. Open the file and click the pencil. If GitHub asks you to fork the repo (make your
   own copy), say yes.
3. Change some dots to `#`, or the other way around.
4. Click _Commit changes_ and open a pull request. A line about what bothered you
   or a screenshot of the glyph where you ran into it helps a lot.

## Adding a glyph

Say you want ⁎, the low asterisk. It's U+204E, in the General Punctuation block.
Go to [`glyphs/2000-general-punctuation`](./glyphs/2000-general-punctuation), click
_Add file → Create new file_ and name it `204E-low-asterisk.txt`.

It's often easiest to copy a similar glyph. Here's the regular `*` moved down three rows:

```
|......|
|......|
|......|
|......|
|......|
|......|
|......|
|..#.#.|
|...#..|
+.#####+
|...#..|
|..#.#.|
|......|
```

The font only cares about the `204E` at the start of the file name. The rest of
the name and the folder are there so people can find it.

Commit the file and open a pull request as above. If the font won't build because,
say, two bars don't line up, the checks on the pull request will point you to the
file and line.

## How wide should it be?

Your terminal decides how many cells a character gets. Terminals don't all agree,
so Cozette goes by [Ghostty]'s widths. Here's how many pixels to put between the bars:

- **6** for most characters.
- **12** for wide characters like kanji, kana and most emoji.
- **6 or 12** for icons and symbols like ① and ☁. Ghostty gives them one cell,
  but if there's a space after them they can use that cell too.
- **0** for combining accents. Put the bars right next to each other (`||` or `++`)
  and draw the accent to their left, over the previous letter.

A pixel sticking out past the bars is fine (see Ƒ). Any more and your terminal may
cut it off or draw it over the next character. Moving the bars farther apart won't
get you another cell.

If you're not sure which width to use, the checks on your pull request will tell
you if you guessed wrong. You can also run `cargo run --release -- lint` yourself.
If you really can't fit the drawing in the space you have, add the codepoint to
[`width-exceptions.txt`](./width-exceptions.txt) and say why.

## Drawing blocks and mosaics

How do you draw half a block when the block is 13 pixels tall?
[PhMajerus]'s [diagram](./img/mosaics-design.png) shows where to split the cell
so the pieces line up.

## Variants

Each folder in [`variants`](./variants) contains replacements for glyphs in the
regular font. For example, `crossed-seven` only needs files for the glyphs that
have a 7 in them. You can't add a new character to a variant alone.

For bold, the build normally makes each stroke a pixel wider. If that makes a
mess of your glyph, put a hand-drawn version in `variants/bold`. The bold font
will use it as is.

## Ligatures

The arrow for `->` lives in [`ligatures`](./ligatures). Its file is called
`002D-003E-arrow.txt` after the codepoints for `-` and `>`, in that order.
Use uppercase hex and allow 6 pixels per character (12 for `->`). Keep all
the pixels between the bars.

Build with `--ligatures` to include them. Another operator character on either
side stops the ligature from forming, so `->>` and `<=>` stay as they are.

## Trying it out on your computer

Install [Rust] 1.100 or newer and clone the repo. From the top of the repo:

| Command                                                           | What it does                                                             |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `cargo run --release -- build --format otb`                       | Builds `cozette.otb`. `--format ttf` gets you a vector font              |
| `cargo run --release -- build --all`                              | Builds everything that goes into a release, in `dist`                    |
| `cargo run --release -- verify dist`                              | Opens the built fonts again and compares every pixel to the text files   |
| `cargo run --release -- lint`                                     | Checks glyph widths and overhangs                                        |
| `cargo run --release -- scan ~/.config`                           | Lists characters in your files that Cozette doesn't have. Add `-s` to see where |
| `cargo run --release -- images`                                   | Redraws the pictures and character lists in `img`                        |
| `cargo run --release -- changelog main`                           | Lists what you added, changed and removed since `main`, for the changelog |
| `cargo run --release -- preview main --png new.png`               | Draws every glyph that's different from `main`, before and after         |

If you change the code too, please run `cargo fmt --all`,
`cargo clippy --workspace --all-targets -- -D warnings` and
`cargo test --release --workspace` before you open a pull request.

## How review works

Every glyph gets looked at before it goes into the font. For a pull request with a few
glyphs that happens right there in the comments, and there's nothing else you need to do. The
_Checks_ of your pull request also have a summary that shows every glyph you changed, before
and after.

For big batches of changes there's a review page, which shows each glyph before and
after, alone and next to other text:

```console
$ cargo run --release -- review serve
```

It keeps track in the `review` folder. `baseline.txt` is how the font looked when it moved
from FontForge to text files, and `glyphs.tsv` has a decision for every glyph in it.
`review apply` puts the approved changes into `glyphs` and `variants`, and `review check` complains
about everything that's undecided or was changed without being approved. Please don't
edit either file by hand.

## Making a release

1. Change `version` in `Cargo.toml` and the `RELEASED` date in
   `crates/cozette-core/src/font.rs`, and run `cargo run --release -- build --all`. That
   also updates `Cargo.lock`.
2. Run `cargo run --release -- images`.
3. Move everything under _Unreleased_ in `CHANGELOG.md` to the new version.
4. Commit the changes and push a tag like `v.2.1.0` (including the dot after the `v`).
   GitHub checks the tag against the version in `Cargo.toml`. If they match, it
   builds and checks the fonts, then publishes the release.

[an issue]: https://github.com/the-moonwitch/Cozette/issues/new
[ghostty]: https://ghostty.org/
[rust]: https://rustup.rs/
[PhMajerus]: https://github.com/PhMajerus
