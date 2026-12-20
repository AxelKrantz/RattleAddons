//! rattle-lsp: a syntax-based language server for Rattle, over stdio.
//!
//! `rattle-lsp index DIR...` indexes directories once and prints what it found, for smoke tests.

mod index;
mod syntax;

use index::{canonical, Index};
use lsp_server::{Connection, Message, Notification, Request, Response};
use lsp_types::*;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use syntax::Doc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Clients such as vscode-languageclient may pass `--stdio`, which is the only transport.
        Some("--stdio") => serve(),
        Some("--version") => println!("rattle-lsp {}", env!("CARGO_PKG_VERSION")),
        Some("index") => index_command(&args[1..]),
        Some(other) => {
            eprintln!("usage: rattle-lsp [--version | index DIR...]  (unknown argument `{other}`)");
            std::process::exit(2);
        }
        None => serve(),
    }
}

fn index_command(dirs: &[String]) {
    let roots: Vec<PathBuf> = dirs.iter().map(PathBuf::from).collect();
    let start = Instant::now();
    let index = Index::build(&roots);
    let elapsed = start.elapsed();
    let mut broken: Vec<_> = index.files.iter().filter(|(_, f)| f.has_errors).map(|(p, _)| p.display().to_string()).collect();
    broken.sort();
    println!("files:   {}", index.files.len());
    println!("symbols: {}", index.symbol_count());
    println!("errors:  {} files with a syntax error", broken.len());
    for b in &broken {
        println!("  {b}");
    }
    println!("time:    {} ms", elapsed.as_millis());
}

struct Server {
    conn: Connection,
    parser: tree_sitter::Parser,
    /// Open documents, by canonical path, with the URI the client used.
    docs: HashMap<PathBuf, (Url, Doc)>,
    index: Index,
}

fn serve() {
    let (conn, io) = Connection::stdio();
    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        document_symbol_provider: Some(OneOf::Left(true)),
        workspace_symbol_provider: Some(OneOf::Left(true)),
        definition_provider: Some(OneOf::Left(true)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
        selection_range_provider: Some(SelectionRangeProviderCapability::Simple(true)),
        ..Default::default()
    };
    let init = match conn.initialize(serde_json::to_value(caps).unwrap()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("rattle-lsp: initialize failed: {e}");
            return;
        }
    };
    let params: InitializeParams = serde_json::from_value(init).unwrap_or_default();
    let mut roots: Vec<PathBuf> = params
        .workspace_folders
        .unwrap_or_default()
        .iter()
        .filter_map(|f| f.uri.to_file_path().ok())
        .collect();
    #[allow(deprecated)]
    if roots.is_empty() {
        roots.extend(params.root_uri.and_then(|u| u.to_file_path().ok()));
    }

    let start = Instant::now();
    let index = Index::build(&roots);
    let mut server = Server { conn, parser: syntax::parser(), docs: HashMap::new(), index };
    server.log(format!(
        "rattle-lsp: indexed {} files, {} symbols in {} ms",
        server.index.files.len(),
        server.index.symbol_count(),
        start.elapsed().as_millis()
    ));

    server.run();
    drop(server);
    io.join().ok();
}

impl Server {
    fn run(&mut self) {
        while let Ok(msg) = self.conn.receiver.recv() {
            match msg {
                Message::Request(req) => {
                    if self.conn.handle_shutdown(&req).unwrap_or(true) {
                        return;
                    }
                    let id = req.id.clone();
                    let resp = match self.request(req) {
                        Ok(v) => Response::new_ok(id, v),
                        Err((code, m)) => Response::new_err(id, code, m),
                    };
                    self.send(Message::Response(resp));
                }
                Message::Notification(n) => self.notification(n),
                Message::Response(_) => {}
            }
        }
    }

    fn send(&self, msg: Message) {
        self.conn.sender.send(msg).ok();
    }

    fn log(&self, message: String) {
        let params = LogMessageParams { typ: MessageType::INFO, message };
        self.send(Message::Notification(Notification::new("window/logMessage".into(), params)));
    }

    fn notification(&mut self, n: Notification) {
        match n.method.as_str() {
            "textDocument/didOpen" => {
                if let Ok(p) = serde_json::from_value::<DidOpenTextDocumentParams>(n.params) {
                    self.set_text(p.text_document.uri, p.text_document.text);
                }
            }
            "textDocument/didChange" => {
                if let Ok(p) = serde_json::from_value::<DidChangeTextDocumentParams>(n.params) {
                    if let Some(change) = p.content_changes.into_iter().last() {
                        self.set_text(p.text_document.uri, change.text);
                    }
                }
            }
            "textDocument/didClose" => {
                if let Ok(p) = serde_json::from_value::<DidCloseTextDocumentParams>(n.params) {
                    let path = path_of(&p.text_document.uri);
                    if let Some((uri, _)) = self.docs.remove(&path) {
                        // Back to what's on disk.
                        match std::fs::read_to_string(&path) {
                            Ok(text) => {
                                let doc = Doc::parse(&mut self.parser, text);
                                self.index.update(path, uri.clone(), &doc);
                            }
                            Err(_) => {
                                self.index.files.remove(&path);
                            }
                        }
                        self.publish(uri, Vec::new());
                    }
                }
            }
            _ => {}
        }
    }

