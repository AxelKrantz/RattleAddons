//! The lints. Everything here reads one parsed file, plus the few facts about its crate that
//! `Context` carries.

use std::collections::HashMap;
use tree_sitter::{Language, Node, Parser};

extern "C" {
    fn tree_sitter_rattle() -> *const ();
}

pub fn parser() -> Parser {
    // SAFETY: the generated parser exports this function with the signature tree-sitter expects.
    let lang = unsafe { tree_sitter_language::LanguageFn::from_raw(tree_sitter_rattle) };
    let mut parser = Parser::new();
    parser.set_language(&Language::new(lang)).expect("grammar ABI matches the tree-sitter crate");
    parser
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Allow,
    Warn,
}

pub struct Lint {
    pub name: &'static str,
    pub default: Level,
    pub summary: &'static str,
}

pub const LINTS: &[Lint] = &[
    Lint { name: "leftover_macro", default: Level::Warn, summary: "`todo!`, `unimplemented!` or `dbg!` left in code" },
    Lint { name: "empty_clause", default: Level::Warn, summary: "a contract clause with nothing between its braces" },
    Lint { name: "empty_test", default: Level::Warn, summary: "a `#[test]` fn that calls and asserts nothing, so it tests nothing" },
    Lint { name: "print_in_library", default: Level::Allow, summary: "`print!`/`println!`/`eprint!`/`eprintln!` in a library crate" },
    Lint { name: "missing_docs", default: Level::Allow, summary: "a `pub` item of a library crate with no doc comment" },
    Lint { name: "uncontracted_pub_fn", default: Level::Allow, summary: "a `pub fn` in plain Rattle with no contract, so it is proved only safe" },
    Lint { name: "todo_comment", default: Level::Allow, summary: "a comment with TODO, FIXME or XXX" },
];

/// What a file can't tell about itself: facts about its crate and the modules above it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Context {
    /// The crate's root is `lib.rt` or `lib.rs`.
    pub library: bool,
    /// The modules above this file put it in the Rust dialect.
    pub rust_dialect: bool,
    /// The file is a `.rs` file, so it is in the Rust dialect whatever its parents say.
    pub rs_file: bool,
    /// The crate's root has `#![total]` or `#![never_panics]`.
    pub crate_marked: bool,
    /// A module above declares this one as `#[cfg(test)] mod name;`, so all of it is test code.
    pub test_only: bool,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub lint: &'static str,
    pub message: String,
    /// 1-based line and column (in characters), as rustc prints them.
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
    /// 0-based row of the item's first attribute or doc comment, for suppression.
    anchor_row: usize,
}

/// The inner attributes of a file's top level, or of an inline module's body, that matter here.
#[derive(Default, Clone)]
pub struct InnerAttrs {
    pub dialect: Option<bool>, // Some(true): Rust, Some(false): Rattle
    pub marked: bool,
    /// The modules declared as `mod name;`, and those of them under `#[cfg(test)]`.
    pub mods: Vec<String>,
    pub test_mods: Vec<String>,
}

