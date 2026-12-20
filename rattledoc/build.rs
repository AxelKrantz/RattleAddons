// Compiles the Rattle grammar from ../tree-sitter-rattle into this binary.
fn main() {
    let dir = std::path::Path::new("../tree-sitter-rattle/src");
    cc::Build::new()
        .include(dir)
        .file(dir.join("parser.c"))
        .file(dir.join("scanner.c"))
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-unused-but-set-variable")
        .flag_if_supported("-Wno-trigraphs")
        .compile("tree-sitter-rattle");
    for f in ["parser.c", "scanner.c"] {
        println!("cargo:rerun-if-changed={}", dir.join(f).display());
    }
}
