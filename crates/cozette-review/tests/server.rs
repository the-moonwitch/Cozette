//! Talks to the server over a real socket, the way a browser (or another website) would.

use std::{
    fs,
    io::{Read as _, Write as _},
    net::TcpStream,
    path::PathBuf,
};

use cozette_core::glyph_set::GlyphSet;
use cozette_review::Server;
use serde_json::{Value, json};
use tempfile::TempDir;

const BASELINE: &str = "0041 6 1 0 5 F8\n[alt]\n0041 6 1 1 5 F8\n";
const REVIEW: &str = "\
0041\tA\tproposed\t6 1 2 5 F8\t0\thigher\t-
[alt]
0041\tA\tproposed\t6 1 3 5 F8\t0\thigher\t-
";

struct Page {
    _dir: TempDir,
    path: PathBuf,
    host: String,
}

fn open() -> Page {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("glyphs.tsv");
    fs::write(&path, REVIEW).unwrap();
    let baseline = GlyphSet::parse(BASELINE).unwrap();
    let server = Server::bind(&baseline, &path, 0, None).unwrap();
    let url = server.url();
    let host = url["http://".len()..].trim_end_matches('/').to_owned();
    std::thread::spawn(|| server.run());
    Page {
        _dir: dir,
        path,
        host,
    }
}

impl Page {
    fn send(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.host).unwrap();
        let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        for (name, value) in headers {
            request += &format!("{name}: {value}\r\n");
        }
        request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response[9..12].parse().unwrap();
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        let origin = format!("http://{}", self.host);
        let headers = [("Host", self.host.as_str()), ("Origin", &origin)];
        self.send("POST", path, &headers, &body.to_string())
    }

    fn file(&self) -> String {
        fs::read_to_string(&self.path).unwrap()
    }
}

fn approve(proposal: &str) -> Value {
    let item = json!({ "variant": null, "codepoint": 0x41, "proposal": proposal, "note": "" });
    json!({ "action": "approve", "items": [item] })
}

#[test]
fn approving_and_undoing_write_the_file() {
    let page = open();
    let (status, reply) = page.post("/api/decide", &approve("6 1 2 5 F8"));
    assert_eq!(
        (status, &reply["entries"][0]["state"]),
        (200, &json!("approved"))
    );
    // Only the base glyph, not the variant with the same codepoint.
    assert_eq!(page.file(), REVIEW.replacen("proposed", "approved", 1));
    let (status, _) = page.post("/api/undo", &json!({ "id": reply["undo"]["id"] }));
    assert_eq!((status, page.file()), (200, REVIEW.to_owned()));
}

#[test]
fn a_changed_proposal_is_refused_and_sent_back() {
    let page = open();
    let changed = REVIEW.replacen("6 1 2 5 F8", "6 1 4 5 F8", 1);
    fs::write(&page.path, &changed).unwrap();
    let (status, reply) = page.post("/api/decide", &approve("6 1 2 5 F8"));
    assert_eq!(status, 409);
    assert_eq!(reply["entries"][0]["proposal"], "6 1 4 5 F8");
    assert_eq!(reply["entries"][0]["state"], "proposed");
    assert_eq!(page.file(), changed);
}

#[test]
fn other_websites_cannot_approve_anything() {
    let page = open();
    let port = page.host.rsplit_once(':').unwrap().1;
    let host = page.host.as_str();
    let origin = format!("http://{host}");
    let rebound = format!("evil.example:{port}");
    let rebound_origin = format!("http://{rebound}");
    let other_port = "http://127.0.0.1:1";
    let lookalike = format!("{origin}.evil.example");
    let https = format!("https://{host}");
    let body = approve("6 1 2 5 F8").to_string();
    let refused: &[&[(&str, &str)]] = &[
        &[("Host", host), ("Origin", "https://evil.example")],
        &[("Host", host), ("Origin", "null")],
        &[("Host", host), ("Origin", other_port)],
        &[("Host", host), ("Origin", &lookalike)],
        &[("Host", host), ("Origin", &https)],
        &[
            ("Host", host),
            ("Origin", &origin),
            ("Origin", "https://evil.example"),
        ],
        &[("Host", host)],
        &[("Host", &rebound), ("Origin", &rebound_origin)],
        &[("Host", &rebound), ("Origin", &origin)],
        &[("Host", host), ("Host", &rebound), ("Origin", &origin)],
        &[("Origin", &origin)],
    ];
    for headers in refused {
        let (status, _) = page.send("POST", "/api/decide", headers, &body);
        assert_eq!(
            (status, page.file()),
            (403, REVIEW.to_owned()),
            "{headers:?}"
        );
    }
    // A rebound name can't read anything either.
    for path in ["/", "/api/review"] {
        assert_eq!(page.send("GET", path, &[("Host", &rebound)], "").0, 403);
        assert_eq!(page.send("GET", path, &[("Host", host)], "").0, 200);
    }
    // The same request does go through from our own page, by either name.
    let named = format!("localhost:{port}");
    let named_origin = format!("http://{named}");
    let headers = [("Host", named.as_str()), ("Origin", &named_origin)];
    assert_eq!(page.send("POST", "/api/decide", &headers, &body).0, 200);
    assert_ne!(page.file(), REVIEW);
}
