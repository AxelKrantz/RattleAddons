//! Spawns `rattle-lsp` over stdio and talks LSP to it, on fixtures copied from the Rattle repo.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(60);

struct Server {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    /// Notifications that arrived while waiting for something else.
    pending: Vec<Value>,
    next_id: i64,
}

impl Server {
    fn start(root: &Path) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rattle-lsp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || loop {
            let mut len = 0;
            loop {
                let mut line = String::new();
                if out.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.strip_prefix("Content-Length: ") {
                    len = n.parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            out.read_exact(&mut body).unwrap();
            if tx.send(serde_json::from_slice(&body).unwrap()).is_err() {
                return;
            }
        });
        let mut server = Server { child, stdin, rx, pending: Vec::new(), next_id: 0 };
        let uri = uri(root);
        server.request(
            "initialize",
            json!({
                "processId": null,
                "rootUri": uri,
                "capabilities": {},
                "workspaceFolders": [{ "uri": uri, "name": "fixtures" }],
            }),
        );
        server.notify("initialized", json!({}));
        server
    }

    fn send(&mut self, msg: Value) {
        let body = msg.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn recv(&mut self, deadline: Instant) -> Value {
        let left = deadline.saturating_duration_since(Instant::now());
        self.rx.recv_timeout(left).expect("the server answered in time")
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let msg = self.recv(deadline);
            if msg["id"] == json!(id) {
                assert!(msg.get("error").is_none(), "{method} failed: {msg}");
                return msg["result"].clone();
            }
            self.pending.push(msg);
        }
    }

