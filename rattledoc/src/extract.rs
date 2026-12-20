//! Reads a crate's module tree with the Rattle grammar and builds the model that `render` writes.
//!
//! Every item node it meets is recorded with an outcome, so `audit` can check, by a separate walk
//! over the same trees, that no item went unclassified.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use tree_sitter::{Language, Node, Parser, Tree};

extern "C" {
    fn tree_sitter_rattle() -> *const ();
}

pub fn language() -> Language {
    Language::new(unsafe { tree_sitter_language::LanguageFn::from_raw(tree_sitter_rattle) })
}

/// Node kinds that are items wherever a list of items may stand.
pub const ITEM_KINDS: &[&str] = &[
    "function_item",
    "function_signature_item",
    "struct_item",
    "enum_item",
    "trait_item",
    "impl_item",
    "const_item",
    "static_item",
    "type_item",
    "macro_definition",
    "mod_item",
    "foreign_mod_item",
    "use_declaration",
    "extern_crate_declaration",
    "ghost_item",
    "ghost_block",
    "macro_invocation_item",
];

pub struct SrcFile {
    /// Path relative to the crate directory, with `/`.
    pub rel: String,
    pub text: String,
    pub tree: Tree,
}

#[derive(Default)]
pub struct Item {
    pub kind: &'static str,
    pub name: String,
    pub attrs: Vec<String>,
    pub docs: String,
    pub sig: String,
    pub contracts: Vec<String>,
    pub members: Vec<Item>,
    /// Members left out because they aren't public.
    pub hidden: usize,
    /// The private module it was written in, when that isn't the page's module.
    pub origin: Option<String>,
    pub file: usize,
    pub lines: (usize, usize),
}

pub struct Module {
    pub path: Vec<String>,
    pub docs: String,
    pub inner_attrs: Vec<String>,
    pub items: Vec<Item>,
    pub file: usize,
    pub line: usize,
}

#[derive(Default)]
pub struct Stats {
    /// Item nodes by outcome: "rendered ..." or "skipped: ...".
    pub outcomes: BTreeMap<String, usize>,
    pub missing_mod_files: Vec<String>,
    pub parse_errors: Vec<String>,
}

pub struct Crate {
    pub name: String,
    pub files: Vec<SrcFile>,
    /// Only public modules; index 0 is the crate root.
    pub modules: Vec<Module>,
    pub stats: Stats,
    /// (file, start byte, kind) of every item node that got an outcome.
    pub visited: HashSet<(usize, usize, u16)>,
}

pub fn load(crate_dir: &Path, name: &str) -> Result<Crate, String> {
    let src = crate_dir.join("src");
    let root = ["lib.rt", "main.rt"]
        .iter()
        .map(|f| src.join(f))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("{}: no src/lib.rt or src/main.rt", crate_dir.display()))?;
    let mut x = Extractor {
        dir: crate_dir.to_path_buf(),
        parser: Parser::new(),
        krate: Crate {
            name: name.to_string(),
            files: vec![],
            modules: vec![],
            stats: Stats::default(),
            visited: HashSet::new(),
        },
    };
    x.parser.set_language(&language()).map_err(|e| e.to_string())?;
    let file = x.read(&root).ok_or_else(|| format!("{}: unreadable", root.display()))?;
    x.krate.modules.push(Module { path: vec![name.to_string()], docs: String::new(), inner_attrs: vec![], items: vec![], file, line: 1 });
    let tree = x.krate.files[file].tree.clone();
    x.visit_list(file, tree.root_node(), &Ctx { page: 0, public: true, origin: None, dir: src });
    Ok(x.krate)
}

struct Ctx {
    /// The module page that public items go on.
    page: usize,
    /// Whether every module from the root down to here is `pub`.
    public: bool,
    /// The path of the private module we are in, if any.
    origin: Option<String>,
    /// Where `mod x;` looks for x.rt and x/mod.rt.
    dir: PathBuf,
}

struct Extractor {
    dir: PathBuf,
    parser: Parser,
    krate: Crate,
}

