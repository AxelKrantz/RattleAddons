//! Everything that reads one file: parsing, positions, the outline, diagnostics, hover text,
//! folding and selection ranges. Nothing here knows about other files.

use lsp_types::{
    Diagnostic, DiagnosticSeverity, FoldingRange, FoldingRangeKind, Position, Range, SelectionRange,
    SymbolKind,
};
use tree_sitter::{Language, Node, Parser, Tree};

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

/// A parsed file. LSP positions are in UTF-16 code units; tree-sitter's are bytes.
pub struct Doc {
    pub text: String,
    pub tree: Tree,
    line_starts: Vec<usize>,
}

impl Doc {
    pub fn parse(parser: &mut Parser, text: String) -> Doc {
        let tree = parser.parse(&text, None).expect("parse without a timeout or cancellation");
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Doc { text, tree, line_starts }
    }

    pub fn position(&self, byte: usize) -> Position {
        let line = self.line_starts.partition_point(|&s| s <= byte) - 1;
        let start = self.line_starts[line];
        let col = self.text.get(start..byte).map_or(0, |s| s.encode_utf16().count());
        Position::new(line as u32, col as u32)
    }

    pub fn offset(&self, pos: Position) -> usize {
        let Some(&start) = self.line_starts.get(pos.line as usize) else { return self.text.len() };
        let end = self.line_starts.get(pos.line as usize + 1).copied().unwrap_or(self.text.len());
        let mut units = 0;
        for (i, c) in self.text[start..end].char_indices() {
            if units >= pos.character as usize || c == '\n' {
                return start + i;
            }
            units += c.len_utf16();
        }
        end
    }

    pub fn range(&self, node: Node) -> Range {
        Range::new(self.position(node.start_byte()), self.position(node.end_byte()))
    }

    pub fn text(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }
}

// ---------------------------------------------------------------------------------------------
// Outline

pub struct Sym {
    pub name: String,
    pub kind: SymbolKind,
    pub detail: Option<String>,
    pub range: Range,
    pub selection: Range,
    /// What its children's container is called: the type of an impl, the name otherwise.
    pub key: String,
    pub children: Vec<Sym>,
}

pub fn outline(doc: &Doc) -> Vec<Sym> {
    let mut out = Vec::new();
    items(doc, doc.tree.root_node(), false, &mut out);
    out
}

fn items(doc: &Doc, list: Node, in_type: bool, out: &mut Vec<Sym>) {
    let mut cursor = list.walk();
    for item in list.named_children(&mut cursor) {
        let name = item.child_by_field_name("name");
        let body = item.child_by_field_name("body");
        let sym = |kind, detail: Option<String>| {
            name.map(|n| Sym {
                name: doc.text(n).to_string(),
                kind,
                detail,
                range: doc.range(item),
                selection: doc.range(n),
                key: doc.text(n).to_string(),
                children: Vec::new(),
            })
        };
        let new = match item.kind() {
            "function_item" | "function_signature_item" => {
                let kind = if in_type { SymbolKind::METHOD } else { SymbolKind::FUNCTION };
                sym(kind, Some(one_line(signature(doc, item))))
            }
            "struct_item" => sym(SymbolKind::STRUCT, None).map(|mut s| {
                if let Some(b) = body.filter(|b| b.kind() == "field_declaration_list") {
                    s.children = fields(doc, b);
                }
                s
            }),
            "enum_item" => sym(SymbolKind::ENUM, None).map(|mut s| {
                if let Some(b) = body {
                    let mut c = b.walk();
                    for v in b.named_children(&mut c).filter(|v| v.kind() == "enum_variant") {
                        let n = v.child_by_field_name("name").unwrap();
                        let mut variant = leaf(doc, v, n, SymbolKind::ENUM_MEMBER, None);
                        if let Some(f) = v.child_by_field_name("body").filter(|f| f.kind() == "field_declaration_list") {
                            variant.children = fields(doc, f);
                        }
                        s.children.push(variant);
                    }
                }
                s
            }),
            "trait_item" => sym(SymbolKind::INTERFACE, None).map(|mut s| {
                if let Some(b) = body {
                    items(doc, b, true, &mut s.children);
                }
                s
            }),
            "mod_item" => sym(SymbolKind::MODULE, None).map(|mut s| {
                if let Some(b) = body {
                    items(doc, b, false, &mut s.children);
                }
                s
            }),
            "impl_item" => item.child_by_field_name("type").map(|ty| {
                let mut children = Vec::new();
                if let Some(b) = body {
                    items(doc, b, true, &mut children);
                }
                Sym {
                    name: one_line(header(doc, item).to_string()),
                    kind: SymbolKind::OBJECT,
                    detail: None,
                    range: doc.range(item),
                    selection: doc.range(ty),
                    key: base_type_name(doc, ty).to_string(),
                    children,
                }
            }),
            "const_item" => sym(SymbolKind::CONSTANT, None),
            "static_item" => sym(SymbolKind::VARIABLE, Some("static".into())),
            "type_item" => sym(SymbolKind::TYPE_PARAMETER, Some("type".into())),
            "macro_definition" => sym(SymbolKind::FUNCTION, Some("macro_rules!".into())),
            "ghost_item" => sym(SymbolKind::PROPERTY, Some("ghost".into())),
            "foreign_mod_item" => {
                if let Some(b) = body {
                    items(doc, b, false, out);
                }
                None
            }
            _ => None,
        };
        out.extend(new);
    }
}