    fn set_text(&mut self, uri: Url, text: String) {
        let path = path_of(&uri);
        let doc = Doc::parse(&mut self.parser, text);
        self.index.update(path.clone(), uri.clone(), &doc);
        self.publish(uri.clone(), syntax::diagnostics(&doc));
        self.docs.insert(path, (uri, doc));
    }

    fn publish(&self, uri: Url, diagnostics: Vec<Diagnostic>) {
        let params = PublishDiagnosticsParams { uri, diagnostics, version: None };
        self.send(Message::Notification(Notification::new("textDocument/publishDiagnostics".into(), params)));
    }

    /// The open document at `path`, or else the file on disk, parsed.
    fn with_doc<T>(&mut self, path: &Path, f: impl FnOnce(&Doc) -> T) -> Option<T> {
        if let Some((_, doc)) = self.docs.get(path) {
            return Some(f(doc));
        }
        let text = std::fs::read_to_string(path).ok()?;
        Some(f(&Doc::parse(&mut self.parser, text)))
    }

    fn request(&mut self, req: Request) -> Result<Value, (i32, String)> {
        fn params<P: serde::de::DeserializeOwned>(v: Value) -> Result<P, (i32, String)> {
            serde_json::from_value(v).map_err(|e| (lsp_server::ErrorCode::InvalidParams as i32, e.to_string()))
        }
        fn json<T: serde::Serialize>(v: T) -> Result<Value, (i32, String)> {
            Ok(serde_json::to_value(v).unwrap())
        }
        match req.method.as_str() {
            "textDocument/documentSymbol" => {
                let p: DocumentSymbolParams = params(req.params)?;
                json(self.with_doc(&path_of(&p.text_document.uri), |d| to_document_symbols(syntax::outline(d))))
            }
            "textDocument/foldingRange" => {
                let p: FoldingRangeParams = params(req.params)?;
                json(self.with_doc(&path_of(&p.text_document.uri), syntax::folding))
            }
            "textDocument/selectionRange" => {
                let p: SelectionRangeParams = params(req.params)?;
                json(self.with_doc(&path_of(&p.text_document.uri), |d| {
                    p.positions.iter().map(|&pos| syntax::selection(d, pos)).collect::<Vec<_>>()
                }))
            }
            "workspace/symbol" => {
                let p: WorkspaceSymbolParams = params(req.params)?;
                json(self.workspace_symbols(&p.query))
            }
            "textDocument/definition" => {
                let p: GotoDefinitionParams = params(req.params)?;
                let tdp = p.text_document_position_params;
                let locations = self.definitions(&tdp.text_document.uri, tdp.position);
                json((!locations.is_empty()).then_some(GotoDefinitionResponse::Array(locations)))
            }
            "textDocument/hover" => {
                let p: HoverParams = params(req.params)?;
                let tdp = p.text_document_position_params;
                json(self.hover(&tdp.text_document.uri, tdp.position))
            }
            _ => Err((lsp_server::ErrorCode::MethodNotFound as i32, format!("unhandled method {}", req.method))),
        }
    }

    fn workspace_symbols(&self, query: &str) -> Vec<SymbolInformation> {
        let q = query.to_lowercase();
        let mut hits: Vec<(u8, &str, &index::File, &index::Entry)> = Vec::new();
        for file in self.index.files.values() {
            for e in &file.entries {
                let name = e.name.to_lowercase();
                let rank = if name == q {
                    0
                } else if name.starts_with(&q) {
                    1
                } else if name.contains(&q) {
                    2
                } else if subsequence(&q, &name) {
                    3
                } else {
                    continue;
                };
                hits.push((rank, &e.name, file, e));
            }
        }
        hits.sort_by(|a, b| (a.0, a.1, a.2.uri.as_str()).cmp(&(b.0, b.1, b.2.uri.as_str())));
        hits.truncate(256);
        #[allow(deprecated)]
        hits.into_iter()
            .map(|(_, _, f, e)| SymbolInformation {
                name: e.name.clone(),
                kind: e.kind,
                tags: None,
                deprecated: None,
                location: Location::new(f.uri.clone(), e.range),
                container_name: e.container.clone(),
            })
            .collect()
    }