impl Extractor {
    fn read(&mut self, path: &Path) -> Option<usize> {
        let text = std::fs::read_to_string(path).ok()?;
        let tree = self.parser.parse(&text, None)?;
        let rel = path.strip_prefix(&self.dir).unwrap_or(path).to_string_lossy().replace('\\', "/");
        if tree.root_node().has_error() {
            self.krate.stats.parse_errors.push(rel.clone());
        }
        self.krate.files.push(SrcFile { rel, text, tree });
        Some(self.krate.files.len() - 1)
    }

    fn text(&self, file: usize, n: Node) -> &str {
        &self.krate.files[file].text[n.byte_range()]
    }

    fn outcome(&mut self, file: usize, n: Node, what: String) {
        self.krate.visited.insert((file, n.start_byte(), n.kind_id()));
        *self.krate.stats.outcomes.entry(what).or_default() += 1;
    }

    /// Walks a `source_file` or `declaration_list`.
    fn visit_list(&mut self, file: usize, list: Node, ctx: &Ctx) {
        let children: Vec<Node> = list.children(&mut list.walk()).collect();
        for (i, &n) in children.iter().enumerate() {
            match n.kind() {
                "line_comment" => {
                    let t = self.text(file, n);
                    if let Some(rest) = t.strip_prefix("//!") {
                        if ctx.public && ctx.origin.is_none() {
                            let line = rest.strip_prefix(' ').unwrap_or(rest).to_string();
                            let docs = &mut self.krate.modules[ctx.page].docs;
                            docs.push_str(&line);
                            docs.push('\n');
                        }
                    }
                }
                "inner_attribute_item" => {
                    if ctx.public && ctx.origin.is_none() {
                        let t = self.text(file, n).to_string();
                        self.krate.modules[ctx.page].inner_attrs.push(t);
                    }
                }
                "mod_item" => self.visit_mod(file, &children, i, ctx),
                "foreign_mod_item" => {
                    self.outcome(file, n, "container: extern block (members counted one by one)".into());
                    if let Some(body) = n.child_by_field_name("body") {
                        self.visit_list(file, body, ctx);
                    }
                }
                "impl_item" => {
                    let item = self.item(file, &children, i, ctx);
                    if item.members.is_empty() && n.child_by_field_name("trait").is_none() {
                        self.outcome(file, n, "skipped: inherent impl with no pub members".into());
                    } else {
                        self.outcome(file, n, rendered(ctx).into());
                        self.krate.modules[ctx.page].items.push(item);
                    }
                }
                k if ITEM_KINDS.contains(&k) => {
                    let exported = k == "macro_definition" && self.attrs_before(file, &children, i).iter().any(|a| a.contains("macro_export"));
                    if !(self.is_pub(file, n) || exported) || matches!(k, "ghost_block" | "extern_crate_declaration" | "macro_invocation_item") {
                        let why = match k {
                            "ghost_block" => "ghost import",
                            "extern_crate_declaration" => "extern crate",
                            "macro_invocation_item" => "macro call at item level (what it expands to is unknown)",
                            "use_declaration" => "private use",
                            "macro_definition" => "macro without #[macro_export]",
                            _ => "not pub",
                        };
                        self.outcome(file, n, format!("skipped: {why}"));
                        self.skip_members(file, n);
                        continue;
                    }
                    let item = self.item(file, &children, i, ctx);
                    self.outcome(file, n, rendered(ctx).into());
                    // rustdoc puts exported macros at the crate root; so does this.
                    let page = if exported { 0 } else { ctx.page };
                    self.krate.modules[page].items.push(item);
                }
                _ => {}
            }
        }
    }