fn fields(doc: &Doc, list: Node) -> Vec<Sym> {
    let mut c = list.walk();
    list.named_children(&mut c)
        .filter_map(|f| {
            let n = f.child_by_field_name("name")?;
            match f.kind() {
                "field_declaration" => Some(leaf(doc, f, n, SymbolKind::FIELD, None)),
                "ghost_field_declaration" => Some(leaf(doc, f, n, SymbolKind::FIELD, Some("ghost".into()))),
                _ => None,
            }
        })
        .collect()
}

fn leaf(doc: &Doc, item: Node, name: Node, kind: SymbolKind, detail: Option<String>) -> Sym {
    Sym {
        name: doc.text(name).to_string(),
        kind,
        detail,
        range: doc.range(item),
        selection: doc.range(name),
        key: doc.text(name).to_string(),
        children: Vec::new(),
    }
}

/// `Pair` for `Pair<T>`, `a::Pair<T>` and `&Pair`.
fn base_type_name<'a>(doc: &'a Doc, mut ty: Node) -> &'a str {
    loop {
        let next = match ty.kind() {
            "generic_type" => ty.child_by_field_name("type"),
            "scoped_type_identifier" => ty.child_by_field_name("name"),
            "reference_type" | "pointer_type" => ty.child_by_field_name("type"),
            _ => None,
        };
        match next {
            Some(n) => ty = n,
            None => return doc.text(ty),
        }
    }
}

fn one_line(s: String) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------------------------
// Hover

/// The text of an item up to its body, or all of it if it has none.
fn header<'a>(doc: &'a Doc, item: Node) -> &'a str {
    let end = item.child_by_field_name("body").map_or(item.end_byte(), |b| b.start_byte());
    doc.text[item.start_byte()..end].trim_end()
}

/// A function's text up to its first contract clause or its body.
fn signature(doc: &Doc, item: Node) -> String {
    let mut c = item.walk();
    let end = item
        .children(&mut c)
        .find(|n| n.kind() == "contract_clause" || n.kind() == "block" || n.kind() == ";")
        .map_or(item.end_byte(), |n| n.start_byte());
    doc.text[item.start_byte()..end].trim_end().to_string()
}

/// Strips the item's own indentation from the lines after the first.
fn dedent(text: &str, indent: usize) -> String {
    let mut lines = text.lines();
    let mut out = lines.next().unwrap_or("").to_string();
    for line in lines {
        let strip = line.len() - line.trim_start_matches(' ').len();
        out.push('\n');
        out.push_str(&line[strip.min(indent)..]);
    }
    out
}

