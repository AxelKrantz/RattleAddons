//! rattledoc: static HTML documentation for Rattle crates.

mod extract;
mod render;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage: rattledoc [-o OUT_DIR] CRATE_DIR...

Reads each crate from CRATE_DIR/src/lib.rt (or main.rt), follows its `mod`s, and
writes one HTML page per public module into OUT_DIR (default: ./doc), with source
pages and a search index shared by all the crates given.";

fn main() -> ExitCode {
    let mut out = PathBuf::from("doc");
    let mut crates = vec![];
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" | "--out" => match args.next() {
                Some(o) => out = o.into(),
                None => return usage(),
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ if a.starts_with('-') => return usage(),
            _ => crates.push(PathBuf::from(a)),
        }
    }
    if crates.is_empty() {
        return usage();
    }
    let start = Instant::now();
    let mut index = vec![];
    let mut listed = vec![];
    let mut ok = true;
    for dir in &crates {
        let name = dir.canonicalize().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "crate".into());
        let k = match extract::load(dir, &name) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("rattledoc: {e}");
                return ExitCode::FAILURE;
            }
        };
        let audit = extract::audit(&k, &dir.join("src"));
        let totals = match render::write_crate(&k, &out, &mut index) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("rattledoc: writing {}: {e}", out.display());
                return ExitCode::FAILURE;
            }
        };
        let marked: usize = k.stats.outcomes.iter().filter(|(w, _)| w.starts_with("rendered")).map(|(_, n)| n).sum();
        let written = totals.items + totals.pages - 1;
        println!("{name}: files={} pages={} items_rendered={} fields_and_variants={}", k.files.len(), totals.pages, totals.items, totals.members);
        if written != marked {
            println!("{name}: MISMATCH {marked} item nodes marked rendered, {written} written (items + modules)");
            ok = false;
        }
        println!("{name}: audit tree_items={} with_outcome={} in_fn_bodies={} unaccounted={}", audit.tree_items, audit.with_outcome, audit.in_bodies, audit.unaccounted.len());
        for (what, n) in &k.stats.outcomes {
            println!("{name}:   {n:6} {what}");
        }
        println!("{name}: doc_lines={} in_macro_bodies={} orphan_doc_lines={}", audit.doc_lines, audit.docs_in_macros, audit.orphan_docs.len());
        for d in &audit.orphan_docs {
            println!("{name}: doc comment documents nothing: {d}");
        }
        for u in &audit.unaccounted {
            println!("{name}: UNACCOUNTED {u}");
        }
        for f in &audit.unreached_files {
            println!("{name}: file not reached by any mod: {f}");
        }
        for f in &k.stats.missing_mod_files {
            println!("{name}: mod file missing: {f}");
        }
        for f in &k.stats.parse_errors {
            println!("{name}: parse errors in {f}");
        }
        ok &= audit.unaccounted.is_empty();
        listed.push((name, k.modules[0].docs.clone()));
    }
    if let Err(e) = render::write_shared(&out, &listed, &index) {
        eprintln!("rattledoc: writing {}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    println!("index_entries={} time_ms={} out={}", index.len(), start.elapsed().as_millis(), out.display());
    if ok { ExitCode::SUCCESS } else { ExitCode::from(2) }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}
