//! Cozette for the website, behind an interface small enough to not need a bindings generator.
//!
//! The page asks for memory with [`alloc`], writes a request there and passes it to one of the
//! functions, which frees it. The answer starts with two little-endian `u32`s, the length of what
//! follows and whether it's a result (1) or an error message (0), and is freed with [`dealloc`].
//! `site/src/wasm.ts` is the other side of this.

mod page;

use std::{
    ptr,
    sync::{Mutex, OnceLock},
};

use page::Page;

static PAGE: OnceLock<Page> = OnceLock::new();
/// A panic stops the module on the spot, so the page has to ask afterwards what it was about.
static PANIC: Mutex<String> = Mutex::new(String::new());

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// # Safety
/// `at` has to come from [`alloc`] with the same `len`, or be an answer with `len` counting its
/// header too, and can't be used again.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub unsafe extern "C" fn dealloc(at: *mut u8, len: usize) {
    // SAFETY: both kinds of buffer started out as a boxed slice of this length.
    drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(at, len)) });
}

/// Defines functions that take a request and answer it. Elsewhere than in wasm, where only the tests
/// run, exporting a `read` would replace the system's own.
macro_rules! exports {
    ($($(#[$doc:meta])* $name:ident => $answer:expr;)*) => {$(
        $(#[$doc])*
        ///
        /// # Safety
        /// The request has to be filled in memory from [`alloc`], and can't be used again.
        #[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
        pub unsafe extern "C" fn $name(at: *mut u8, len: usize) -> *mut u8 {
            // SAFETY: passed on to the caller.
            let request = unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(at, len)) };
            let answer: fn(&[u8]) -> Result<Vec<u8>, String> = $answer;
            reply(answer(&request))
        }
    )*};
}

exports! {
    /// Takes the packed glyphs and answers with a JSON list of them and the ligatures.
    contents => |packed| {
        report_panics();
        page::contents(packed)
    };
    /// Takes the packed glyphs, which `build` needs first. Answers with nothing.
    load => |packed| {
        report_panics();
        PAGE.set(Page::load(packed)?).map_err(|_| "the glyphs are already loaded")?;
        Ok(Vec::new())
    };
    /// Takes `{"recipe": .., "edits": [..]}` and answers with a font file.
    build => |request| page()?.build(text(request)?);
    /// Takes a recipe and answers with the name of its file.
    file_name => |request| page::file_name(text(request)?).map(String::into_bytes);
    /// Takes a recipe and answers with the command that builds it.
    command => |request| page::command(text(request)?).map(String::into_bytes);
    /// Takes a glyph and answers with its drawing.
    draw => |request| page::draw(text(request)?).map(String::into_bytes);
    /// Takes a drawing and answers with the glyph.
    read => |request| page::read(text(request)?);
    /// Takes nothing and answers with what the last panic said.
    last_panic => |_| Ok(PANIC.try_lock().map(|text| text.clone().into_bytes()).unwrap_or_default());
}

fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut text) = PANIC.try_lock() {
            *text = info.to_string();
        }
    }));
}

fn page() -> Result<&'static Page, String> {
    PAGE.get().ok_or_else(|| "the glyphs aren't loaded".into())
}

fn text(request: &[u8]) -> Result<&str, String> {
    str::from_utf8(request).map_err(|e| e.to_string())
}

fn reply(answer: Result<Vec<u8>, String>) -> *mut u8 {
    let (ok, body) = match answer {
        Ok(body) => (1u32, body),
        Err(message) => (0, message.into_bytes()),
    };
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&ok.to_le_bytes());
    out.extend_from_slice(&body);
    Box::into_raw(out.into_boxed_slice()).cast()
}
