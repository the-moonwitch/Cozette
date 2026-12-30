# Cozette

[![GitHub release (latest by date)](https://img.shields.io/github/v/release/the-moonwitch/Cozette?logo=github&style=flat-square)](https://github.com/the-moonwitch/Cozette/releases/latest)
[![AUR version](https://img.shields.io/aur/version/cozette-otb?color=%231793d1&label=AUR&logo=arch-linux&logoColor=%23fff&style=flat-square)](https://aur.archlinux.org/packages/cozette-otb/)
![GitHub Workflow Status](https://img.shields.io/github/actions/workflow/status/the-moonwitch/Cozette/ci.yml?branch=main&logo=github&style=flat-square)
![GitHub All Releases](https://img.shields.io/github/downloads/the-moonwitch/Cozette/total?style=flat-square)
[![GitHub license](https://img.shields.io/github/license/the-moonwitch/Cozette?style=flat-square)](./LICENSE)

![Cozette](./img/sample.png)

A bitmap programming font optimized for coziness.

![Cozette in Nvim](./img/vim.png)

# Contents

- [About Cozette](#about-cozette)
- [Installation](#installation)
  - [Variants and Sizes](#variants-and-sizes)
  - [Your own Cozette](#your-own-cozette)
  - [Linux](#linux)
  - [Mac](#mac)
  - [Windows](#windows)
  - [Notes on specific applications](#notes-on-specific-applications)
    - [Dmenu](#dmenu)
    - [VSCode, general GUI applications](#vscode-general-gui-applications)
    - [Kitty](#kitty)
- [Roadmap](#roadmap)
- [Recommended alternatives](#recommended-alternatives)
- [Character map](#character-map)
- [Building](#building)
- [Contributors](#contributors)
- [License](#license--acknowledgements)

# About Cozette

Cozette is a 6x13px (bounding box; average 5px character width, 3px
descent, 10px ascent, 8px cap height) bitmap font based on [Dina], which
itself is based on [Proggy].
It's also heavily inspired by [Creep]. I absolutely adore Creep, and was
using it up until I got a higher-DPI screen for which it was slightly too
small. That prompted me to make the bitmap font I always wished existed:
Cozette; a small-but-not-tiny bitmap font with great coverage of all the
glyphs _you_ might encounter in the terminal:

![glyphs in Cozette](./img/characters.png)

I'm intentionally putting the emphasis on "you" - although Cozette already
has all the glyphs I've seen in my CLI tools so far, _you_ might find it's
missing a glyph you wish it had. If that's the case, _please [file an issue]_,
or [draw it yourself](./CONTRIBUTING.md) - it's one small text file!
It's an important goal for Cozette to be a useful bitmap alternative to
[Nerd Fonts].

A nicer character map that includes the codepoints can be found at
[the bottom of this README]!

# Installation

### [You can get Cozette over at the Releases tab]!

## Variants and Sizes

Cozette is distributed in three main variants: normal and hi-dpi (upscaled 2x) bitmaps,
and vectors (regular and bold).

| Format           | What it's for                                                         |
| ---------------- | --------------------------------------------------------------------- |
| `.otb`           | Bitmaps for Linux and the BSDs. If this works for you, use this one   |
| `.ttf`, `.otf`   | Vectors for everywhere else: macOS, Windows, GUI apps without bitmaps |
| `.woff2`         | Vectors for websites                                                  |
| `.bdf`           | Bitmaps for old X11 programs and for other font tools                 |
| `.psf`           | The Linux console. It can only hold 512 glyphs, so it's a selection   |

The `.fnt`, `.dfont` and `.woff` files from older releases are gone.

Font scaling varies wildly from system to system, and sometimes even from
program to program and font format to format. On my system (Linux), `cozette.otb`
looks right at 13pts; `cozette_hidpi.otb` looks right at 26pts and downscales 
quite elegantly to 10pts; `CozetteVector` doesn't look right at any size (technically,
it will look right specifically at 9.4pts on a 100dpi screen on Linux, but pixel-perfect
bitmap fonts are a massive headache, treated differently by every OS, that I'm not quite sure how to solve)

Bitmap fonts are, effectively, just that - bitmaps. They scale terribly, but
look nice and sharp (and pixel-perfect) at one specific point
size. Vector fonts scale well, but in this case, might look ugly at
smaller point sizes because of antialiasing issues and the like.

<h3>NOTE:</h3>
The vector formats (`CozetteVector`) are provided as a compatibility feature.
Rendering of vectorized bitmap-like fonts is <em>terrible</em> on virtually all operating systems.
  
If Cozette looks awful on your system, you probably have a vector version.
<em>Please</em> use the bitmap formats (`.otb`) if you can.

Issues with vector formats will almost certainly <em>not</em> be fixed or 
addressed; Cozette is a bitmap font first and foremost, and building a
bitmap font that builds from a single source and looks good both in its intended,
bitmap font as well as as the auto-vectorized format, on every OS, seems to be an unsolved problem. 

### Your own Cozette

Want a crossed seven? Ligatures? No emoji? Only the characters you use, to keep a web font small?
There are no separate downloads for that anymore, but you can build exactly the
font you want. All you need is [Rust]:

```console
$ cargo run --release -- build --format otb --alternate crossed-seven
$ cargo run --release -- build --format ttf --ligatures
$ cargo run --release -- build --format woff2 --ranges 0020-024F,2500-257F --no-icons
```

`cargo run --release -- build --help` lists all the options. This repo also has a website
that builds the same fonts in your browser. It isn't online yet, but you can
[run it yourself](#the-website).

### Linux

The preferred format is `.otb`. If a program can't deal with bitmap fonts at all, there's
`CozetteVector.ttf`. To install the font, just throw it in your fonts directory
(you probably want to follow your distro's instructions). On Ubuntu you might need to
[specifically enable bitmap fonts].

**If you're on Void**, [ifreund] made [a Void package](https://github.com/void-linux/void-packages/tree/master/srcpkgs/font-cozette) for the .otb! Install it
using XBPS:

```
$ sudo xbps-install font-cozette
```

**If you're on Arch**, [ifreund] made [an AUR package] for the .otb! Install it
using your AUR helper of choice:

```
$ yay -S cozette-otb
```

Or, if you're not using an AUR helper:

```
$ git clone https://aur.archlinux.org/cozette-otb.git
$ cd cozette-otb
$ makepkg -si
```

### Mac

Download `CozetteVector.ttf` or `CozetteVector.otf` and install it with `Font Book.app`.
One of them is enough, they look the same. The bitmap `.dfont` is no longer made.

### Windows

Grab `CozetteVector.ttf`, and `CozetteVectorBold.ttf` if you want bold. If you want to
get the bitmap versions to work,
[follow the instructions from here].

### FreeBSD

[laxul] made a [port] for the `.otb`!

* pkg: `pkg install cozette`
* ports: `cd /usr/ports/x11-fonts/cozette; make install clean`

### Other BSD / Solaris / Haiku / Other

You know what you're doing.

### Notes on specific applications

#### Dmenu

`dmenu` (and reportedly some other applications, like `urxvt`) seems slightly
fucky when it comes to dealing with font spacing. I cannot tell if this is an
issue with Cozette specifically or with the font rendering in those
applications, but they seem to pull the font spacing from your system's default
monospace font for whatever reason. If setting Cozette as your system default
is not an option (I don't recommend it, a lot of applications have problems
with bitmap fonts), try using `Cozette-<size>` as the font name, ie.
`Cozette-8`.

#### VSCode, general GUI applications

VSCode and a lot of other GUI applications don't support bitmap fonts, so you
will want to use CozetteVector there. In applications that do support bitmap
fonts, you will want to use the normal, bitmap Cozette (unless it's too
small for you, in which case, CozetteVector scales better).

#### VSCode Letter Spacing

Sometimes the font might render without proper space betweening the characters (font size set to 13):

![vscode-before-letterspacing](https://github.com/user-attachments/assets/a26eab50-a92e-4a9d-b72f-bbdfcd8b7be7)

To fix this you need to set (in your settings):
- terminal.integrated.letterSpacing to 1

![vscode-settings-fix-incorrect-letterspacing](https://github.com/user-attachments/assets/1936c07a-f45b-4476-8d49-bd489ff9b9ae)

After that your terminal should look like this (font size set to 13):

![vscode-after-letterspacing](https://github.com/user-attachments/assets/dbd9e722-8503-45cd-aac3-c8fcc9fc2c1e)

_Note: VSCode also provides the option editor.letterSpacing which adjusts the spacing for the file editor._

#### Kitty

**[4e554c4c](https://github.com/4e554c4c) made [an AUR package for `kitty` patched to support bitmap fonts](https://aur.archlinux.org/packages/kitty-bitmap/).**

> `if you like bitmap fonts, kitty is not for you.`

**According to its author, `kitty` [doesn't, and never will, support bitmap fonts](https://github.com/kovidgoyal/kitty/issues/97#issuecomment-373970232)**.

If you _really_ want to get Cozette working, you can try the [AUR package mentioned above](https://aur.archlinux.org/packages/kitty-bitmap/), or apply [the patch there](https://aur.archlinux.org/cgit/aur.git/tree/Allow-bitmap-fonts.patch?h=kitty-bitmap) yourself.

If that doesn't work, you can try the trick from [here](https://github.com/kovidgoyal/kitty/issues/97#issuecomment-579094656); if you
explicitly set Cozette(Vector)'s `spacing` to 100, and `scalable` to `true` in `fontconfig`, `kitty` _should_ accept it.

You can also make Cozette work flawlessly by uninstalling `kitty` and using a terminal emulator for which _not rendering fonts_ isn't a design principle - I cannot recommend [alacritty](https://github.com/alacritty/alacritty/) enough. it's excellent, has worked flawlessly for me for quite some time, and both configuring and getting bitmap fonts to work in it is a breeze.

(The support was discussed in [the-moonwitch/Cozette#18](https://github.com/the-moonwitch/Cozette/issues/18). Many thanks to all the participants there, especially to to Luflosi, who brought up flipping the `allow_bitmapped_fonts` flag in [their fork](https://github.com/Luflosi/kitty/commit/e645e0b5ed084c2c57ecfb8acafc07e76f5717bb), and to [4e554c4c](https://github.com/4e554c4c), who made the AUR package.)

# Roadmap

Check the [CHANGELOG] for the latest news!

Here's where Cozette is so far, in the rough order the features are going to be
implemented:

- [x] ASCII
- [x] Powerline
- [x] Build scripts to handle exporting
- [x] Box-drawing (mostly)
- [x] Braille
- [x] Cyrillic!
- [x] IPA glyphs!
- [x] APL glyphs (based on the list from [APL386](https://abrudz.github.io/APL386/))!
- [x] [Uiua](https://www.uiua.org/) glyphs!
- [x] [BQN](https://mlochbaum.github.io/BQN/fonts.html) glyphs!
- [x] Fullwidth kana!
- [ ] Nerdfonts:
  - [x] nf-pom-\*
  - [x] nf-seti-\*
  - [ ] nf-dev-\* (partial)
  - [ ] nf-weather-\*
- [x] Glyph map generation (so I don't have to keep `characters.png` up to
      date)
- [x] "True" TTF version
  - [x] Windows support
- [x] Full [vim-airline] and [bufferline.nvim] support!
- [x] Full [ranger_devicons] support!
- [x] [starship] supported out of the box!
- [x] Full [powerlevel10k] support! (if it doesn't work, try setting
      `POWERLEVEL9K_MODE` to `nerdfont-complete`)
- [x] All glyphs used by [maturin](https://github.com/PyO3/maturin) and many other CLI tools!
- [x] Charmap including the code points (to make it easier for users to
      report issues/request additions)
- [x] Codepoints above U+FFFF in vector fonts
- [x] Upscaled hi-dpi variant
- [x] Crossed seven variant! ([build it yourself](#your-own-cozette))
  ![Crossed seven demo](./img/crossed_seven.png)

# Recommended alternatives

Cozette is, intentionally, a very small font. If neither the base nor the 
[HiDpi](#variants-and-sizes) version fit your needs, you might want to look at some
other bitmap fonts with extra glyphs. A couple of my favorites are
[Tamzen](https://github.com/sunaku/tamzen-font/)
and [Envypn](https://github.com/Sorixelle/envypn-powerline). You might also
find the [Tecate/bitmap-fonts repo](https://github.com/Tecate/bitmap-fonts)
useful.

# Character map

For easy copy-pasting, the character map is provided in text form in
[img/charmap.txt](./img/charmap.txt). If you just want to see how the glyphs
look in Cozette, here is a picture of it:

![Character map](./img/charmap.png)

# Building

If you want to build Cozette yourself, you'll need [Rust] (1.100 or newer), and nothing
else. Clone this repo and run

```console
$ cargo run --release -- build --all
```

and all the files of a release will be in `dist`. To build just one font the way you
want it, see [Your own Cozette](#your-own-cozette).

If you use Nix, `nix build` works too, and `nix develop` gets you a shell with everything
you need to work on the font.

Every glyph is a small text file in `glyphs`, so you can also fix one right here on
GitHub, without installing anything. [CONTRIBUTING](./CONTRIBUTING.md) explains how, and
what the other commands do.

## The website

The website in `site` needs [mise], which takes care of installing [bun], and Rust's
WebAssembly target:

```console
$ rustup target add wasm32-unknown-unknown
$ mise install
$ mise exec -- bun install --cwd site
$ mise exec -- bun run --cwd site dev
```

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
- [supersurviveur]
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
[great coverage of all the glyphs i might encounter in the terminal]: #character-map
[file an issue]: https://github.com/the-moonwitch/Cozette/issues/new
[nerd fonts]: https://www.nerdfonts.com/
[the bottom of this readme]: #character-map
[you can get cozette over at the releases tab]: https://github.com/the-moonwitch/Cozette/releases
[ifreund]: https://github.com/ifreund
[an aur package]: https://aur.archlinux.org/packages/cozette-otb/
[specifically enable bitmap fonts]: https://bugs.launchpad.net/ubuntu/+source/fontconfig/+bug/1560114
[follow the instructions from here]: https://wiki.archlinux.org/index.php/installation_guide
[changelog]: ./CHANGELOG.md
[vim-airline]: https://github.com/vim-airline/vim-airline/
[ranger_devicons]: https://github.com/alexanderjeurissen/ranger_devicons
[starship]: https://starship.rs/
[fontforge]: https://fontforge.org/en-US/
[powerlevel10k]: https://github.com/romkatv/powerlevel10k/
[rust]: https://rustup.rs/
[mise]: https://mise.jdx.dev/
[bun]: https://bun.sh/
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
[supersurviveur]: https://github.com/supersurviveur
[breitnw]: https://github.com/breitnw
[kachick]: https://github.com/kachick
[Eejit43]: https://github.com/Eejit43
[WhyNotHugo]: https://github.com/WhyNotHugo
[Mogwump]: https://github.com/Mogwump
[estradiol enantate]: https://en.wikipedia.org/wiki/Estradiol_enantate
[port]: https://cgit.freebsd.org/ports/tree/x11-fonts/cozette
[bufferline.nvim]: https://github.com/akinsho/bufferline.nvim