    fn visit_mod(&mut self, file: usize, siblings: &[Node], i: usize, ctx: &Ctx) {
        let n = siblings[i];
        let name = n.child_by_field_name("name").map(|x| self.text(file, x).to_string()).unwrap_or_default();
        let public = ctx.public && self.is_pub(file, n);
        let parent_path = self.module_path(ctx);
        let origin = if public { None } else { Some(format!("{}::{name}", parent_path)) };
        let page = if public {
            let mut path = self.krate.modules[ctx.page].path.clone();
            path.push(name.clone());
            // `///` before `mod x` and `//!` inside it both document the module.
            let mut docs = self.docs_before(file, siblings, i);
            if !docs.is_empty() {
                docs.push_str("\n\n");
            }
            self.krate.modules.push(Module { path, docs, inner_attrs: vec![], items: vec![], file, line: n.start_position().row + 1 });
            self.outcome(file, n, "rendered".into());
            self.krate.modules.len() - 1
        } else {
            let why = if ctx.public { "private module (its pub items go on the parent's page)" } else { "module inside a private module" };
            self.outcome(file, n, format!("skipped: {why}"));
            ctx.page
        };
        let sub = Ctx { page, public, origin, dir: ctx.dir.join(&name) };
        if let Some(body) = n.child_by_field_name("body") {
            self.visit_list(file, body, &sub);
            return;
        }
        let candidates = [ctx.dir.join(format!("{name}.rt")), ctx.dir.join(&name).join("mod.rt")];
        match candidates.iter().find(|p| p.is_file()).and_then(|p| self.read(p)) {
            Some(f) => {
                if public {
                    self.krate.modules[page].file = f;
                    self.krate.modules[page].line = 1;
                }
                let tree = self.krate.files[f].tree.clone();
                self.visit_list(f, tree.root_node(), &sub);
            }
            None => {
                let rel = candidates[0].strip_prefix(&self.dir).unwrap_or(&candidates[0]).display().to_string();
                self.krate.stats.missing_mod_files.push(rel);
            }
        }
    }

    /// Gives the members of a skipped trait (or other item with a body of items) an outcome too.
    fn skip_members(&mut self, file: usize, n: Node) {
        let Some(body) = n.child_by_field_name("body").filter(|b| b.kind() == "declaration_list") else { return };
        for m in body.children(&mut body.walk()) {
            if ITEM_KINDS.contains(&m.kind()) {
                self.outcome(file, m, "skipped: member of a skipped item".into());
                self.skip_members(file, m);
            }
        }
    }

    fn module_path(&self, ctx: &Ctx) -> String {
        ctx.origin.clone().unwrap_or_else(|| self.krate.modules[ctx.page].path.join("::"))
    }

    fn is_pub(&self, file: usize, n: Node) -> bool {
        let mut c = n.walk();
        let vis = n.children(&mut c).find(|c| c.kind() == "visibility_modifier");
        vis.is_some_and(|v| self.text(file, v).trim() == "pub")
    }

    /// The `///` lines among the comments and attributes right before `siblings[i]`.
    fn docs_before(&self, file: usize, siblings: &[Node], i: usize) -> String {
        let mut lines = vec![];
        for n in siblings[..i].iter().rev() {
            match n.kind() {
                "attribute_item" | "block_comment" => {}
                "line_comment" => {
                    let t = self.text(file, *n);
                    if is_doc(t) {
                        let rest = &t[3..];
                        lines.push(rest.strip_prefix(' ').unwrap_or(rest).trim_end().to_string());
                    }
                }
                _ => break,
            }
        }
        lines.reverse();
        lines.join("\n")
    }

    fn attrs_before(&self, file: usize, siblings: &[Node], i: usize) -> Vec<String> {
        let mut attrs = vec![];
        for n in siblings[..i].iter().rev() {
            match n.kind() {
                "attribute_item" => attrs.push(self.text(file, *n).to_string()),
                "line_comment" | "block_comment" => {}
                _ => break,
            }
        }
        attrs.reverse();
        attrs
    }

    /// Source text of `n` from its start up to its first child of a kind in `stops`, dedented.
    fn head(&self, file: usize, n: Node, stops: &[&str]) -> String {
        let mut c = n.walk();
        let end = n.children(&mut c).find(|c| stops.contains(&c.kind())).map_or(n.end_byte(), |c| c.start_byte());
        let t = &self.krate.files[file].text[n.start_byte()..end];
        dedent(t.trim_end(), n.start_position().column)
    }

    fn whole(&self, file: usize, n: Node) -> String {
        dedent(self.text(file, n), n.start_position().column)
    }

