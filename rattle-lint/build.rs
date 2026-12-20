fn main() {
    let src = std::path::Path::new("../tree-sitter-rattle/src");
    cc::Build::new()
        .include(src)
        .file(src.join("parser.c"))
        .file(src.join("scanner.c"))
        .warnings(false)
        .opt_level(2)
        .compile("tree-sitter-rattle");
    for f in ["parser.c", "scanner.c", "tree_sitter/parser.h"] {
        println!("cargo:rerun-if-changed={}", src.join(f).display());
    }
}
