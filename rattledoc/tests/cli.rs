//! Runs the binary over tests/fixtures/demo and checks the pages it writes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(crate_dir: &Path, out: &Path) -> String {
    let _ = std::fs::remove_dir_all(out);
    let o = Command::new(env!("CARGO_BIN_EXE_rattledoc")).arg("-o").arg(out).arg(crate_dir).output().unwrap();
    let stdout = String::from_utf8(o.stdout).unwrap();
    assert!(o.status.success(), "rattledoc failed: {stdout}\n{}", String::from_utf8_lossy(&o.stderr));
    stdout
}

fn out_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/demo")
}

/// The section of `page` for the item with this anchor and its members.
fn section<'a>(page: &'a str, id: &str) -> &'a str {
    let open = "<section class=\"item\" id=\"";
    let start = page.find(&format!("{open}{id}\">")).unwrap_or_else(|| panic!("no item {id}"));
    let mut end = page.len();
    let mut at = start + 1;
    while let Some(e) = page[at..].find(open) {
        let next = at + e;
        if !page[next + open.len()..].starts_with(&format!("{id}.")) {
            end = next;
            break;
        }
        at = next + 1;
    }
    &page[start..end]
}

#[test]
fn fixture_pages() {
    let out = out_dir("demo");
    let stdout = run(&fixture(), &out);
    let root = std::fs::read_to_string(out.join("demo/index.html")).unwrap();

    // `max`: its doc text, its attributes and its contract, verbatim.
    let max = section(&root, "fn.max");
    assert!(max.contains("<pre class=\"sig\"><code><span class=\"attr\">#[inline]</span>\n<span class=\"attr\">#[total]</span>\npub fn max(x: u8, y: u8) -&gt; u8</code></pre>"), "{max}");
    assert!(max.contains("<div class=\"contract\"><h4>Contract</h4><pre><code>ensures { result ≡ specs.larger x y }</code></pre></div>"), "{max}");
    assert!(max.contains("<p>The larger of two bytes.</p>\n<p>Ties give <code>x</code>.</p>"), "{max}");
    assert!(max.contains("href=\"../src/demo/src/lib.rt.html#L16-L20\""), "{max}");

    // Several clauses, with `*` and a name, in source order.
    let div = section(&root, "fn.div");
    assert!(div.contains("<pre><code>requires* nonzero { y ≠ 0 }\ntotal_if { y ≠ 0 }\npanics_only_if { y ≡ 0 }</code></pre>"), "{div}");

    // Private items and members stay out; `pub(crate)` isn't public.
    assert!(!root.contains("secret"));
    assert!(!root.contains("crate_only"));
    assert!(!root.contains("internal"));
    assert!(!root.contains("pub count: u8, hidden"));

    // A struct's ghost fields are its invariants; a trait method's contract is shown.
    let tally = section(&root, "struct.Tally");
    assert!(tally.contains("<h4>Invariants</h4><pre><code>ghost even: { count % 2 ≡ 0 }</code></pre>"), "{tally}");
    assert!(tally.contains("pub count: u8") && tally.contains("1 private member not shown."), "{tally}");
    let score = section(&root, "trait.Score");
    assert!(score.contains("ensures { result ≡ value self.now }") && score.contains("The score as a byte."), "{score}");
    assert!(root.contains("pub fn new() -&gt; Tally") && root.contains("ensures { result.count ≡ 0 }"));

    // The crate's `//!` docs and inner attribute; the exported macro on the crate page.
    assert!(root.contains("<p>A small crate for rattledoc's tests.</p>"));
    assert!(root.contains("#![total]"));
    assert!(root.contains("id=\"macro.twice\""));

    // A pub item of a private module goes on the parent's page, marked as such.
    assert!(section(&root, "fn.helper").contains("Written in the private module <code>demo::hidden</code>."));

    // `mod x;` in a non-root file is x's sibling directory; an inline mod's `mod y;` nests below it.
    let shapes = std::fs::read_to_string(out.join("demo/shapes/index.html")).unwrap();
    // A module's outer `///` and inner `//!` docs are separate paragraphs.
    assert!(shapes.contains("<p>Outer docs of shapes.</p>\n<p>Shapes.</p>"), "{shapes}");
    assert!(shapes.contains("id=\"fn.from_deep\"") && shapes.contains("demo::shapes::deep"));
    let leaf = std::fs::read_to_string(out.join("demo/shapes/inner/leaf/index.html")).unwrap();
    assert!(leaf.contains("A leaf, found at shapes/inner/leaf.rt.") && leaf.contains("id=\"fn.in_leaf\""));

    // Source pages and the search index.
    let src = std::fs::read_to_string(out.join("src/demo/src/lib.rt.html")).unwrap();
    assert!(src.contains("id=\"L16\""));
    let index: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(out.join("search-index.json")).unwrap()).unwrap();
    let max_entry = index.as_array().unwrap().iter().find(|e| e["p"] == "demo::max").expect("demo::max in index");
    assert_eq!(max_entry["u"], "demo/index.html#fn.max");
    assert_eq!(max_entry["d"], "The larger of two bytes.");
    assert!(index.as_array().unwrap().iter().any(|e| e["p"] == "demo::Tally::new"));
    assert!(std::fs::read_to_string(out.join("search-index.js")).unwrap().starts_with("window.RATTLEDOC_INDEX = ["));

    // The audit: every item node has an outcome, except the one inside `div`'s body,
    // and the file that no `mod` names is reported.
    assert!(stdout.contains("demo: audit tree_items=29 with_outcome=28 in_fn_bodies=1 unaccounted=0"), "{stdout}");
    assert!(stdout.contains("demo: doc_lines=18 in_macro_bodies=0 orphan_doc_lines=0"), "{stdout}");
    assert!(stdout.contains("demo: file not reached by any mod: src/orphan.rt"), "{stdout}");
    assert!(stdout.contains("demo: files=5 pages=4 items_rendered=20 fields_and_variants=3"), "{stdout}");
}

/// The `max` in Rattle's own tests, when the checkout is there.
#[test]
fn upstream_separate_a() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/rattle/rattle/tests/programs/separate/a");
    if !dir.exists() {
        eprintln!("skipped: {} is missing", dir.display());
        return;
    }
    let out = out_dir("separate-a");
    run(&dir, &out);
    let page = std::fs::read_to_string(out.join("a/index.html")).unwrap();
    let max = section(&page, "fn.max");
    assert!(max.contains("ensures { result ≡ specs.larger x y }"), "{max}");
    assert!(max.contains("#[total]"), "{max}");
    let best = section(&page, "fn.best");
    assert!(best.contains("total_if { T-Score.score-total_if this-call x × T-Score.score-total_if this-call y }"), "{best}");
    assert!(page.contains("<p>The bottom crate. <code>best</code> calls back into crates that don't exist yet.</p>"));
    // `pause` is private.
    assert!(!page.contains("fn.pause"));
}
