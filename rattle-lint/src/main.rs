//! rattle-lint: a syntax-level linter for Rattle.
//!
//! `rattle-lint [--lint NAME=allow|warn]... [--json] PATHS...`

mod lint;

use lint::{Context, Diagnostic, Level, LINTS};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: rattle-lint [--lint NAME=allow|warn]... [--json] [--list] PATHS...";

fn main() {
    let mut levels: HashMap<&'static str, Level> = LINTS.iter().map(|l| (l.name, l.default)).collect();
    let mut json = false;
    let mut paths = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--json" => json = true,
            "--list" => {
                for l in LINTS {
                    println!("{:<20} {:<5} {}", l.name, if l.default == Level::Warn { "warn" } else { "allow" }, l.summary);
                }
                return;
            }
            "--lint" => {
                let Some(spec) = args.next() else { usage("`--lint` needs NAME=LEVEL") };
                let Some((name, level)) = spec.split_once('=') else { usage("`--lint` needs NAME=LEVEL") };
                let level = match level {
                    "allow" => Level::Allow,
                    "warn" => Level::Warn,
                    _ => usage(&format!("unknown level `{level}`")),
                };
                if name == "all" {
                    levels.values_mut().for_each(|l| *l = level);
                } else {
                    let Some(l) = LINTS.iter().find(|l| l.name == name) else { usage(&format!("unknown lint `{name}`")) };
                    levels.insert(l.name, level);
                }
            }
            s if s.starts_with('-') => usage(&format!("unknown option `{s}`")),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if paths.is_empty() {
        usage("no paths given");
    }

    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for p in &paths {
        if p.is_dir() {
            collect(p, &mut seen, &mut files);
        } else if p.is_file() {
            if seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone())) {
                files.push(p.clone());
            }
        } else {
            eprintln!("rattle-lint: no such file or directory: {}", p.display());
            std::process::exit(2);
        }
    }

    // Files are independent, so each thread takes a share, with its own parser.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = files.len().div_ceil(threads).max(1);
    let (mut found, mut broken) = (Vec::new(), 0);
    std::thread::scope(|s| {
        let handles: Vec<_> = files.chunks(share).map(|part| s.spawn(|| check(part, &levels))).collect();
        for h in handles {
            let (f, b) = h.join().expect("a linting thread panicked");
            found.extend(f);
            broken += b;
        }
    });

    if json {
        let items: Vec<_> = found
            .iter()
            .map(|(f, d)| {
                serde_json::json!({
                    "file": f.display().to_string(), "line": d.line, "column": d.col,
                    "end_line": d.end_line, "end_column": d.end_col,
                    "level": "warning", "lint": d.lint, "message": d.message,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    } else {
        for (f, d) in &found {
            println!("{}:{}:{}: warning[{}]: {}", f.display(), d.line, d.col, d.lint, d.message);
        }
    }
    let warned: HashSet<_> = found.iter().map(|(f, _)| f).collect();
    eprintln!("rattle-lint: {} warnings in {} of {} files", found.len(), warned.len(), files.len());
    if broken > 0 {
        eprintln!("rattle-lint: {broken} files have syntax errors; their lints may be incomplete");
    }
    std::process::exit(if found.is_empty() { 0 } else { 1 });
}

/// Lints some files, and counts those with a syntax error.
fn check(files: &[PathBuf], levels: &HashMap<&'static str, Level>) -> (Vec<(PathBuf, Diagnostic)>, usize) {
    let mut parser = lint::parser();
    let mut crates = Crates::default();
    let mut found = Vec::new();
    let mut broken = 0;
    for f in files {
        let Ok(text) = std::fs::read_to_string(f) else {
            eprintln!("rattle-lint: can't read {}", f.display());
            continue;
        };
        let Some(tree) = parser.parse(&text, None) else { continue };
        if tree.root_node().has_error() {
            broken += 1;
        }
        let ctx = crates.context(&mut parser, f);
        for d in lint::lint(&text, &tree, ctx) {
            if levels[d.lint] == Level::Warn {
                found.push((f.clone(), d));
            }
        }
    }
    (found, broken)
}

fn usage(msg: &str) -> ! {
    eprintln!("rattle-lint: {msg}\n{USAGE}");
    std::process::exit(2);
}

/// Every `.rt` file below `dir`, each once, by canonical path.
fn collect(dir: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(canon) = dir.canonicalize() else { return };
    if !seen.insert(canon) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(&p, seen, out);
        } else if p.extension().is_some_and(|e| e == "rt")
            && p.is_file()
            && seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone()))
        {
            out.push(p);
        }
    }
}

/// Finds each file's crate root and the module files above it, and reads their inner attributes.
#[derive(Default)]
struct Crates {
    attrs: HashMap<PathBuf, lint::InnerAttrs>,
}