    /// The name under the cursor, the last path segment before it, and an out-of-line module's
    /// candidate files.
    fn name_at(&mut self, uri: &Url, pos: Position) -> Option<(String, Range, Option<String>, Vec<PathBuf>)> {
        let path = path_of(uri);
        self.with_doc(&path, |d| {
            let node = syntax::name_at(d, d.offset(pos))?;
            let files = syntax::out_of_line_mod(d, node).map(|m| mod_files(&path, m)).unwrap_or_default();
            Some((d.text(node).to_string(), d.range(node), syntax::qualifier(d, node).map(str::to_string), files))
        })
        .flatten()
    }

    /// Items named like the identifier under the cursor, best first. Name-based: an item's own
    /// name is itself; otherwise the same file wins, unless a qualifier (`Tally::new`) picks a
    /// container or a directory.
    fn resolve(&mut self, uri: &Url, pos: Position) -> (Vec<(PathBuf, Location)>, Vec<PathBuf>) {
        let Some((name, at, qualifier, files)) = self.name_at(uri, pos) else { return (Vec::new(), Vec::new()) };
        let here = path_of(uri);
        let mut hits: Vec<(u8, PathBuf, Location)> = Vec::new();
        for (path, file) in &self.index.files {
            for e in file.entries.iter().filter(|e| e.name == name) {
                let mut score = 0;
                if let Some(q) = &qualifier {
                    if e.container.as_deref() == Some(q) {
                        score += 4;
                    }
                    if path.components().any(|c| c.as_os_str() == q.as_str()) {
                        score += 1;
                    }
                }
                if *path == here {
                    score += if e.range == at { 16 } else { 2 };
                }
                hits.push((score, path.clone(), Location::new(file.uri.clone(), e.range)));
            }
        }
        let best = hits.iter().map(|h| h.0).max().unwrap_or(0);
        hits.retain(|h| h.0 == best);
        hits.sort_by(|a, b| (a.2.uri.as_str(), a.2.range.start).cmp(&(b.2.uri.as_str(), b.2.range.start)));
        hits.truncate(50);
        (hits.into_iter().map(|(_, p, l)| (p, l)).collect(), files)
    }

    fn definitions(&mut self, uri: &Url, pos: Position) -> Vec<Location> {
        let (hits, files) = self.resolve(uri, pos);
        let files: Vec<Location> = files
            .into_iter()
            .filter_map(|f| Url::from_file_path(f).ok())
            .map(|u| Location::new(u, Range::default()))
            .collect();
        if !files.is_empty() {
            return files;
        }
        hits.into_iter().map(|(_, l)| l).collect()
    }

    fn hover(&mut self, uri: &Url, pos: Position) -> Option<Hover> {
        let (hits, _) = self.resolve(uri, pos);
        let (path, loc) = hits.first()?.clone();
        let mut md = self.with_doc(&path, |d| {
            let start = d.offset(loc.range.start);
            let name = d.tree.root_node().named_descendant_for_byte_range(start, start)?;
            Some(syntax::hover_markdown(d, syntax::item_named(name)?))
        })??;
        if hits.len() > 1 {
            md.push_str(&format!("\n\n---\n\n*{} other items have this name.*", hits.len() - 1));
        }
        Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: md }), range: None })
    }
}

fn path_of(uri: &Url) -> PathBuf {
    uri.to_file_path().map(|p| canonical(&p)).unwrap_or_else(|_| PathBuf::from(uri.as_str()))
}

/// Where `mod name;` in `file` lives: beside a `lib.rt`, `main.rt` or `mod.rt`, and in a
/// directory named after any other file.
fn mod_files(file: &Path, name: &str) -> Vec<PathBuf> {
    let Some(dir) = file.parent() else { return Vec::new() };
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let base = if matches!(stem, "lib" | "main" | "mod") { dir.to_path_buf() } else { dir.join(stem) };
    [base.join(format!("{name}.rt")), base.join(name).join("mod.rt")].into_iter().filter(|p| p.is_file()).collect()
}

fn subsequence(needle: &str, hay: &str) -> bool {
    let mut hay = hay.chars();
    needle.chars().all(|c| hay.any(|h| h == c))
}

#[allow(deprecated)]
fn to_document_symbols(syms: Vec<syntax::Sym>) -> Vec<DocumentSymbol> {
    syms.into_iter()
        .map(|s| DocumentSymbol {
            name: s.name,
            detail: s.detail,
            kind: s.kind,
            tags: None,
            deprecated: None,
            range: s.range,
            selection_range: s.selection,
            children: (!s.children.is_empty()).then(|| to_document_symbols(s.children)),
        })
        .collect()
}
