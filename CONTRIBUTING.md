# Contributing to Cozette

Found an ugly glyph, or missing one? You can fix that yourself! Every glyph in Cozette is
a small text file, and you can edit it right on GitHub, without installing anything.

If drawing isn't your thing, [an issue] that says which character and what's wrong with it
is just as welcome.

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

- `#` is a pixel, `.` is an empty spot.
- The two `|` bars mark the sides of the cell. The space between them is how wide the
  character is, here 6 pixels.
- One row has `+` instead of `|`. That's the baseline: letters stand on it, and only
  things like the hook of a `g` or a `,` go below.
- Pixels can go outside the bars. The hook of the Ƒ sticks out one pixel to the left,
  into the cell of the character before it.
- Every row has both bars, and they have to line up from top to bottom.

A line of text is 13 rows: 9 above the baseline row, the baseline row itself, and 3 below it.
Capital letters are usually 8 rows tall, and most lowercase letters are 6.

## Fixing a glyph

1. Find its file in [`glyphs`](./glyphs). Folders are named after Unicode blocks, and
   files start with the character's codepoint. If you don't know the codepoint,
   look the character up in [the character map](./img/charmap.txt), or press `t` on GitHub
   and type its name.
2. Click the pencil. GitHub offers to make a copy of the repo for you. Say yes.
3. Change some dots to `#`, or the other way round.
4. Click _Commit changes_, and then open a pull request. If you can, say why it's
   better now, or add a screenshot of where it bothered you.

## Adding a glyph

Say you want ⁎, the low asterisk. It's U+204E, so in the
[`glyphs/2000-general-punctuation`](./glyphs/2000-general-punctuation) folder click
_Add file → Create new file_, and call it `204E-low-asterisk.txt`:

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

Only the codepoint at the start of the file name matters to the font. The rest of the
name and the folder are there so that people can find things.

It often helps to start from a glyph that's already there. This one is the normal `*`,
moved down by three rows.

If your drawing has a mistake that keeps the font from building, like bars that don't line
up, the checks on your pull request will tell you which file and line it's in.

## How wide should it be?

As wide as Unicode says, because that's how much room terminals make for it:

- 6 pixels for most characters.
- 12 pixels for wide ones, like kanji, kana and most emoji.

It's fine if the ink doesn't fit. Leave the bars where they are and draw past them. Icons
do this a lot. Most programs just draw the rest on top of the next cell, so it works well
when a space comes after the icon.

You may still find glyphs in here that don't follow this, like accents that go on top of
other letters but have a cell of their own. Those are being sorted out, so please leave the
widths of existing glyphs alone unless that's what your pull request is about.

## Drawing blocks and mosaics

Some shapes have to fit together with the ones around them, and 6x13 doesn't
divide evenly. [This drawing](./img/mosaics-design.png) by [PhMajerus] shows how the cell
is split up for them.

## Variants

[`variants`](./variants) has a folder for each set of alternate glyphs, like
`crossed-seven`. They work the same way, but only hold the glyphs that are different. A
variant can only replace glyphs that the normal font has too.

## Trying it out on your computer

You need [Rust] 1.100 or newer. Run these from the folder you cloned the repo into:

| Command                                                           | What it does                                                             |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `cargo run --release -- build --format otb`                       | Builds `cozette.otb`. `--format ttf` gets you a vector font              |
| `cargo run --release -- build --all`                              | Builds everything that goes into a release, in `dist`                    |
| `cargo run --release -- verify dist`                              | Opens the built fonts again and compares every pixel to the text files   |
| `cargo run --release -- scan ~/.config`                           | Lists characters in your files that Cozette doesn't have. Add `-s` to see where |
| `cargo run --release -- images`                                   | Redraws the pictures and character lists in `img`                        |
| `cargo run --release -- changelog main`                           | Lists what you added, changed and removed since `main`, for the changelog |

If you change the code too, please run `cargo fmt --all`,
`cargo clippy --workspace --all-targets -- -D warnings` and
`cargo test --release --workspace` before you open a pull request.

## How review works

Every glyph gets looked at before it goes into the font. For a pull request with a few
glyphs that happens right there in the comments, and there's nothing else you need to do.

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

This one is for whoever makes releases:

1. Change `version` in `Cargo.toml`, and run `cargo run --release -- build --all`. That
   also updates `Cargo.lock`.
2. Run `cargo run --release -- images`.
3. Move everything under _Unreleased_ in `CHANGELOG.md` to the new version.
4. Commit, and push a tag that looks like `v.2.1.0`. GitHub builds the fonts, checks
   them, and publishes the release. If the tag doesn't match the version in
   `Cargo.toml`, it stops before that.

[an issue]: https://github.com/the-moonwitch/Cozette/issues/new
[rust]: https://rustup.rs/
[PhMajerus]: https://github.com/PhMajerus
