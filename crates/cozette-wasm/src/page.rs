//! What the page can ask for. Everything here speaks JSON, drawings or font files.

use cozette_core::{
    Glyph, GlyphSet, PsfSubset, Recipe,
    ligature::OPERATORS,
    pack,
    recipe::{self, Group},
    source,
    width::{cells, drawn_cells},
};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// What building needs.
pub struct Page {
    glyphs: GlyphSet,
    console: PsfSubset,
}

/// `Glyph` in `builder.ts`. The numbers are wide so that a drawing that's too big gets a proper
/// message instead of a complaint about JSON.
#[derive(Serialize, Deserialize)]
struct Drawing {
    advance: i64,
    left: i64,
    top: i64,
    width: i64,
    rows: Vec<u32>,
}

/// `GlyphInfo` in `builder.ts`, with the variant it belongs to.
#[derive(Serialize)]
struct Info<'a> {
    variant: Option<&'a str>,
    codepoint: u32,
    name: &'a str,
    block: &'a str,
    cells: Option<u8>,
    drawn: &'static [u8],
    path: &'a str,
    glyph: Drawing,
    group: Option<&'static str>,
    thickens: bool,
}

/// `Ligature` in `builder.ts`.
#[derive(Serialize)]
struct Ligature<'a> {
    text: String,
    path: &'a str,
    glyph: Drawing,
}

/// `Contents` in `builder.ts`.
#[derive(Serialize)]
struct Contents<'a> {
    glyphs: Vec<Info<'a>>,
    ligatures: Vec<Ligature<'a>>,
    /// Characters that keep a ligature from showing up next to them.
    operators: &'static str,
}

#[derive(Deserialize)]
struct Order<'a> {
    /// Kept as it is, so that mistakes in it are reported the way the command line tool does.
    #[serde(borrow)]
    recipe: &'a RawValue,
    #[serde(default)]
    edits: Vec<Edit>,
}

#[derive(Deserialize)]
struct Edit {
    variant: Option<String>,
    codepoint: u32,
    glyph: Drawing,
}

impl From<&Glyph> for Drawing {
    fn from(glyph: &Glyph) -> Self {
        Self {
            advance: glyph.advance().into(),
            left: glyph.left().into(),
            top: glyph.top().into(),
            width: glyph.width().into(),
            rows: (glyph.rows().iter())
                .map(|bits| (bits >> (u128::BITS - u32::BITS)) as u32)
                .collect(),
        }
    }
}

impl Drawing {
    /// An editor needn't crop its drawing to the ink, so this does.
    fn glyph(&self) -> Option<Glyph> {
        let advance = u8::try_from(self.advance).ok()?;
        let left = i32::from(i16::try_from(self.left).ok()?);
        let top = i32::from(i16::try_from(self.top).ok()?);
        let mut pixels = Vec::new();
        for (y, &bits) in (i16::MIN..=top as i16).rev().zip(&self.rows) {
            let ink = (0..32).filter(|x| bits & (1 << (31 - x)) != 0);
            pixels.extend(ink.map(|x| (left + x, y.into())));
        }
        Glyph::from_pixels(advance, &pixels)
    }
}

fn json(value: &impl Serialize) -> Result<Vec<u8>, String> {
    serde_json::to_vec(value).map_err(|e| e.to_string())
}

impl Page {
    pub fn load(packed: &[u8]) -> Result<Self, String> {
        let pack = pack::read(packed)?;
        Ok(Self {
            glyphs: pack.glyph_set(),
            console: pack.console,
        })
    }

    pub fn build(&self, order: &str) -> Result<Vec<u8>, String> {
        let order: Order = serde_json::from_str(order).map_err(|e| e.to_string())?;
        let recipe = Recipe::parse(order.recipe.get())?;
        if order.edits.is_empty() {
            return recipe.build(&self.glyphs, &self.console);
        }
        let mut glyphs = self.glyphs.clone();
        for edit in order.edits {
            let glyph = (edit.glyph.glyph())
                .ok_or_else(|| format!("the drawing for U+{:04X} is too big", edit.codepoint))?;
            let set = match edit.variant {
                None => &mut glyphs.base,
                Some(name) => (glyphs.variants.get_mut(&name))
                    .ok_or_else(|| format!("there's no variant called {name:?} to edit"))?,
            };
            set.insert(edit.codepoint, glyph);
        }
        recipe.build(&glyphs, &self.console)
    }
}

