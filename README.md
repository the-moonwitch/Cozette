# Cozette

A bitmap programming font optimized for coziness.

[![GitHub release (latest by date)](https://img.shields.io/github/v/release/the-moonwitch/Cozette?logo=github&style=flat-square)](https://github.com/the-moonwitch/Cozette/releases/latest)
[![AUR version](https://img.shields.io/aur/version/cozette-otb?color=%231793d1&label=AUR&logo=arch-linux&logoColor=%23fff&style=flat-square)](https://aur.archlinux.org/packages/cozette-otb/)
![GitHub Workflow Status](https://img.shields.io/github/actions/workflow/status/the-moonwitch/Cozette/ci.yml?branch=main&logo=github&style=flat-square)
![GitHub All Releases](https://img.shields.io/github/downloads/the-moonwitch/Cozette/total?style=flat-square)
[![GitHub license](https://img.shields.io/github/license/the-moonwitch/Cozette?style=flat-square)](./LICENSE)

<p><picture>
  <source media="(prefers-color-scheme: light)" srcset="./img/sample-light.png">
  <img src="./img/sample.png" width="840" alt="Rust and APL code in a terminal, a moon made of braille, a small dashboard, pangrams in several languages, icons and emoji, all in Cozette">
</picture></p>

- [About Cozette](#about-cozette)
- [Installation](#installation)
  - [Which file do I need?](#which-file-do-i-need)
  - [Linux](#linux), [Mac](#mac), [Windows](#windows), [FreeBSD](#freebsd)
  - [Notes on specific applications](#notes-on-specific-applications)
- [Your own Cozette](#your-own-cozette)
- [Character map](#character-map)
- [Building](#building)
- [Recommended alternatives](#recommended-alternatives)
- [Contributors](#contributors)
- [License](#license--acknowledgements)

# About Cozette

Cozette is a 6x13px bitmap font (3px descent, 10px ascent, 8px cap height) based on
[Dina], which itself is based on [Proggy]. It's also heavily inspired by [Creep].
I absolutely adore Creep, and was using it up until I got a higher-DPI screen for
which it was slightly too small. That prompted me to make the bitmap font I always
wished existed: Cozette; a small-but-not-tiny bitmap font with great coverage of all
the glyphs _you_ might encounter in the terminal:

- Latin, Cyrillic, Greek, IPA and kana
- box drawing, blocks, braille and legacy computing symbols
- [APL](https://abrudz.github.io/APL386/), [BQN](https://mlochbaum.github.io/BQN/fonts.html) and [Uiua](https://www.uiua.org/)
- emoji
- Powerline and a lot of [Nerd Fonts]: all of `nf-pom`, some of `nf-seti`, `nf-dev` and
  `nf-weather`
- everything [starship], [powerlevel10k], [vim-airline], [bufferline.nvim],
  [ranger_devicons] and [maturin] use. If powerlevel10k doesn't work, try setting
  `POWERLEVEL9K_MODE` to `nerdfont-complete`.

I'm intentionally putting the emphasis on "you" - although Cozette already has all the
glyphs I've seen in my CLI tools so far, _you_ might find it's missing a glyph you wish
it had. If that's the case, _please [file an issue]_! You can also
[draw it yourself](./CONTRIBUTING.md), right here on GitHub.

The [CHANGELOG] has the latest news.

# Installation

### [You can get Cozette over at the Releases tab]!

## Which file do I need?

| File                    | Where to use it                                                |
| ----------------------- | -------------------------------------------------------------- |
| `cozette.otb`           | Linux and the BSDs. Use this one if you can!                   |
| `cozette_hidpi.otb`     | The same, twice as big                                         |
| `CozetteVector.ttf`     | macOS, Windows, VSCode and other programs without bitmap fonts |
| `CozetteVectorBold.ttf` | The bold to go with it                                         |
| `.otf`                  | If a program doesn't like the `.ttf`                           |
| `.woff2`                | Websites                                                       |
| `.bdf`                  | Older X11 programs and font tools                              |
| `.psf`                  | The Linux console. It only has room for 512 glyphs             |

Versions before 3.0.0 also came as `.fnt`, `.dfont` and `.woff`.

### Sizes

A bitmap font looks sharp at exactly one size and terrible at all the others. For
`cozette.otb` that's 13px, and for `cozette_hidpi.otb` it's 26px. Some programs ask for
points instead of pixels, and don't agree on how big a point is, so you may have to try
a few sizes.

`CozetteVector` is there for programs that can't use bitmap fonts. It scales, but every
OS smooths it differently, and it's often blurry. Multiples of 13px look best.
If Cozette looks awful on your system, you probably have the vector version: _please_
use the `.otb` if you can. Cozette is a bitmap font first and foremost, so issues with how
the vector version is rendered will almost certainly _not_ be fixed.

## Linux

Put `cozette.otb` in `~/.local/share/fonts` and run `fc-cache -f`. On Ubuntu you might
need to [specifically enable bitmap fonts].

There are packages for the `.otb`, both made by [ifreund]:

- Arch: [`cozette-otb`][an aur package] in the AUR, for example `yay -S cozette-otb`
- Void: [`font-cozette`](https://github.com/void-linux/void-packages/tree/master/srcpkgs/font-cozette), with `sudo xbps-install font-cozette`

There's also one for Gentoo.[^unverified]

## Mac

Open `CozetteVector.ttf` and `CozetteVectorBold.ttf` with Font Book. The `.otf` files
look the same, so you don't need both. There's also a Homebrew package.[^unverified]

## Windows

Open `CozetteVector.ttf` and `CozetteVectorBold.ttf` and choose _Install_.

## FreeBSD

[laxul] made a [port] for the `.otb`. Use `pkg install cozette`, or build it in
`/usr/ports/x11-fonts/cozette`.

## Other BSD / Solaris / Haiku / Other

You know what you're doing. There's also a pkgsrc package.[^unverified]

[^unverified]: [Homebrew](https://formulae.brew.sh/cask/font-cozette),
    [pkgsrc](https://pkgsrc.se/fonts/cozette) and
    [Gentoo](https://github.com/repomansez/cute-overlay/tree/master/media-fonts/cozette) have
    third-party packages that we haven't checked or tested. They may be out of date.

## Notes on specific applications

### Dmenu, urxvt and other Xft programs

In versions before 3.0.0, `cozette.otb` gave every character a width of 7 pixels, which
put the letters too far apart. Since 3.0.0, the width is 6 pixels, or 12 for wide
characters. If you added an offset to compensate, remove it when you update.

If the spacing is still off, try `Cozette-<size>` as the font name, e.g. `Cozette-8`.

### VSCode

VSCode doesn't support bitmap fonts, so use CozetteVector.

In versions before 3.0.0, the letters in the terminal could be too close together at font
size 13, unless `terminal.integrated.letterSpacing` was `1`. Since 3.0.0, `0` (the
default) should work.

### Kitty

> `if you like bitmap fonts, kitty is not for you.`

According to its author, `kitty` [doesn't, and never will, support bitmap fonts](https://github.com/kovidgoyal/kitty/issues/97#issuecomment-373970232).
If you _really_ want to get Cozette working:

- [4e554c4c](https://github.com/4e554c4c) made [an AUR package](https://aur.archlinux.org/packages/kitty-bitmap/)
  for a patched `kitty`. You can also apply [the patch](https://aur.archlinux.org/cgit/aur.git/tree/Allow-bitmap-fonts.patch?h=kitty-bitmap) yourself.
- You can try [this trick](https://github.com/kovidgoyal/kitty/issues/97#issuecomment-579094656):
  set Cozette's `spacing` to 100 and `scalable` to `true` in `fontconfig`.
- You can use a terminal emulator for which _not rendering fonts_ isn't a design
  principle. I cannot recommend [alacritty](https://github.com/alacritty/alacritty/) enough.

Many thanks to everyone in [#18](https://github.com/the-moonwitch/Cozette/issues/18), especially
to Luflosi, who brought up flipping the `allow_bitmapped_fonts` flag in
[their fork](https://github.com/Luflosi/kitty/commit/e645e0b5ed084c2c57ecfb8acafc07e76f5717bb).

# Your own Cozette

<p><picture>
  <source media="(prefers-color-scheme: light)" srcset="./img/styles-light.png">
  <img src="./img/styles.png" width="516" alt="The same text in regular, in bold, with ligatures, and with a crossed seven, slashed zero, empty zero and double-story a and g">
</picture></p>

You can build Cozette with ligatures or other shapes for 7, 0, a and g, in bold, bigger, or with
only the characters you need. Install [Rust] 1.100 or newer, clone this repo and run one of these:

```console
$ cargo run --release -- build --format otb --alternate crossed-seven --alternate slashed-zero
$ cargo run --release -- build --format ttf --ligatures
$ cargo run --release -- build --format ttc
$ cargo run --release -- build --format otb --scale 3
$ cargo run --release -- build --format flf
$ cargo run --release -- build --format woff2 --ranges 0020-024F,2500-257F --no-icons
```

The alternates are `crossed-seven`, `slashed-zero`, `empty-zero` and `double-story`.
The `.ttc` has regular and bold in one file. The last command makes a small web font with
only the Unicode ranges you list. `cargo run --release -- build --help` shows all the options.

`--scale 3` turns every pixel into a 3x3 block. The font is called Cozette3x, its file is
`cozette_3x.otb`, and it looks sharp at 39px. `.otb`, `.bdf`, `.psf` and
`.flf` go up to 9. A `.psf` with a scale above 2 needs Linux 6.3 and kbd 2.6 or newer.

`--format flf` makes `cozette.flf`, a font for [FIGlet] and [TOIlet]. They print text as big
letters made of smaller characters:

```console
$ figlet -f ./cozette.flf -C utf8 "Hello, Cozette!"
$ toilet -d . -f cozette "Hello, Cozette!"
```

`-C utf8` is for everything that isn't plain ASCII. The letters are made of octants, which are
new in Unicode 16. Cozette has them, and some terminals draw them without a font. If you see
boxes or question marks instead, add `--scale 2`. `cozette_hidpi.flf` has bigger letters and only
uses `▀`, `▄` and `█`.

In versions before 3.0.0, the crossed seven was a separate download.

## The website

[cozette.moonwit.ch](https://cozette.moonwit.ch) builds the same fonts in your browser, and
you can try Cozette and edit glyphs there too.

To run it on your computer, you'll also need [mise] (to install [bun]) and Rust's
WebAssembly target. From the root of the repo:

```console
$ rustup target add wasm32-unknown-unknown
$ mise install
$ mise exec -- bun install --cwd site
$ mise exec -- bun run --cwd site dev
```

# Character map

<p><picture>
  <source media="(prefers-color-scheme: light)" srcset="./img/characters-light.png">
  <img src="./img/characters.png" width="780" alt="Every glyph in Cozette, in groups like latin, arrows, emoji and icons">
</picture></p>

To copy a character, use [the text version](./img/charmap.txt).

<details>
<summary>Show the map with codepoints</summary>

<p><picture>
  <source media="(prefers-color-scheme: light)" srcset="./img/charmap-light.png">
  <img src="./img/charmap.png" width="780" alt="Every glyph in Cozette, in tables with 16 codepoints in a row">
</picture></p>

</details>

# Building

All you need is [Rust] 1.100 or newer. Clone this repo and run

```console
$ cargo run --release -- build --all
```

You'll find all the release files in `dist`. If you use Nix, `nix build` works too, and
`nix develop` gets you a shell with everything you need to work on the font.

You don't need to build Cozette to change a glyph. Each one is a text file
in `glyphs`. See [CONTRIBUTING](./CONTRIBUTING.md) for how to edit one on
GitHub and what the other commands do.

# Recommended alternatives

Cozette is, intentionally, a very small font. If neither the base nor the
[HiDpi](#which-file-do-i-need) version fit your needs, you can
[build a bigger one](#your-own-cozette). You might also want to look at some
other bitmap fonts with extra glyphs. A couple of my favorites are
[Tamzen](https://github.com/sunaku/tamzen-font/)
and [Envypn](https://github.com/Sorixelle/envypn-powerline). You might also
find the [Tecate/bitmap-fonts repo](https://github.com/Tecate/bitmap-fonts)
useful.

# Contributors

Massive thanks to [ym1234] for helping me figure out how to make the font tables behave nicely.

Cozette includes contributions from:

- [autumn]
- [cpkio]
- [dariof4]
- [klinegareth]
- [sungodmoth]
- [yoshiyoshyosh]
- [bluetoad07]
- [PhMajerus]
- [theridane]
- [jthillard]
- [breitnw]
- [kachick]
- [Eejit43]
- [WhyNotHugo]
- [Mogwump]
- [estradiol enantate]

# License & Acknowledgements

Cozette is licensed [MIT] 💜

Cozette was drawn in [FontForge] for its first six years, and its builds used [bdfscale](https://github.com/philj56/bdfscale) by [philj56](https://github.com/philj56) and [Bits'N'Picas](https://github.com/kreativekorp/bitsnpicas) by [Kreative Software](https://github.com/kreativekorp). Thank you!

[dina]: https://www.dcmembers.com/jibsen/download/61/
[proggy]: https://github.com/bluescan/proggyfonts
[creep]: https://github.com/romeovs/creep
[file an issue]: https://github.com/the-moonwitch/Cozette/issues/new
[nerd fonts]: https://www.nerdfonts.com/
[you can get cozette over at the releases tab]: https://github.com/the-moonwitch/Cozette/releases
[ifreund]: https://github.com/ifreund
[an aur package]: https://aur.archlinux.org/packages/cozette-otb/
[specifically enable bitmap fonts]: https://bugs.launchpad.net/ubuntu/+source/fontconfig/+bug/1560114
[changelog]: ./CHANGELOG.md
[vim-airline]: https://github.com/vim-airline/vim-airline/
[ranger_devicons]: https://github.com/alexanderjeurissen/ranger_devicons
[starship]: https://starship.rs/
[fontforge]: https://fontforge.org/en-US/
[powerlevel10k]: https://github.com/romkatv/powerlevel10k/
[rust]: https://rustup.rs/
[mise]: https://mise.jdx.dev/
[bun]: https://bun.sh/
[figlet]: http://www.figlet.org
[toilet]: http://caca.zoy.org/wiki/toilet
[mit]: ./LICENSE
[ym1234]: https://github.com/ym1234
[autumn]: https://github.com/auctumnus
[cpkio]: https://github.com/cpkio
[yoshiyoshyosh]: https://github.com/yoshiyoshyosh
[klinegareth]: https://github.com/klinegareth
[dariof4]: https://github.com/dariof4
[laxul]: https://github.com/laxul
[sungodmoth]: https://github.com/sungodmoth
[bluetoad07]: https://github.com/bluetoad07
[PhMajerus]: https://github.com/PhMajerus
[theridane]: https://github.com/theridane
[jthillard]: https://github.com/jthillard
[breitnw]: https://github.com/breitnw
[kachick]: https://github.com/kachick
[Eejit43]: https://github.com/Eejit43
[WhyNotHugo]: https://github.com/WhyNotHugo
[Mogwump]: https://github.com/Mogwump
[estradiol enantate]: https://en.wikipedia.org/wiki/Estradiol_enantate
[port]: https://cgit.freebsd.org/ports/tree/x11-fonts/cozette
[maturin]: https://github.com/PyO3/maturin
[bufferline.nvim]: https://github.com/akinsho/bufferline.nvim
