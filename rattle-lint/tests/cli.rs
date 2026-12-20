//! The command line, over small crates written to a scratch folder: crate roots, the dialect and
//! test-only modules across files, levels, the output formats and exit codes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn run(args: &[&str], dir: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rattle-lint")).args(args).arg(dir).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap().replace(&format!("{}/", dir.display()), "");
    (out.status.code().unwrap(), text, String::from_utf8(out.stderr).unwrap())
}

#[test]
fn modules_across_files() {
    let dir = tree(
        "modules",
        &[
            ("src/lib.rt", "#![dialect(Rust)]\nmod a;\nmod b;\n#[cfg(test)]\nmod t;\npub fn root() {}\n"),
            ("src/a.rt", "mod inner;\npub fn in_dialect() {}\n"),
            ("src/a/inner.rt", "pub fn still_in_dialect() {}\n"),
            ("src/b/mod.rt", "#![dialect(Rattle)]\nmod c;\npub fn plain() { println!(\"x\"); }\n"),
            ("src/b/c.rt", "pub fn plain_too() {}\n"),
            ("src/t.rt", "pub fn helper() { println!(\"x\"); }\n"),
        ],
    );
    let (code, out, _) = run(&["--lint", "uncontracted_pub_fn=warn", "--lint", "print_in_library=warn"], &dir);
    assert_eq!(code, 1);
    let mut lines: Vec<_> = out.lines().collect();
    lines.sort();
    assert_eq!(
        lines,
        [
            "src/b/c.rt:1:8: warning[uncontracted_pub_fn]: public fn `plain_too` has no contract, so it is proved only safe",
            "src/b/mod.rt:3:18: warning[print_in_library]: `println!` in a library crate",
            "src/b/mod.rt:3:8: warning[uncontracted_pub_fn]: public fn `plain` has no contract, so it is proved only safe",
        ]
    );
}

#[test]
fn crate_defaults_and_binaries() {
    let dir = tree(
        "defaults",
        &[
            ("src/main.rt", "#![total]\nmod m;\npub fn f() {}\n"),
            ("src/m.rt", "pub fn g() { println!(\"x\"); }\n#[partial]\npub fn h() {}\n"),
            ("lone.rt", "pub fn lone() {}\n"),
        ],
    );
    let (_, out, _) = run(&["--lint", "all=warn"], &dir);
    let mut lines: Vec<_> = out.lines().collect();
    lines.sort();
    // A binary isn't a library, and a file outside `src/` is its own root.
    assert_eq!(
        lines,
        [
            "lone.rt:1:8: warning[uncontracted_pub_fn]: public fn `lone` has no contract, so it is proved only safe",
            "src/m.rt:3:8: warning[uncontracted_pub_fn]: public fn `h` has no contract, so it is proved only safe",
        ]
    );
}

#[test]
fn levels_json_and_exit_codes() {
    let dir = tree("levels", &[("src/main.rt", "fn main() {\n    todo!();\n}\n")]);
    let (code, out, _) = run(&[], &dir);
    assert_eq!((code, out.as_str()), (1, "src/main.rt:2:5: warning[leftover_macro]: `todo!` left in code\n"));

    let (code, out, _) = run(&["--json"], &dir);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(code, 1);
    assert_eq!(v[0]["lint"], "leftover_macro");
    assert_eq!((v[0]["line"].as_u64(), v[0]["column"].as_u64(), v[0]["end_column"].as_u64()), (Some(2), Some(5), Some(9)));

    let (code, out, _) = run(&["--lint", "leftover_macro=allow"], &dir);
    assert_eq!((code, out.as_str()), (0, ""));
    let (code, out, _) = run(&["--json", "--lint", "all=allow"], &dir);
    assert_eq!((code, out.trim()), (0, "[]"));

    for bad in [&["--lint", "nope=warn"][..], &["--lint", "leftover_macro=deny"], &["--lint"], &["--frob"]] {
        let (code, _, err) = run(bad, &dir);
        assert_eq!(code, 2, "{bad:?}: {err}");
    }
}

#[test]
fn test_modules_and_roots_beside() {
    let dir = tree(
        "beside",
        &[
            ("src/lib.rt", "//! Doc.\n#[cfg(test)]\nmod a;\n/// Doc.\npub fn kept() {}\n"),
            ("src/a.rt", "mod inner;\npub fn helper() { println!(\"x\"); }\n"),
            ("src/a/inner.rt", "pub fn nested() {}\n"),
            // Bazel names `runs.rt` as a root; `outer.rt` is its module.
            ("programs/runs.rt", "#![dialect(Rust)]\nmod outer;\nfn main() {}\n"),
            ("programs/outer.rt", "pub fn in_dialect() {}\n"),
            ("programs/alone.rt", "pub fn plain() {}\n"),
        ],
    );
    let (_, out, _) = run(&["--lint", "all=warn"], &dir);
    let lines: Vec<_> = out.lines().collect();
    assert_eq!(
        lines,
        [
            "programs/alone.rt:1:8: warning[uncontracted_pub_fn]: public fn `plain` has no contract, so it is proved only safe",
            "src/lib.rt:5:8: warning[uncontracted_pub_fn]: public fn `kept` has no contract, so it is proved only safe",
        ]
    );
}
