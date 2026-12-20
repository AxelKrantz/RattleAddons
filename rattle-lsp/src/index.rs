//! The workspace index: every item's name, kind, location and container, per file.

use crate::syntax::{self, Doc, Sym};
use lsp_types::{Range, SymbolKind, Url};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Entry {
    pub name: String,
    pub kind: SymbolKind,
    /// The range of the name.
    pub range: Range,
    pub container: Option<String>,
}

pub struct File {
    pub uri: Url,
    pub entries: Vec<Entry>,
    pub has_errors: bool,
}

#[derive(Default)]
pub struct Index {
    /// Keyed by canonical path, so a symlink and its target, or `/tmp` and `/private/tmp`, are one file.
    pub files: HashMap<PathBuf, File>,
}

pub fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn entries(doc: &Doc) -> Vec<Entry> {
    fn flatten(syms: Vec<Sym>, container: Option<&str>, out: &mut Vec<Entry>) {
        for s in syms {
            if s.kind != SymbolKind::OBJECT {
                out.push(Entry { name: s.name, kind: s.kind, range: s.selection, container: container.map(str::to_string) });
            }
            flatten(s.children, Some(&s.key), out);
        }
    }
    let mut out = Vec::new();
    flatten(syntax::outline(doc), None, &mut out);
    out
}

impl Index {
    pub fn update(&mut self, path: PathBuf, uri: Url, doc: &Doc) {
        let has_errors = doc.tree.root_node().has_error();
        self.files.insert(path, File { uri, entries: entries(doc), has_errors });
    }

    pub fn symbol_count(&self) -> usize {
        self.files.values().map(|f| f.entries.len()).sum()
    }

    /// Indexes every `.rt` file under `roots`, on all cores. Directory symlinks aren't followed.
    pub fn build(roots: &[PathBuf]) -> Index {
        let mut paths = Vec::new();
        for root in roots {
            walk(&canonical(root), &mut paths);
        }
        let mut seen = std::collections::HashSet::new();
        let paths: Vec<(PathBuf, PathBuf)> =
            paths.into_iter().map(|p| (canonical(&p), p)).filter(|(c, _)| seen.insert(c.clone())).collect();
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut index = Index::default();
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut parser = syntax::parser();
                        let mut out = Vec::new();
                        while let Some((key, path)) = paths.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                            let Ok(text) = std::fs::read_to_string(path) else { continue };
                            let Ok(uri) = Url::from_file_path(key) else { continue };
                            let doc = Doc::parse(&mut parser, text);
                            let has_errors = doc.tree.root_node().has_error();
                            out.push((key.clone(), File { uri, entries: entries(&doc), has_errors }));
                        }
                        out
                    })
                })
                .collect();
            for h in handles {
                index.files.extend(h.join().expect("an indexing thread panicked"));
            }
        });
        index
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(ty) = entry.file_type() else { continue };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if ty.is_dir() {
            // `target` is a crate's name in Rattle's tree; only Cargo's own (with a CACHEDIR.TAG) is skipped.
            let cargo_target = name == "target" && path.join("CACHEDIR.TAG").exists();
            if !(name.starts_with('.') || cargo_target || name == "node_modules" || name.starts_with("bazel-")) {
                walk(&path, out);
            }
        } else if name.ends_with(".rt") && path.is_file() {
            out.push(path);
        }
    }
}