    fn notification(&mut self, method: &str, pred: impl Fn(&Value) -> bool) -> Value {
        if let Some(i) = self.pending.iter().position(|m| m["method"] == method && pred(&m["params"])) {
            return self.pending.remove(i)["params"].clone();
        }
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let msg = self.recv(deadline);
            if msg["method"] == method && pred(&msg["params"]) {
                return msg["params"].clone();
            }
            self.pending.push(msg);
        }
    }

    fn open(&mut self, path: &Path) -> String {
        let text = std::fs::read_to_string(path).unwrap();
        self.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri(path), "languageId": "rattle", "version": 1, "text": text } }),
        );
        text
    }

    fn at(&mut self, method: &str, path: &Path, pos: Value) -> Value {
        self.request(method, json!({ "textDocument": { "uri": uri(path) }, "position": pos }))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.request("shutdown", Value::Null);
            self.notify("exit", Value::Null);
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if let Ok(Some(status)) = self.child.try_wait() {
                    assert!(status.success());
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        self.child.kill().ok();
    }
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// The LSP position (UTF-16) of the first occurrence of `needle`, plus `skip` characters.
fn find(text: &str, needle: &str, skip: usize) -> Value {
    let at = text.find(needle).unwrap_or_else(|| panic!("`{needle}` is in the fixture")) + skip;
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = text[..at].matches('\n').count();
    json!({ "line": line, "character": text[line_start..at].encode_utf16().count() })
}

fn names(syms: &Value) -> Vec<String> {
    syms.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn outline_of_a_real_file() {
    let a = fixtures().join("separate/a/src/lib.rt");
    let mut s = Server::start(&fixtures());
    s.open(&a);
    let syms = s.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": uri(&a) } }));
    assert_eq!(
        names(&syms),
        ["Score", "best", "max", "Tally", "impl Model for Tally", "impl Tally", "ready", "pause"]
    );
    let by = |name: &str| syms.as_array().unwrap().iter().find(|s| s["name"] == name).unwrap().clone();

    let score = by("Score");
    assert_eq!(score["kind"], 11); // Interface
    assert_eq!(names(&score["children"]), ["value", "score"]);
    assert_eq!(score["children"][1]["kind"], 6); // Method
    // `    ghost value: { Self → ℕ };` ends at UTF-16 column 30 (34 in bytes).
    assert_eq!(score["children"][0]["range"]["end"], json!({ "line": 8, "character": 30 }));

    assert_eq!(by("max")["kind"], 12); // Function
    assert_eq!(by("max")["detail"], "pub fn max(x: u8, y: u8) -> u8");
    assert_eq!(by("Tally")["kind"], 23); // Struct
    assert_eq!(names(&by("Tally")["children"]), ["count"]);
    assert_eq!(names(&by("impl Model for Tally")["children"]), ["Value", "Tally"]);
    assert_eq!(names(&by("impl Tally")["children"]), ["new", "count"]);
}

#[test]
fn hover_shows_contracts_and_docs() {
    let b = fixtures().join("separate/b/src/lib.rt");
    let mut s = Server::start(&fixtures());
    let text = s.open(&b);

    let hover = s.at("textDocument/hover", &b, find(&text, "a::max(", 3));
    let md = hover["contents"]["value"].as_str().unwrap();
    assert_eq!(
        md,
        "```rattle\n#[inline]\n#[total]\npub fn max(x: u8, y: u8) -> u8\n    ensures { result ≡ specs.larger x y }\n```"
    );

    let hover = s.at("textDocument/hover", &b, find(&text, "fn baseline", 3));
    let md = hover["contents"]["value"].as_str().unwrap();
    assert!(md.starts_with("```rattle\n#[total]\npub fn baseline() -> u8\n    ensures { result ≡ 1 }\n```"), "{md}");
    assert!(md.ends_with("---\n\nIts code depends on an inline body and two layouts of `a`, and its proof on none of them."), "{md}");

    // On an item's own name, hover is that item, though a field has the same name.
    let a = fixtures().join("separate/a/src/lib.rt");
    let text = s.open(&a);
    let hover = s.at("textDocument/hover", &a, find(&text, "fn count(", 3));
    let md = hover["contents"]["value"].as_str().unwrap();
    assert_eq!(md, "```rattle\n#[total]\npub fn count(&self) -> u8\n    ensures { result ≡ self.now }\n```");
    let defs = s.at("textDocument/definition", &a, find(&text, "fn count(", 3));
    assert_eq!(defs, json!([{ "uri": uri(&a), "range": { "start": find(&text, "fn count(", 3), "end": find(&text, "fn count(", 8) } }]));

    // A struct shows its fields.
    let hover = s.at("textDocument/hover", &a, find(&text, "Tally {\n    count", 0));
    let md = hover["contents"]["value"].as_str().unwrap();
    assert!(md.contains("#[derive(Drop)]\n#[total]\npub struct Tally {\n    count: u8,\n}"), "{md}");
}

#[test]
fn definition_across_files_and_modules() {
    let a = fixtures().join("separate/a/src/lib.rt");
    let b = fixtures().join("separate/b/src/lib.rt");
    let mut s = Server::start(&fixtures());
    s.open(&a);
    let text = s.open(&b);

    let defs = s.at("textDocument/definition", &b, find(&text, "a::max(", 3));
    let a_text = std::fs::read_to_string(&a).unwrap();
    assert_eq!(
        defs,
        json!([{ "uri": uri(&a), "range": { "start": find(&a_text, "fn max(x", 3), "end": find(&a_text, "fn max(x", 6) } }])
    );

    // `a::Tally::new` picks Tally's `new`, not the `Pair::new` in this file.
    let defs = s.at("textDocument/definition", &b, find(&text, "Tally::new", 7));
    assert_eq!(defs.as_array().unwrap().len(), 1, "{defs}");
    assert_eq!(defs[0]["uri"], uri(&a));

    // `mod events;` beside main.rt, and `mod code;` in instrument.rt.
    let main = fixtures().join("tracer/src/main.rt");
    let text = s.open(&main);
    let defs = s.at("textDocument/definition", &main, find(&text, "mod events;", 4));
    assert_eq!(defs, json!([{ "uri": uri(&fixtures().join("tracer/src/events.rt")), "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } } }]));
    let instrument = fixtures().join("tracer/src/instrument.rt");
    let text = s.open(&instrument);
    let defs = s.at("textDocument/definition", &instrument, find(&text, "mod code;", 4));
    assert_eq!(defs[0]["uri"], uri(&fixtures().join("tracer/src/instrument/code.rt")));
}

#[test]
fn diagnostics_on_a_broken_file() {
    let broken = fixtures().join("errors/syntax.rt");
    let mut s = Server::start(&fixtures());
    let text = s.open(&broken);
    let diags = s.notification("textDocument/publishDiagnostics", |p| p["uri"] == uri(&broken));
    let diags = diags["diagnostics"].as_array().unwrap().clone();
    assert!(!diags.is_empty());
    for d in &diags {
        assert!(d["message"].as_str().unwrap().starts_with("syntax error"), "{d}");
        assert_eq!(d["severity"], 1);
    }
    // The first is in `struct Point { x u8 }`.
    assert_eq!(diags[0]["range"]["start"]["line"], find(&text, "struct Point", 0)["line"]);

    // Fixing the file clears them.
    let fixed = text.replace("x u8", "x: u8").replace("fn unclosed() {", "fn unclosed() {}");
    s.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri(&broken), "version": 2 }, "contentChanges": [{ "text": fixed }] }),
    );
    let diags = s.notification("textDocument/publishDiagnostics", |p| p["uri"] == uri(&broken));
    assert_eq!(diags["diagnostics"], json!([]), "{fixed}");
}

#[test]
fn workspace_symbols() {
    let mut s = Server::start(&fixtures());
    let hits = s.request("workspace/symbol", json!({ "query": "Tally" }));
    let first = &hits[0];
    assert_eq!(first["name"], "Tally");
    assert_eq!(first["kind"], 23);
    assert_eq!(first["location"]["uri"], uri(&fixtures().join("separate/a/src/lib.rt")));

    // Methods carry their impl's type as the container.
    let hits = s.request("workspace/symbol", json!({ "query": "new" }));
    let containers: Vec<_> = hits.as_array().unwrap().iter().filter(|h| h["name"] == "new").map(|h| h["containerName"].clone()).collect();
    assert!(containers.contains(&json!("Tally")) && containers.contains(&json!("Pair")), "{hits}");

    // An edit shows up in the index.
    let c = fixtures().join("separate/a/src/lib.rt");
    let text = s.open(&c).replace("pub fn max(", "pub fn biggest(");
    s.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri(&c), "version": 2 }, "contentChanges": [{ "text": text }] }),
    );
    let hits = s.request("workspace/symbol", json!({ "query": "biggest" }));
    assert_eq!(hits[0]["name"], "biggest");
}