    fn item(&mut self, file: usize, siblings: &[Node], i: usize, ctx: &Ctx) -> Item {
        let n = siblings[i];
        let field = |name: &str| n.child_by_field_name(name).map(|x| self.text(file, x).to_string()).unwrap_or_default();
        let mut it = Item {
            kind: ITEM_KINDS.iter().copied().find(|k| *k == n.kind()).unwrap_or("item"),
            name: field("name"),
            attrs: self.attrs_before(file, siblings, i),
            docs: self.docs_before(file, siblings, i),
            origin: ctx.origin.clone(),
            file,
            lines: (n.start_position().row + 1, n.end_position().row + 1),
            ..Default::default()
        };
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        match n.kind() {
            "function_item" | "function_signature_item" => {
                it.sig = self.head(file, n, &["contract_clause", "block"]);
                it.sig = it.sig.trim_end_matches(';').trim_end().to_string();
                it.contracts = kids.iter().filter(|k| k.kind() == "contract_clause").map(|k| self.whole(file, *k)).collect();
            }
            "struct_item" => match n.child_by_field_name("body") {
                Some(body) if body.kind() == "field_declaration_list" => {
                    it.sig = format!("{} {{ … }}", self.head(file, n, &["field_declaration_list"]));
                    let fields: Vec<Node> = body.children(&mut body.walk()).collect();
                    for (j, f) in fields.iter().enumerate() {
                        match f.kind() {
                            "ghost_field_declaration" => it.contracts.push(self.whole(file, *f)),
                            "field_declaration" if self.is_pub(file, *f) => it.members.push(Item {
                                kind: "field",
                                name: f.child_by_field_name("name").map(|x| self.text(file, x).to_string()).unwrap_or_default(),
                                attrs: self.attrs_before(file, &fields, j),
                                docs: self.docs_before(file, &fields, j),
                                sig: self.whole(file, *f),
                                file,
                                lines: (f.start_position().row + 1, f.end_position().row + 1),
                                ..Default::default()
                            }),
                            "field_declaration" => it.hidden += 1,
                            _ => {}
                        }
                    }
                }
                _ => it.sig = self.whole(file, n),
            },
            "enum_item" => {
                it.sig = format!("{} {{ … }}", self.head(file, n, &["enum_variant_list"]));
                if let Some(body) = n.child_by_field_name("body") {
                    let vs: Vec<Node> = body.children(&mut body.walk()).collect();
                    for (j, v) in vs.iter().enumerate().filter(|(_, v)| v.kind() == "enum_variant") {
                        it.members.push(Item {
                            kind: "variant",
                            name: v.child_by_field_name("name").map(|x| self.text(file, x).to_string()).unwrap_or_default(),
                            attrs: self.attrs_before(file, &vs, j),
                            docs: self.docs_before(file, &vs, j),
                            sig: self.whole(file, *v),
                            file,
                            lines: (v.start_position().row + 1, v.end_position().row + 1),
                            ..Default::default()
                        });
                    }
                }
            }
            "trait_item" | "impl_item" => {
                it.sig = self.head(file, n, &["declaration_list"]).trim_end_matches(';').to_string();
                if n.kind() == "impl_item" {
                    it.name = field("type");
                }
                let all_public = n.kind() == "trait_item" || n.child_by_field_name("trait").is_some();
                if let Some(body) = n.child_by_field_name("body") {
                    self.members(file, body, all_public, &mut it, ctx);
                }
            }
            "macro_definition" => it.sig = format!("macro_rules! {} {{ … }}", it.name),
            "use_declaration" => {
                it.sig = self.whole(file, n);
                it.name = field("argument");
            }
            _ => it.sig = self.whole(file, n),
        }
        it
    }

    /// Methods and other members of a trait or impl body.
    fn members(&mut self, file: usize, body: Node, all_public: bool, it: &mut Item, ctx: &Ctx) {
        let kids: Vec<Node> = body.children(&mut body.walk()).collect();
        for (j, m) in kids.iter().enumerate() {
            let k = m.kind();
            if !ITEM_KINDS.contains(&k) {
                continue;
            }
            if k == "macro_invocation_item" {
                self.outcome(file, *m, "skipped: macro call at item level (what it expands to is unknown)".into());
                continue;
            }
            if !(all_public || self.is_pub(file, *m)) {
                self.outcome(file, *m, "skipped: not pub".into());
                it.hidden += 1;
                continue;
            }
            let mut member = self.item(file, &kids, j, ctx);
            member.origin = None;
            self.outcome(file, *m, rendered(ctx).into());
            it.members.push(member);
        }
    }
}

