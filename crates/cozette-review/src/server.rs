//! The local review page.
//!
//! An approval has to come from a person looking at this page. Any website can make a browser send
//! requests to 127.0.0.1, so everything that wasn't addressed to this server by name (which also
//! stops DNS rebinding) or that comes from another origin is refused, and the page can't be framed.

use std::{
    io::{Cursor, Read as _},
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
};

use cozette_core::{
    glyph_set::{GlyphSet, write_glyph},
    width::{cells, drawn_cells},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use tiny_http::{Header, Method, Request, Response};

use crate::{
    Entry, Review,
    desk::{Action, Desk, Item, Key, Refusal},
};

const PAGE: &str = include_str!("../page/index.html");
const STYLE: &str = include_str!("../page/style.css");
const SCRIPT: &str = include_str!("../page/app.js");

const HEADERS: [(&str, &str); 6] = [
    (
        "Content-Security-Policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
         img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    ),
    ("X-Frame-Options", "DENY"),
    ("X-Content-Type-Options", "nosniff"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
];

/// Far more than approving the whole font at once takes.
const MAX_BODY: u64 = 16 << 20;

/// Serves the review page on 127.0.0.1 until the process ends.
pub fn serve(baseline: &GlyphSet, review_path: &Path, port: u16) -> Result<(), String> {
    let server = Server::bind(baseline, review_path, port, None)?;
    println!("reviewing {} at {}", review_path.display(), server.url());
    server.run()
}

pub struct Server {
    http: tiny_http::Server,
    address: SocketAddr,
    /// The baseline as JSON. It's frozen, so it's only put together once.
    glyphs: String,
    desk: Desk,
}

impl Server {
    /// Starts listening; port 0 picks a free one. The page shows `notice` at the top.
    pub fn bind(
        baseline: &GlyphSet,
        review_path: impl Into<PathBuf>,
        port: u16,
        notice: Option<&str>,
    ) -> Result<Self, String> {
        let http = tiny_http::Server::http((Ipv4Addr::LOCALHOST, port))
            .map_err(|error| format!("can't listen on port {port}: {error}"))?;
        let address = http.server_addr().to_ip().expect("bound to an ip above");
        let desk = Desk::new(review_path.into());
        let mut glyphs = Vec::new();
        for (variant, map) in std::iter::once((None, &baseline.base))
            .chain((baseline.variants.iter()).map(|(name, map)| (Some(name.as_str()), map)))
        {
            glyphs.extend(map.iter().map(|(&codepoint, glyph)| {
                let mut text = String::new();
                write_glyph(&mut text, glyph);
                GlyphView {
                    about: About::new(variant, codepoint),
                    glyph: text,
                }
            }));
        }
        let glyphs = json!({ "notice": notice, "path": desk.path(), "glyphs": glyphs }).to_string();
        Ok(Self {
            http,
            address,
            glyphs,
            desk,
        })
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }

    pub fn run(mut self) -> Result<(), String> {
        loop {
            let mut request =
                (self.http.recv()).map_err(|error| format!("lost the port: {error}"))?;
            let reply = self.reply(&mut request);
            let mut response = Response::from_string(reply.body).with_status_code(reply.status);
            for (name, value) in HEADERS.into_iter().chain([("Content-Type", reply.kind)]) {
                response.add_header(header(name, value));
            }
            // If the browser went away there's no one left to tell.
            let _ = request.respond::<Cursor<Vec<u8>>>(response);
        }
    }

    fn reply(&mut self, request: &mut Request) -> Reply {
        if !self.is_local(request) {
            return Reply::message(403, "this page only answers to itself");
        }
        let url = request.url().to_owned();
        match (request.method(), url.as_str()) {
            (Method::Get, "/") => Reply::text("text/html; charset=utf-8", PAGE),
            (Method::Get, "/style.css") => Reply::text("text/css; charset=utf-8", STYLE),
            (Method::Get, "/app.js") => Reply::text("text/javascript; charset=utf-8", SCRIPT),
            (Method::Get, "/api/glyphs") => Reply::json(200, self.glyphs.clone()),
            (Method::Get, "/api/review") => match self.desk.load() {
                Ok(review) => {
                    let entries: Vec<_> = (review.base.iter())
                        .map(|(&codepoint, entry)| EntryView::new(None, codepoint, Some(entry)))
                        .chain(review.variants.iter().flat_map(|(name, entries)| {
                            entries.iter().map(move |(&codepoint, entry)| {
                                EntryView::new(Some(name), codepoint, Some(entry))
                            })
                        }))
                        .collect();
                    self.entries(200, &entries)
                }
                Err(error) => Reply::message(500, &error),
            },
            (Method::Post, "/api/decide") => match body::<Decision>(request) {
                Ok(Decision { action, items }) => {
                    let result = self.desk.decide(action, &items);
                    self.outcome(result.map(|()| items.into_iter().map(|item| item.key).collect()))
                }
                Err(reply) => reply,
            },
            (Method::Post, "/api/undo") => match body::<Undo>(request) {
                Ok(Undo { id }) => {
                    let result = self.desk.undo(id);
                    self.outcome(result)
                }
                Err(reply) => reply,
            },
            _ => Reply::message(404, "there's nothing here"),
        }
    }

    /// Whether a request was meant for this server and, if it says where it's from, comes from
    /// this server's own page. Browsers always say so for a POST, so there it's required.
    fn is_local(&self, request: &Request) -> bool {
        let values = |name: &'static str| {
            (request.headers().iter())
                .filter(move |header| header.field.equiv(name))
                .map(|header| header.value.as_str())
        };
        let port = self.address.port();
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let is_ours = |host: &str| hosts.iter().any(|ours| ours == host);
        let mut origins = values("Origin").peekable();
        values("Host").count() == 1
            && values("Host").all(is_ours)
            && (*request.method() == Method::Get || origins.peek().is_some())
            && origins.all(|origin| origin.strip_prefix("http://").is_some_and(is_ours))
    }

    /// Tells the page how the given glyphs look now, whether that's what it wanted or not.
    fn outcome(&self, result: Result<Vec<Key>, Refusal>) -> Reply {
        let (status, keys) = match result {
            Ok(keys) => (200, keys),
            Err(Refusal::Changed(keys)) => (409, keys),
            Err(Refusal::Broken(error)) => return Reply::message(500, &error),
        };
        let review = match self.desk.load() {
            Ok(review) => review,
            Err(error) => return Reply::message(500, &error),
        };
        let entries: Vec<_> = (keys.iter())
            .map(|key| EntryView::find(&review, key))
            .collect();
        self.entries(status, &entries)
    }

    fn entries(&self, status: u16, entries: &[EntryView]) -> Reply {
        let undo =
            (self.desk.last_step()).map(|step| json!({ "id": step.id, "label": step.label }));
        let body = json!({ "entries": entries, "undo": undo });
        Reply::json(status, body.to_string())
    }
}

#[derive(Deserialize)]
struct Decision {
    action: Action,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Undo {
    id: u64,
}

fn body<T: DeserializeOwned>(request: &mut Request) -> Result<T, Reply> {
    let mut body = Vec::new();
    let read = request.as_reader().take(MAX_BODY).read_to_end(&mut body);
    read.map_err(|error| error.to_string())
        .and_then(|_| serde_json::from_slice(&body).map_err(|error| error.to_string()))
        .map_err(|error| Reply::message(400, &format!("can't make sense of that request: {error}")))
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: String,
}

impl Reply {
    fn text(kind: &'static str, body: &str) -> Self {
        Self {
            status: 200,
            kind,
            body: body.to_owned(),
        }
    }

    fn json(status: u16, body: String) -> Self {
        Self {
            status,
            kind: "application/json",
            body,
        }
    }

    fn message(status: u16, message: &str) -> Self {
        Self::json(status, json!({ "message": message }).to_string())
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("our headers are plain ascii")
}

/// What the page needs to know about a codepoint, besides how it's drawn.
#[derive(Serialize)]
struct About<'a> {
    variant: Option<&'a str>,
    codepoint: u32,
    name: Option<String>,
    block: String,
    /// How many cells it takes up.
    cells: Option<u8>,
    /// How many cells wide it can be drawn. Empty if it never is.
    drawn: &'static [u8],
}

impl<'a> About<'a> {
    fn new(variant: Option<&'a str>, codepoint: u32) -> Self {
        Self {
            variant,
            codepoint,
            name: fontoxide_unicodedata::name(codepoint).map(|name| name.to_lowercase()),
            block: match fontoxide_unicodedata::block(codepoint) {
                "No_Block" => "no block".into(),
                block => block.to_lowercase(),
            },
            cells: cells(codepoint),
            drawn: drawn_cells(codepoint),
        }
    }
}

#[derive(Serialize)]
struct GlyphView<'a> {
    #[serde(flatten)]
    about: About<'a>,
    glyph: String,
}

/// `state` is null when the glyph has no entry.
#[derive(Serialize)]
struct EntryView<'a> {
    #[serde(flatten)]
    about: About<'a>,
    state: Option<&'static str>,
    proposal: String,
    rejections: u32,
    reason: &'a str,
    note: &'a str,
}

impl<'a> EntryView<'a> {
    fn new(variant: Option<&'a str>, codepoint: u32, entry: Option<&'a Entry>) -> Self {
        Self {
            about: About::new(variant, codepoint),
            state: entry.map(|entry| entry.state.name()),
            proposal: entry.map_or_else(|| "-".into(), |entry| entry.state.proposal_text()),
            rejections: entry.map_or(0, |entry| entry.rejections),
            reason: entry.map_or("", |entry| &entry.reason),
            note: entry.map_or("", |entry| &entry.note),
        }
    }

    fn find(review: &'a Review, key: &'a Key) -> Self {
        let variant = key.variant.as_deref();
        let entry = (review.section(variant)).and_then(|entries| entries.get(&key.codepoint));
        Self::new(variant, key.codepoint, entry)
    }
}