#[test]
fn folding_and_selection() {
    let a = fixtures().join("separate/a/src/lib.rt");
    let mut s = Server::start(&fixtures());
    let text = s.open(&a);
    let folds = s.request("textDocument/foldingRange", json!({ "textDocument": { "uri": uri(&a) } }));
    // `impl Tally { ... }` folds from its line to the line before its `}`.
    let start = find(&text, "impl Tally {", 0)["line"].as_u64().unwrap();
    assert!(folds.as_array().unwrap().iter().any(|f| f["startLine"] == start && f["endLine"] == start + 13), "{folds}");

    let pos = find(&text, "count: u8,", 0);
    let sel = s.request(
        "textDocument/selectionRange",
        json!({ "textDocument": { "uri": uri(&a) }, "positions": [pos] }),
    );
    assert_eq!(sel[0]["range"]["end"]["character"], 9); // `count`
    assert_eq!(sel[0]["parent"]["range"]["end"]["character"], 13); // `count: u8`
}

/// Indexes the whole Rattle checkout, if there is one: `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore]
fn smoke_index_vendor() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/rattle");
    let root = root.canonicalize().expect("vendor/rattle is checked out");
    let start = Instant::now();
    let mut s = Server::start(&root);
    let log = s.notification("window/logMessage", |p| p["message"].as_str().unwrap().contains("indexed"));
    println!("{} (initialize to log: {} ms)", log["message"].as_str().unwrap(), start.elapsed().as_millis());
    let hits = s.request("workspace/symbol", json!({ "query": "max" }));
    println!("workspace/symbol `max`: {} hits", hits.as_array().unwrap().len());
    assert!(!hits.as_array().unwrap().is_empty());

    // Every request on every file, with hover and definition on each top-level item's name.
    let mut files = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let (p, ty) = (e.path(), e.file_type().unwrap());
            if ty.is_dir() && !e.file_name().to_string_lossy().starts_with('.') {
                stack.push(p);
            } else if ty.is_file() && p.extension().is_some_and(|x| x == "rt") {
                files.push(p);
            }
        }
    }
    let start = Instant::now();
    let (mut requests, mut with_errors) = (0, 0);
    for f in &files {
        s.open(f);
        let diags = s.notification("textDocument/publishDiagnostics", |p| p["uri"] == uri(f));
        with_errors += !diags["diagnostics"].as_array().unwrap().is_empty() as usize;
        let doc = json!({ "textDocument": { "uri": uri(f) } });
        let syms = s.request("textDocument/documentSymbol", doc.clone());
        s.request("textDocument/foldingRange", doc);
        requests += 2;
        for sym in syms.as_array().unwrap() {
            let pos = sym["selectionRange"]["start"].clone();
            s.at("textDocument/hover", f, pos.clone());
            s.at("textDocument/definition", f, pos.clone());
            s.request("textDocument/selectionRange", json!({ "textDocument": { "uri": uri(f) }, "positions": [pos] }));
            requests += 3;
        }
        s.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(f) } }));
        s.pending.clear();
    }
    println!(
        "opened {} files, {} requests in {} ms; {} files had syntax-error diagnostics",
        files.len(),
        requests,
        start.elapsed().as_millis(),
        with_errors
    );
}