/// Lists the packed glyphs for the page.
pub fn contents(packed: &[u8]) -> Result<Vec<u8>, String> {
    let pack = pack::read(packed)?;
    let glyphs = (pack.entries.iter())
        .map(|entry| Info {
            variant: entry.variant.as_deref(),
            codepoint: entry.codepoint,
            name: &entry.name,
            block: &entry.block,
            cells: cells(entry.codepoint),
            drawn: drawn_cells(entry.codepoint),
            path: &entry.path,
            glyph: (&entry.glyph).into(),
            group: Group::of(entry.codepoint).map(Group::name),
            thickens: recipe::thickens(entry.codepoint),
        })
        .collect();
    let ligatures = (pack.ligatures.iter())
        .map(|ligature| Ligature {
            text: (ligature.text.iter())
                .filter_map(|&codepoint| char::from_u32(codepoint))
                .collect(),
            path: &ligature.path,
            glyph: (&ligature.glyph).into(),
        })
        .collect();
    json(&Contents {
        glyphs,
        ligatures,
        operators: OPERATORS,
    })
}

pub fn file_name(recipe: &str) -> Result<String, String> {
    Ok(Recipe::parse(recipe)?.file_name())
}

pub fn command(recipe: &str) -> Result<String, String> {
    Ok(Recipe::parse(recipe)?.command())
}

pub fn draw(glyph: &str) -> Result<String, String> {
    let drawing: Drawing = serde_json::from_str(glyph).map_err(|e| e.to_string())?;
    let glyph = drawing.glyph().ok_or("the drawing is too big")?;
    Ok(source::draw(&glyph))
}

pub fn read(text: &str) -> Result<Vec<u8>, String> {
    json(&Drawing::from(&source::read(text)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_are_cropped_and_giants_refused() {
        let uncropped = r#"{"advance":6,"left":-1,"top":3,"width":8,"rows":[0,1073741824,0]}"#;
        let text = draw(uncropped).unwrap();
        assert_eq!(
            source::read(&text),
            Ok(Glyph::from_pixels(6, &[(0, 2)]).unwrap())
        );
        let cropped = String::from_utf8(read(&text).unwrap()).unwrap();
        assert_eq!(
            cropped,
            r#"{"advance":6,"left":0,"top":2,"width":1,"rows":[2147483648]}"#
        );
        for giant in [
            r#"{"advance":256,"left":0,"top":0,"width":0,"rows":[]}"#,
            r#"{"advance":6,"left":200,"top":0,"width":1,"rows":[2147483648]}"#,
            r#"{"advance":6,"left":9223372036854775807,"top":-32768,"width":1,"rows":[1,1,1]}"#,
        ] {
            assert_eq!(draw(giant).unwrap_err(), "the drawing is too big");
        }
    }

    #[test]
    fn edits_build_what_editing_the_files_would() {
        let (dot, bar) = ("+#.....+\n", "+###...+\n");
        let page = |seven, crossed| {
            let files = [
                ("glyphs/0000-basic-latin/0037-digit-seven.txt", seven),
                (
                    "variants/crossed/0000-basic-latin/0037-digit-seven.txt",
                    crossed,
                ),
            ];
            Page::load(&pack::write(files, "37\n").unwrap()).unwrap()
        };
        let glyph = String::from_utf8(read(bar).unwrap()).unwrap();
        let order = |recipe: &str, variant: &str| {
            format!(
                r#"{{"recipe":{recipe},"edits":[{{"variant":{variant},"codepoint":55,"glyph":{glyph}}}]}}"#
            )
        };
        let plain = r#"{"format":"bdf"}"#;
        let crossed = r#"{"format":"bdf","alternates":["crossed"]}"#;
        for (recipe, variant, edited) in [
            (plain, "null", page(bar, dot)),
            (plain, "\"crossed\"", page(dot, dot)),
            (crossed, "null", page(dot, dot)),
            (crossed, "\"crossed\"", page(dot, bar)),
        ] {
            assert_eq!(
                page(dot, dot).build(&order(recipe, variant)),
                edited.build(&format!(r#"{{"recipe":{recipe}}}"#)),
                "{recipe} {variant}"
            );
        }
        assert!(page(dot, dot).build(&order(plain, "\"nope\"")).is_err());
    }
}