/// Markdown for an item: attributes, signature and contracts in a code block, then its docs.
pub fn hover_markdown(doc: &Doc, item: Node) -> String {
    let indent = item.start_position().column;
    let (attrs, docs) = leading(doc, item);
    let mut code = attrs.join("\n");
    if !code.is_empty() {
        code.push('\n');
    }
    match item.kind() {
        "function_item" | "function_signature_item" => {
            code.push_str(&dedent(&signature(doc, item), indent));
            let mut c = item.walk();
            for clause in item.children(&mut c).filter(|n| n.kind() == "contract_clause") {
                code.push_str("\n    ");
                code.push_str(&dedent(doc.text(clause), indent + 4).replace('\n', "\n    "));
            }
        }
        "macro_definition" => code.push_str(&format!("macro_rules! {}", doc.text(item.child_by_field_name("name").unwrap()))),
        "struct_item" | "enum_item" | "enum_variant" if doc.text(item).lines().count() <= 30 => {
            code.push_str(&dedent(doc.text(item), indent))
        }
        "const_item" | "static_item" | "type_item" | "ghost_item" | "field_declaration" | "ghost_field_declaration" => {
            code.push_str(&dedent(doc.text(item), indent))
        }
        _ => code.push_str(&dedent(header(doc, item), indent)),
    }
    let mut md = format!("```rattle\n{code}\n```");
    if !docs.is_empty() {
        md.push_str("\n\n---\n\n");
        md.push_str(&docs.join("\n"));
    }
    md
}

/// The attribute items and `///` doc lines just before an item, which are its siblings.
fn leading(doc: &Doc, item: Node) -> (Vec<String>, Vec<String>) {
    let (mut attrs, mut docs) = (Vec::new(), Vec::new());
    let mut prev = item.prev_sibling();
    while let Some(p) = prev {
        let text = doc.text(p).trim_end();
        match p.kind() {
            "attribute_item" => attrs.push(text.to_string()),
            "line_comment" if text.starts_with("///") && !text.starts_with("////") => {
                let line = &text[3..];
                docs.push(line.strip_prefix(' ').unwrap_or(line).to_string());
            }
            "block_comment" if text.starts_with("/**") && !text.starts_with("/***") && text.len() > 4 && text.ends_with("*/") => {
                let inner = &text[3..text.len() - 2];
                let lines: Vec<_> = inner.lines().map(|l| l.trim().trim_start_matches("* ").trim_start_matches('*')).collect();
                docs.extend(lines.into_iter().rev().map(str::to_string));
            }
            _ => break,
        }
        prev = p.prev_sibling();
    }
    attrs.reverse();
    docs.reverse();
    while docs.first().is_some_and(|d| d.trim().is_empty()) {
        docs.remove(0);
    }
    (attrs, docs)
}

// ---------------------------------------------------------------------------------------------
// Names under the cursor

const NAME_KINDS: [&str; 4] = ["identifier", "type_identifier", "field_identifier", "shorthand_field_identifier"];

/// The identifier at or just before `offset`.
pub fn name_at(doc: &Doc, offset: usize) -> Option<Node<'_>> {
    let root = doc.tree.root_node();
    let at = |o: usize| root.descendant_for_byte_range(o, o).filter(|n| NAME_KINDS.contains(&n.kind()));
    at(offset).or_else(|| offset.checked_sub(1).and_then(at))
}

/// For `Tally::new` or `a::max`, the last segment before the name: `Tally`, `a`.
pub fn qualifier<'a>(doc: &'a Doc, name: Node) -> Option<&'a str> {
    let parent = name.parent()?;
    if !matches!(parent.kind(), "scoped_identifier" | "scoped_type_identifier") || parent.child_by_field_name("name")? != name {
        return None;
    }
    let path = parent.child_by_field_name("path")?;
    let last = match path.kind() {
        "scoped_identifier" | "scoped_type_identifier" => path.child_by_field_name("name")?,
        "generic_type" => path.child_by_field_name("type")?,
        _ => path,
    };
    Some(doc.text(last))
}

/// The item whose name is `name`, if `name` is one.
pub fn item_named(name: Node) -> Option<Node> {
    let parent = name.parent()?;
    (parent.child_by_field_name("name") == Some(name)).then_some(parent)
}

/// `foo` for `mod foo;`, when the cursor is on its name.
pub fn out_of_line_mod<'a>(doc: &'a Doc, name: Node) -> Option<&'a str> {
    let item = item_named(name)?;
    (item.kind() == "mod_item" && item.child_by_field_name("body").is_none()).then(|| doc.text(name))
}

// ---------------------------------------------------------------------------------------------
// Diagnostics