impl Crates {
    fn attrs(&mut self, parser: &mut tree_sitter::Parser, file: &Path) -> lint::InnerAttrs {
        if let Some(a) = self.attrs.get(file) {
            return a.clone();
        }
        let a = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| parser.parse(&text, None).map(|t| lint::inner_attrs(&text, t.root_node())))
            .unwrap_or_default();
        self.attrs.insert(file.to_path_buf(), a.clone());
        a
    }

    /// The root is `lib.*` or `main.*` in the nearest folder named `src` above the file. Without
    /// one (Bazel can name any file as a root), see `beside_a_root`; the crate isn't then taken
    /// to be a library.
    fn context(&mut self, parser: &mut tree_sitter::Parser, file: &Path) -> Context {
        let rs_file = file.extension().is_some_and(|e| e == "rs");
        let mut ctx = Context { rs_file, ..Context::default() };
        let src = file.ancestors().skip(1).find(|d| d.file_name().is_some_and(|n| n == "src"));
        let find = |stem: &str| {
            let src = src?;
            ["rt", "rs"].iter().map(|e| src.join(format!("{stem}.{e}"))).find(|p| p.is_file())
        };
        let Some(root) = find("lib").or_else(|| find("main")) else { return self.beside_a_root(parser, file, ctx) };
        let src = src.expect("a root was found in it");
        ctx.library = root.file_stem().is_some_and(|s| s == "lib");
        if root == file {
            return ctx;
        }
        let root_attrs = self.attrs(parser, &root);
        ctx.crate_marked = root_attrs.marked;
        let mut test_mods = root_attrs.test_mods.clone();
        // A `.rs` root is in the dialect alone; its `.rt` submodules are plain Rattle.
        let mut rust = root.extension().is_some_and(|e| e == "rt") && root_attrs.dialect == Some(true);

        // The modules between the root and the file: `src/a/b/c.rt` is below `a` and `a::b`.
        let rel = file.strip_prefix(src).unwrap_or(file);
        let mut dirs: Vec<_> = rel.parent().map(|p| p.components().collect()).unwrap_or_default();
        let own_name = if file.file_stem().is_some_and(|s| s == "mod") {
            dirs.pop() // `a/b/mod.rt` is `a::b` itself
        } else {
            file.file_stem().map(std::path::Component::Normal)
        };
        let own_name = own_name.map(|c| c.as_os_str().to_string_lossy().to_string());
        let mut at = src.to_path_buf();
        for d in dirs {
            let name = d.as_os_str().to_string_lossy().to_string();
            ctx.test_only |= test_mods.contains(&name);
            test_mods.clear();
            let candidates = [
                (at.join(format!("{name}.rt")), false),
                (at.join(&name).join("mod.rt"), false),
                (at.join(format!("{name}.rs")), true),
                (at.join(&name).join("mod.rs"), true),
            ];
            if let Some((m, is_rs)) = candidates.into_iter().find(|(p, _)| p.is_file()) {
                let attrs = self.attrs(parser, &m);
                test_mods = attrs.test_mods;
                if is_rs {
                    rust = false;
                } else if let Some(d) = attrs.dialect {
                    rust = d;
                }
            }
            at = at.join(&name);
        }
        ctx.test_only |= own_name.is_some_and(|n| test_mods.contains(&n));
        ctx.rust_dialect = rust;
        ctx
    }

    /// With no `src/` root, a root that Bazel names may sit beside the file, as `x.rt` with
    /// `mod helper;` beside `helper.rt`. Each such file in the same folder passes on its dialect,
    /// its marks and its `#[cfg(test)]`. If they differ, the dialect wins, so that a plain-Rattle
    /// lint stays quiet.
    fn beside_a_root(&mut self, parser: &mut tree_sitter::Parser, file: &Path, mut ctx: Context) -> Context {
        let (Some(dir), Some(stem)) = (file.parent(), file.file_stem()) else { return ctx };
        let stem = stem.to_string_lossy().to_string();
        let Ok(entries) = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }) else { return ctx };
        let mut siblings: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        siblings.sort();
        for p in siblings {
            let ext = p.extension().map(|e| e.to_string_lossy().to_string());
            if p.file_name() == file.file_name() || !matches!(ext.as_deref(), Some("rt" | "rs")) || !p.is_file() {
                continue;
            }
            let attrs = self.attrs(parser, &p);
            if attrs.mods.contains(&stem) {
                ctx.rust_dialect |= ext.as_deref() == Some("rt") && attrs.dialect == Some(true);
                ctx.crate_marked |= attrs.marked;
                ctx.test_only |= attrs.test_mods.contains(&stem);
            }
        }
        ctx
    }
}