pub fn inner_attrs(text: &str, list: Node) -> InnerAttrs {
    let mut out = InnerAttrs::default();
    let mut c = list.walk();
    let children: Vec<Node> = list.named_children(&mut c).collect();
    for (i, n) in children.iter().enumerate() {
        match n.kind() {
            "inner_attribute_item" => match compact(&text[n.byte_range()]).as_str() {
                "#![dialect(Rust)]" => out.dialect = Some(true),
                "#![dialect(Rattle)]" => out.dialect = Some(false),
                "#![total]" | "#![never_panics]" => out.marked = true,
                _ => {}
            },
            "mod_item" if n.child_by_field_name("body").is_none() => {
                let lead = children[..i].iter().rev().take_while(|a| matches!(a.kind(), "attribute_item" | "line_comment" | "block_comment"));
                let test = lead.into_iter().any(|a| compact(&text[a.byte_range()]) == "#[cfg(test)]");
                if let Some(name) = n.child_by_field_name("name") {
                    out.mods.push(text[name.byte_range()].to_string());
                    if test {
                        out.test_mods.push(text[name.byte_range()].to_string());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn compact(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A call, a macro call (`assert!` among them) or a `prove!`: anything that can check something.
/// A helper such as `check(..)` usually asserts, so any call counts.
fn calls_anything(body: Node) -> bool {
    let mut found = false;
    visit(body, &mut |n| found |= matches!(n.kind(), "call_expression" | "macro_invocation" | "prove_expression"));
    found
}

struct Walk<'a> {
    text: &'a str,
    ctx: Context,
    line_starts: Vec<usize>,
    out: Vec<Diagnostic>,
}

#[derive(Clone, Copy)]
struct Scope {
    rust: bool,
    marked: bool,
    test: bool,
    /// Every inline module around this point is `pub`.
    exported: bool,
}

pub fn lint(text: &str, tree: &tree_sitter::Tree, ctx: Context) -> Vec<Diagnostic> {
    let mut line_starts = vec![0];
    line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let mut w = Walk { text, ctx, line_starts, out: Vec::new() };
    let root = tree.root_node();
    let own = inner_attrs(text, root);
    let scope = Scope {
        rust: ctx.rs_file || own.dialect.unwrap_or(ctx.rust_dialect),
        marked: ctx.crate_marked || own.marked,
        test: ctx.test_only,
        exported: true,
    };
    w.items(root, scope);
    visit(root, &mut |n| {
        if matches!(n.kind(), "line_comment" | "block_comment") {
            w.comment(n);
        }
    });
    let allowed = suppressions(text, root);
    let mut out = w.out;
    out.retain(|d| {
        let ok = |row: usize| row > 0 && allowed.get(&(row - 1)).is_some_and(|v| v.iter().any(|n| n == d.lint));
        !(ok(d.line - 1) || ok(d.anchor_row))
    });
    out.sort_by_key(|d| (d.line, d.col));
    out
}

/// `// rattle-lint: allow(a, b)` comments, by 0-based row.
fn suppressions(text: &str, root: Node) -> HashMap<usize, Vec<String>> {
    let mut map: HashMap<usize, Vec<String>> = HashMap::new();
    visit(root, &mut |n| {
        if n.kind() == "line_comment" {
            let body = text[n.byte_range()].trim_start_matches('/').trim();
            if let Some(rest) = body.strip_prefix("rattle-lint:") {
                if let Some(list) = rest.trim().strip_prefix("allow(").and_then(|r| r.split(')').next()) {
                    let names = list.split(',').map(|s| s.trim().to_string());
                    map.entry(n.start_position().row).or_default().extend(names);
                }
            }
        }
    });
    map
}

/// Every node below `n`, and `n`, in order, with one cursor.
fn visit<'t>(n: Node<'t>, f: &mut impl FnMut(Node<'t>)) {
    let mut c = n.walk();
    loop {
        f(c.node());
        if c.goto_first_child() {
            continue;
        }
        loop {
            if c.depth() == 0 {
                return;
            }
            if c.goto_next_sibling() {
                break;
            }
            c.goto_parent();
        }
    }
}

impl<'a> Walk<'a> {
    fn t(&self, n: Node) -> &'a str {
        &self.text[n.byte_range()]
    }

    fn col(&self, byte: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&s| s <= byte) - 1;
        let start = self.line_starts[line];
        let col = self.text.get(start..byte).map_or(0, |s| s.chars().count());
        (line + 1, col + 1)
    }

    fn emit(&mut self, lint: &'static str, span: Node, anchor: Node, message: String) {
        let (line, col) = self.col(span.start_byte());
        let (end_line, end_col) = self.col(span.end_byte());
        self.out.push(Diagnostic { lint, message, line, col, end_line, end_col, anchor_row: anchor.start_position().row });
    }

    /// The attributes and comments right before an item, nearest first, and its anchor: the first
    /// of them that isn't a plain `//` comment, so that a suppression above the attributes counts.
    /// `before` holds the item's earlier siblings. (`prev_sibling` would rescan them each time.)
    fn leading(&self, item: Node<'a>, before: &[Node<'a>]) -> (Vec<Node<'a>>, Node<'a>) {
        let lead: Vec<Node> = before
            .iter()
            .rev()
            .take_while(|n| matches!(n.kind(), "attribute_item" | "line_comment" | "block_comment"))
            .copied()
            .collect();
        let plain = |n: &&Node| n.kind() == "line_comment" && !self.t(**n).starts_with("///");
        let first = lead.iter().rev().find(|n| !plain(n)).copied().unwrap_or(item);
        (lead, first)
    }

    fn attr_names(&self, lead: &[Node]) -> Vec<String> {
        lead.iter()
            .filter(|n| n.kind() == "attribute_item")
            .map(|n| compact(self.t(*n)).trim_start_matches("#[").trim_end_matches(']').to_string())
            .collect()
    }

    fn has_doc(&self, lead: &[Node], item: Node) -> bool {
        let outer = lead.iter().any(|n| {
            let s = self.t(*n);
            match n.kind() {
                "line_comment" => s.starts_with("///") && !s.starts_with("////"),
                "block_comment" => s.starts_with("/**") && !s.starts_with("/***") && s != "/**/",
                _ => compact(s).starts_with("#[doc"),
            }
        });
        // An inline module may document itself with `//!` or `#![doc]` at the top of its body.
        let inner = item.child_by_field_name("body").is_some_and(|b| {
            let mut c = b.walk();
            let found = b.children(&mut c).any(|n| {
                let s = self.t(n);
                (n.kind() == "line_comment" && s.starts_with("//!")) || (n.kind() == "block_comment" && s.starts_with("/*!"))
                    || (n.kind() == "inner_attribute_item" && compact(s).starts_with("#![doc"))
            });
            found
        });
        outer || inner
    }

    /// Walks a list of items (a file, a module's body or an impl's body).
    fn items(&mut self, list: Node<'a>, scope: Scope) {
        let mut c = list.walk();
        let children: Vec<Node> = list.named_children(&mut c).collect();
        for (i, &item) in children.iter().enumerate() {
            match item.kind() {
                "line_comment" | "block_comment" | "attribute_item" | "inner_attribute_item" => {}
                "macro_definition" => {} // its rules are patterns, not calls
                _ => self.item(item, &children[..i], scope),
            }
        }
    }

    fn item(&mut self, item: Node<'a>, before: &[Node<'a>], scope: Scope) {
        let (lead, anchor) = self.leading(item, before);
        let attrs = self.attr_names(&lead);
        let is_test = attrs.iter().any(|a| a == "test" || a == "cfg(test)");
        let mut scope = scope;
        scope.test |= is_test;
        let public = item.named_child(0).is_some_and(|v| v.kind() == "visibility_modifier" && self.t(v) == "pub");

        let documentable = matches!(
            item.kind(),
            "function_item" | "function_signature_item" | "struct_item" | "enum_item" | "trait_item" | "type_item"
                | "const_item" | "static_item" | "mod_item"
        );
        let out_of_line_mod = item.kind() == "mod_item" && item.child_by_field_name("body").is_none();
        if self.ctx.library && public && scope.exported && !scope.test && documentable && !out_of_line_mod
            && !self.has_doc(&lead, item)
        {
            let span = item.child_by_field_name("name").unwrap_or(item);
            let what = item.kind().trim_end_matches("_item").replace("function_signature", "function");
            self.emit("missing_docs", span, anchor, format!("public {what} `{}` has no doc comment", self.t(span)));
        }

        match item.kind() {
            "function_item" => self.function(item, anchor, &attrs, public, scope),
            "mod_item" => {
                if let Some(body) = item.child_by_field_name("body") {
                    let inner = inner_attrs(self.text, body);
                    let s = Scope {
                        rust: inner.dialect.unwrap_or(scope.rust),
                        marked: scope.marked || inner.marked,
                        test: scope.test,
                        exported: scope.exported && public,
                    };
                    self.items(body, s);
                }
            }
            "impl_item" => {
                if let Some(body) = item.child_by_field_name("body") {
                    if item.child_by_field_name("trait").is_some() {
                        // A trait impl's methods take the trait's docs and can't add clauses.
                        self.items(body, Scope { exported: false, ..scope });
                    } else {
                        self.items(body, scope);
                    }
                }
            }
            _ => self.body(item, scope),
        }
    }

    fn function(&mut self, f: Node<'a>, anchor: Node<'a>, attrs: &[String], public: bool, scope: Scope) {
        let name = f.child_by_field_name("name").unwrap_or(f);
        let mut c = f.walk();
        let clauses = f.named_children(&mut c).filter(|n| n.kind() == "contract_clause").count();
        let mark = |m: &str| attrs.iter().any(|a| a == m || a.starts_with(&format!("{m}(")));

        if attrs.iter().any(|a| a == "test") && !mark("should_panic") && f.child_by_field_name("return_type").is_none()
            && clauses == 0
        {
            if let Some(body) = f.child_by_field_name("body") {
                if !calls_anything(body) {
                    self.emit("empty_test", name, anchor, format!("test `{}` calls nothing and asserts nothing", self.t(name)));
                }
            }
        }

        if public && !scope.rust && !scope.test && clauses == 0 && self.t(name) != "main" {
            let marked = mark("total") || mark("never_panics") || mark("unconfined") || (scope.marked && !mark("partial"));
            if !marked {
                self.emit(
                    "uncontracted_pub_fn",
                    name,
                    anchor,
                    format!("public fn `{}` has no contract, so it is proved only safe", self.t(name)),
                );
            }
        }
        self.body(f, scope);
    }

    /// Every macro call below `n`, including those written inside another call's arguments.
    fn calls(&self, n: Node<'a>, f: &mut impl FnMut(&'a str, Node<'a>)) {
        match n.kind() {
            "macro_definition" | "attribute_item" | "inner_attribute_item" => return,
            "macro_invocation" => {
                if let Some(m) = n.child_by_field_name("macro") {
                    let last = m.child_by_field_name("name").unwrap_or(m);
                    f(self.t(last), last);
                }
            }
            "token_tree" => {
                let mut c = n.walk();
                let kids: Vec<Node> = n.children(&mut c).collect();
                for (i, w) in kids.windows(3).enumerate() {
                    if w[0].kind() == "identifier" && w[1].kind() == "!" && w[2].kind() == "token_tree" {
                        // Not a macro's `$name!`, which only `macro_rules!` can hold.
                        let dollar = i > 0 && kids[i - 1].kind() == "$";
                        if !dollar {
                            f(self.t(w[0]), w[0]);
                        }
                    }
                }
            }
            _ => {}
        }
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        for k in kids {
            self.calls(k, f);
        }
    }

    /// Lints inside an item's signature and body: clauses and macro calls.
    fn body(&mut self, item: Node<'a>, scope: Scope) {
        let mut found: Vec<(&'static str, Node<'a>, String)> = Vec::new();
        let library = self.ctx.library && !scope.test;
        self.calls(item, &mut |name, at| match name {
            "todo" | "unimplemented" | "dbg" => found.push(("leftover_macro", at, format!("`{name}!` left in code"))),
            "print" | "println" | "eprint" | "eprintln" if library => {
                found.push(("print_in_library", at, format!("`{name}!` in a library crate")))
            }
            _ => {}
        });
        visit(item, &mut |n| {
            if n.kind() != "contract_clause" {
                return;
            }
            if let Some(b) = n.child_by_field_name("body") {
                let text = b.named_child(0).map_or("", |t| self.t(t));
                if text.trim().is_empty() {
                    let kind = n.child_by_field_name("kind").map_or("clause", |k| self.t(k));
                    found.push(("empty_clause", n, format!("empty `{kind}` clause")));
                }
            }
        });
        for (lint, at, msg) in found {
            self.emit(lint, at, at, msg);
        }
    }

    fn comment(&mut self, n: Node<'a>) {
        let s = self.t(n);
        for word in ["TODO", "FIXME", "XXX"] {
            let mut from = 0;
            while let Some(i) = s[from..].find(word).map(|i| i + from) {
                let before = s[..i].chars().next_back();
                let after = s[i + word.len()..].chars().next();
                let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
                if !part(before) && !part(after) {
                    self.emit("todo_comment", n, n, format!("`{word}` comment"));
                    return;
                }
                from = i + word.len();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: Context = Context { library: true, rust_dialect: false, rs_file: false, crate_marked: false, test_only: false };
    const BIN: Context = Context { library: false, ..LIB };

    /// The lints that fire, as `name:line`.
    fn run(src: &str, ctx: Context) -> Vec<String> {
        let tree = parser().parse(src, None).unwrap();
        lint(src, &tree, ctx).iter().map(|d| format!("{}:{}", d.lint, d.line)).collect()
    }

    fn only(src: &str, ctx: Context, name: &str) -> Vec<String> {
        run(src, ctx).into_iter().filter(|d| d.starts_with(&format!("{name}:"))).collect()
    }

    #[test]
    fn leftover_macro() {
        let src = "fn f() {\n    todo!();\n    unimplemented!(\"x\");\n    let a = std::dbg!(1);\n    println!(\"{}\", dbg!(2));\n}\n";
        assert_eq!(only(src, BIN, "leftover_macro"), ["leftover_macro:2", "leftover_macro:3", "leftover_macro:4", "leftover_macro:5"]);
        // A macro's rules only mention it, and `a != b` and `x!y` aren't calls.
        let src = "macro_rules! m { ($v:expr) => { $crate::dbg!($v) }; }\nfn g() { assert!(a != b); let todo = 1; }\n";
        assert!(only(src, BIN, "leftover_macro").is_empty());
    }

    #[test]
    fn empty_clause() {
        let src = "fn f(x: u8) -> u8\n    requires { x < 3 }\n    ensures { }\n    ensures named {}\n{ x }\n";
        assert_eq!(only(src, BIN, "empty_clause"), ["empty_clause:3", "empty_clause:4"]);
        let src = "fn f() panics_only_if { ⊤ } {}\nfn g() { let c = |x: u8| ensures { result ≡ x } { x }; }\n";
        assert!(only(src, BIN, "empty_clause").is_empty());
        // In a closure too.
        assert_eq!(only("fn g() { let c = |x: u8| ensures {} { x }; }\n", BIN, "empty_clause"), ["empty_clause:1"]);
    }

    #[test]
    fn empty_test() {
        let src = "#[test]\nfn nothing() {}\n\n#[test]\nfn lets() { let a = 1; }\n";
        assert_eq!(only(src, BIN, "empty_test"), ["empty_test:2", "empty_test:5"]);
        let src = "#[test]\nfn a() { assert!(f()); }\n#[test]\nfn b() { check(1); }\n#[test]\nfn c() { x.unwrap(); }\n\
                   #[test]\n#[should_panic]\nfn d() {}\n#[test]\nfn e() -> Result<(), ()> { Ok(()) }\n\
                   #[test]\nfn g() ensures { ⊤ } {}\n#[test]\nfn h() { prove! { ⊤ }; }\nfn not_a_test() {}\n";
        assert!(only(src, BIN, "empty_test").is_empty());
        assert_eq!(only("#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n", BIN, "empty_test"), ["empty_test:4"]);
    }

    #[test]
    fn print_in_library() {
        let src = "pub fn f() {\n    println!(\"a\");\n    eprint!(\"b\");\n    writeln!(out, \"c\");\n}\n";
        assert_eq!(only(src, LIB, "print_in_library"), ["print_in_library:2", "print_in_library:3"]);
        assert!(only(src, BIN, "print_in_library").is_empty());
        let src = "#[cfg(test)]\nmod tests { fn f() { println!(\"a\"); } }\n#[test]\nfn t() { println!(\"a\"); }\n";
        assert!(only(src, LIB, "print_in_library").is_empty());
    }

    #[test]
    fn missing_docs() {
        let src = "pub fn a() {}\n/// Doc.\npub fn b() {}\n/// Doc.\n#[total]\n// note\npub struct C;\npub(crate) fn d() {}\nfn e() {}\n\
                   pub mod f;\npub use x::y;\n#[doc = \"x\"]\npub const G: u8 = 1;\npub enum H {}\n";
        assert_eq!(only(src, LIB, "missing_docs"), ["missing_docs:1", "missing_docs:14"]);
        assert!(only(src, BIN, "missing_docs").is_empty());
        // An inline module: its own `//!`, items in a private one, and impls.
        let src = "pub mod m {\n    //! Doc.\n    pub fn a() {}\n}\nmod p {\n    pub fn b() {}\n}\npub struct S;\n\
                   impl S {\n    pub fn c() {}\n    fn d() {}\n}\nimpl T for S {\n    fn e() {}\n}\n";
        assert_eq!(only(src, LIB, "missing_docs"), ["missing_docs:3", "missing_docs:8", "missing_docs:10"]);
        assert!(only("#[cfg(test)]\nmod tests {\n    pub fn helper() {}\n}\n", LIB, "missing_docs").is_empty());
    }

    #[test]
    fn uncontracted_pub_fn() {
        let src = "pub fn a() {}\npub fn b() ensures { ⊤ } {}\n#[total]\npub fn c() {}\n#[never_panics]\npub fn d() {}\n\
                   #[unconfined]\npub fn e() {}\nfn f() {}\npub fn main() {}\nstruct S;\nimpl S {\n    pub fn g(&self) {}\n}\n\
                   impl T for S {\n    fn h(&self) {}\n}\n";
        assert_eq!(only(src, BIN, "uncontracted_pub_fn"), ["uncontracted_pub_fn:1", "uncontracted_pub_fn:13"]);
        // The Rust dialect, from the file, from a parent, from an inline module, or a `.rs` file.
        assert!(only("#![dialect(Rust)]\npub fn a() {}\n", BIN, "uncontracted_pub_fn").is_empty());
        assert!(only("pub fn a() {}\n", Context { rust_dialect: true, ..BIN }, "uncontracted_pub_fn").is_empty());
        assert!(only("pub fn a() {}\n", Context { rs_file: true, ..BIN }, "uncontracted_pub_fn").is_empty());
        assert!(only("mod m {\n    #![dialect(Rust)]\n    pub fn a() {}\n}\n", BIN, "uncontracted_pub_fn").is_empty());
        let back = "#![dialect(Rust)]\nmod m {\n    #![dialect(Rattle)]\n    pub fn a() {}\n}\n";
        assert_eq!(only(back, BIN, "uncontracted_pub_fn"), ["uncontracted_pub_fn:4"]);
        // A crate default covers it, unless it opts out.
        let marked = "#![total]\npub fn a() {}\n#[partial]\npub fn b() {}\n";
        assert_eq!(only(marked, BIN, "uncontracted_pub_fn"), ["uncontracted_pub_fn:4"]);
        assert_eq!(only("pub fn a() {}\n", Context { crate_marked: true, ..BIN }, "uncontracted_pub_fn"), Vec::<String>::new());
        assert!(only("#![total(derives)]\npub fn a() {}\n", BIN, "uncontracted_pub_fn").len() == 1);
    }

    #[test]
    fn todo_comment() {
        let src = "// TODO: a\n/* FIXME */\n/// TODO(name): c\nfn f() {} // XXX\n// todo, Todo, TODOS, __builtin_XXX_inline\n";
        assert_eq!(only(src, BIN, "todo_comment"), ["todo_comment:1", "todo_comment:2", "todo_comment:3", "todo_comment:4"]);
        // Also in a macro's rules.
        assert_eq!(only("macro_rules! m {\n    // TODO\n    () => {};\n}\n", BIN, "todo_comment"), ["todo_comment:2"]);
    }

    #[test]
    fn suppression() {
        let src = "// rattle-lint: allow(leftover_macro)\nfn f() { todo!() }\nfn g() {\n    // rattle-lint: allow(empty_clause, leftover_macro)\n    dbg!(1);\n}\n";
        assert!(only(src, BIN, "leftover_macro").is_empty());
        // Before the item's attributes and docs, or right before the line.
        let src = "// rattle-lint: allow(missing_docs)\n#[derive(Drop)]\npub struct S;\n#[derive(Drop)]\n// rattle-lint: allow(missing_docs)\npub struct T;\n";
        assert!(only(src, LIB, "missing_docs").is_empty());
        // Only the named lint, only on the next line.
        let src = "// rattle-lint: allow(empty_clause)\nfn f() { todo!() }\n// rattle-lint: allow(leftover_macro)\n\nfn g() { todo!() }\n";
        assert_eq!(only(src, BIN, "leftover_macro"), ["leftover_macro:2", "leftover_macro:5"]);
    }

    #[test]
    fn spans_are_one_based_characters() {
        let src = "/// ≡ ≡\nfn f() { let s = \"ä\"; todo!() }\n";
        let tree = parser().parse(src, None).unwrap();
        let d = &lint(src, &tree, BIN)[0];
        assert_eq!((d.line, d.col, d.end_line, d.end_col), (2, 23, 2, 27));
    }

    #[test]
    fn broken_input_does_not_panic() {
        for src in ["fn f( {", "pub fn", "#[test] fn", "ensures { }", "mod m { #![dialect(", "\u{0}\u{1}", "impl T for {"] {
            run(src, LIB);
        }
    }
}
