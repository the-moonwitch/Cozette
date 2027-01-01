# Cozette

A bitmap font. Every glyph is a text file, and a Rust command line tool builds all the font formats
from them. [CONTRIBUTING.md](./CONTRIBUTING.md) explains the drawing format, glyph widths, variants,
ligatures and releases. Read it before you touch a glyph.

## Where things are

- `glyphs/<block>/<codepoint>-<name>.txt`: the font. Only the codepoint counts, the rest is for people.
- `variants/bold`: bold glyphs that are drawn by hand. The others are made from the regular ones.
- `variants/*`: other shapes people can build with, like `crossed-seven`. Folders that end in `-bold`
  have their hand-drawn bold glyphs.
- `ligatures`: one drawing per ligature, named after all of its codepoints.
- `width-exceptions.txt`: glyphs `lint` lets through, and why.
- `psf-subset.txt`: what goes into the Linux console font, 512 glyphs at most.
- `groups.txt`: how glyphs are grouped in `img/characters.png` and on the website.
- `crates/cozette-core`: reads the drawings and writes every format.
- `crates/cozette-verify`: reads built fonts back and compares them with the drawings. It has its own
  parsers, so a mistake in a writer can't hide in the reader. Don't share parsing code with core.
- `crates/cozette-cli`: the `cozette` command.
- `crates/cozette-wasm` and `site`: the website. It builds fonts in the browser with the same code.

## Commands

Run them from the repo root.

```console
$ cargo fmt --all
$ cargo clippy --release --workspace --all-targets -- -D warnings
$ cargo test --release --workspace
$ cargo run --release -- lint
$ cargo run --release -- build --all
$ cargo run --release -- verify dist
```

- Changed a glyph: `lint`, `build --all` and `verify dist`. Use `preview main --png new.png` to look at it.
- Changed Rust code: all of the above.
- Changed the website, `cozette-core`, `cozette-wasm` or `groups.txt`: the website's checks too.

The website needs the `wasm32-unknown-unknown` target and the bun version in `mise.toml`:

```console
$ mise exec -- bun install --cwd site
$ mise exec -- bun run --cwd site check
$ mise exec -- bun run --cwd site test
$ mise exec -- bun run --cwd site dev
```

`test` builds the site and runs it in Chromium. `dev` only picks up changes in `site`, so restart it
after changing glyphs or Rust code.

Leave out `-p cozette-cli`. It turns off dependency features the other crates use, so cargo
compiles the dependencies twice.

## Rules

- How a glyph looks is the maintainer's decision. Don't redraw, add or remove glyphs unless that's the
  task, and show a before and after when you do.
- Don't add a width exception to make `lint` pass. Redraw the glyph, or ask.
- Widths follow Ghostty. `crates/cozette-core/src/width/ghostty.rs` is generated, so don't edit it.
- The same drawings and options have to give the same bytes on every machine and in the browser. No
  timestamps, no platform math, no hash map order.
- Font names, style names and metrics end up in people's configs. Changing them is a breaking change
  and needs a line in the changelog.
- In `img`, only `sample.txt`, `styles.txt` and `mosaics-design.png` are made by hand. Everything else
  comes from `cargo run --release -- images`. Run it before a release, not for every glyph.
- Built fonts are never committed.
- Add changes people will notice to _Unreleased_ in `CHANGELOG.md`. For glyphs, `changelog main` writes
  the list.
- Write docs, comments and error messages in short, plain sentences. Say what something does and leave
  out the history.
- Don't push, tag or publish unless you're asked to. A `v.*` tag publishes a release.