fn rendered(ctx: &Ctx) -> &'static str {
    if ctx.origin.is_some() { "rendered (from a private module)" } else { "rendered" }
}

/// Removes up to `col` leading spaces from each line after the first.
pub fn dedent(t: &str, col: usize) -> String {
    let mut out = String::new();
    for (i, line) in t.lines().enumerate() {
        if i > 0 {
            out.push('\n');
            let lead = line.len() - line.trim_start_matches(' ').len();
            out.push_str(&line[lead.min(col)..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// The independent check: walks every node of every file read and sorts each item node into
/// "got an outcome" or the place it sits in, without the extractor's logic.
pub fn audit(k: &Crate, src_dir: &Path) -> Audit {
    let mut a = Audit::default();
    for (fi, f) in k.files.iter().enumerate() {
        let mut stack = vec![f.tree.root_node()];
        while let Some(n) = stack.pop() {
            if n.kind() == "line_comment" && is_doc(&f.text[n.byte_range()]) {
                a.doc_lines += 1;
                let mut next = n.next_sibling();
                while let Some(x) = next.filter(|x| matches!(x.kind(), "line_comment" | "block_comment" | "attribute_item")) {
                    next = x.next_sibling();
                }
                let documents = next.is_some_and(|x| ITEM_KINDS.contains(&x.kind()) || matches!(x.kind(), "field_declaration" | "enum_variant" | "ghost_field_declaration"));
                if has_ancestor(n, &["token_tree", "macro_definition", "macro_invocation_item", "macro_invocation"]) {
                    a.docs_in_macros += 1;
                } else if !documents {
                    a.orphan_docs.push(format!("{}:{}", f.rel, n.start_position().row + 1));
                }
            }
            if ITEM_KINDS.contains(&n.kind()) {
                a.tree_items += 1;
                if k.visited.contains(&(fi, n.start_byte(), n.kind_id())) {
                    a.with_outcome += 1;
                } else if has_ancestor(n, &["block", "closure_expression"]) {
                    a.in_bodies += 1;
                } else {
                    a.unaccounted.push(format!("{}:{} {}", f.rel, n.start_position().row + 1, n.kind()));
                }
            }
            stack.extend(n.children(&mut n.walk()));
        }
    }
    let read: HashSet<&str> = k.files.iter().map(|f| f.rel.as_str()).collect();
    let mut all = vec![];
    walk_rt(src_dir, &mut all);
    for p in all {
        let rel = p.strip_prefix(src_dir.parent().unwrap_or(src_dir)).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if !read.contains(rel.as_str()) {
            a.unreached_files.push(rel);
        }
    }
    a.unreached_files.sort();
    a
}

#[derive(Default)]
pub struct Audit {
    pub tree_items: usize,
    pub with_outcome: usize,
    /// Items declared inside a function body or closure, which rustdoc also leaves out.
    pub in_bodies: usize,
    pub unaccounted: Vec<String>,
    /// `///` lines, and those not followed by something they could document.
    pub doc_lines: usize,
    pub orphan_docs: Vec<String>,
    /// `///` lines inside a macro's body, which items the macro writes would carry.
    pub docs_in_macros: usize,
    pub unreached_files: Vec<String>,
}

/// `/// text`, but not `//// text`.
fn is_doc(comment: &str) -> bool {
    comment.starts_with("///") && !comment.starts_with("////")
}

fn has_ancestor(n: Node, kinds: &[&str]) -> bool {
    let mut p = n.parent();
    while let Some(x) = p {
        if kinds.contains(&x.kind()) {
            return true;
        }
        p = x.parent();
    }
    false
}

fn walk_rt(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk_rt(&p, out);
        } else if p.extension().is_some_and(|x| x == "rt") {
            out.push(p);
        }
    }
}