pub fn diagnostics(doc: &Doc) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    errors(doc, doc.tree.root_node(), &mut out);
    out
}

fn errors(doc: &Doc, node: Node, out: &mut Vec<Diagnostic>) {
    if !node.has_error() || out.len() >= 200 {
        return;
    }
    let start = doc.position(node.start_byte());
    let (range, message) = if node.is_missing() {
        (Range::new(start, start), format!("syntax error: missing `{}`", node.kind()))
    } else if node.is_error() {
        let text = doc.text(node);
        let first = text.lines().next().unwrap_or("");
        let end = (node.start_byte() + first.len()).min(node.end_byte());
        let snippet: String = first.chars().take(40).collect();
        let more = if snippet.len() < text.trim_end().len() { "…" } else { "" };
        (Range::new(start, doc.position(end)), format!("syntax error: unexpected `{snippet}{more}`"))
    } else {
        let mut c = node.walk();
        for child in node.children(&mut c) {
            errors(doc, child, out);
        }
        return;
    };
    out.push(Diagnostic {
        range,
        severity: Some(DiagnosticSeverity::ERROR),
        source: Some("rattle-lsp".into()),
        message,
        ..Default::default()
    });
}

// ---------------------------------------------------------------------------------------------
// Folding and selection

const BRACED: [&str; 9] = [
    "declaration_list",
    "field_declaration_list",
    "enum_variant_list",
    "block",
    "antt_block",
    "use_list",
    "match_block",
    "token_tree",
    "arguments",
];

pub fn folding(doc: &Doc) -> Vec<FoldingRange> {
    let mut out = Vec::new();
    fold(doc.tree.root_node(), &mut out);
    // Runs of line comments and of `use` declarations, at any level.
    let mut stack = vec![doc.tree.root_node()];
    while let Some(node) = stack.pop() {
        let mut c = node.walk();
        let kids: Vec<Node> = node.children(&mut c).collect();
        for kind in ["line_comment", "use_declaration"] {
            let mut i = 0;
            while i < kids.len() {
                let mut j = i;
                while kids[i].kind() == kind
                    && j + 1 < kids.len()
                    && kids[j + 1].kind() == kind
                    && kids[j + 1].start_position().row == kids[j].end_position().row + 1
                {
                    j += 1;
                }
                if j > i {
                    out.push(range_kind(
                        kids[i].start_position().row,
                        kids[j].end_position().row,
                        if kind == "line_comment" { FoldingRangeKind::Comment } else { FoldingRangeKind::Imports },
                    ));
                }
                i = j + 1;
            }
        }
        stack.extend(kids.into_iter().filter(|k| k.child_count() > 0));
    }
    out
}

fn range_kind(start: usize, end: usize, kind: FoldingRangeKind) -> FoldingRange {
    FoldingRange { start_line: start as u32, end_line: end as u32, kind: Some(kind), ..Default::default() }
}

fn fold(node: Node, out: &mut Vec<FoldingRange>) {
    let (start, end) = (node.start_position().row, node.end_position().row);
    if end > start {
        if BRACED.contains(&node.kind()) && end - 1 > start {
            // Keep the closing brace's line visible.
            out.push(FoldingRange { start_line: start as u32, end_line: end as u32 - 1, ..Default::default() });
        } else if node.kind() == "block_comment" {
            out.push(range_kind(start, end, FoldingRangeKind::Comment));
        }
    }
    let mut c = node.walk();
    for child in node.children(&mut c) {
        if child.end_position().row > child.start_position().row {
            fold(child, out);
        }
    }
}

pub fn selection(doc: &Doc, pos: Position) -> SelectionRange {
    let offset = doc.offset(pos);
    let mut node = doc.tree.root_node().descendant_for_byte_range(offset, offset);
    let mut ranges: Vec<Range> = Vec::new();
    while let Some(n) = node {
        let r = doc.range(n);
        if ranges.last() != Some(&r) {
            ranges.push(r);
        }
        node = n.parent();
    }
    let mut out: Option<SelectionRange> = None;
    for range in ranges.into_iter().rev() {
        out = Some(SelectionRange { range, parent: out.map(Box::new) });
    }
    out.unwrap_or(SelectionRange { range: Range::new(pos, pos), parent: None })
}
