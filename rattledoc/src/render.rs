//! Writes the HTML pages, the source pages and the search index.

use crate::extract::{Crate, Item, Module};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

const STYLE: &str = include_str!("../assets/style.css");
const SEARCH_JS: &str = include_str!("../assets/search.js");

/// The sections of a module page, in order: (node kind, heading).
const SECTIONS: &[(&str, &str)] = &[
    ("use_declaration", "Re-exports"),
    ("macro_definition", "Macros"),
    ("struct_item", "Structs"),
    ("enum_item", "Enums"),
    ("trait_item", "Traits"),
    ("function_item", "Functions"),
    ("type_item", "Type aliases"),
    ("const_item", "Constants"),
    ("static_item", "Statics"),
    ("ghost_item", "Ghost items"),
    ("impl_item", "Implementations"),
];

pub struct Totals {
    pub pages: usize,
    /// Item nodes written out (not counting modules, which are pages).
    pub items: usize,
    /// Fields and variants written out.
    pub members: usize,
}

pub fn write_crate(k: &Crate, out: &Path, index: &mut Vec<serde_json::Value>) -> std::io::Result<Totals> {
    let mut totals = Totals { pages: 0, items: 0, members: 0 };
    for (mi, m) in k.modules.iter().enumerate() {
        let depth = m.path.len();
        let root = "../".repeat(depth);
        let dir = m.path.iter().fold(out.to_path_buf(), |d, p| d.join(p));
        std::fs::create_dir_all(&dir)?;
        let url_dir = format!("{}/", m.path.join("/"));
        let mut body = String::new();
        let modpath = m.path.join("::");
        let kind = if mi == 0 { "Crate" } else { "Module" };
        let _ = write!(body, "<h1>{kind} <span class=\"path\">{}</span>", breadcrumbs(&m.path));
        let _ = write!(body, " <a class=\"src\" href=\"{}\">source</a></h1>", src_link(&root, k, m.file, (m.line, m.line)));
        if !m.inner_attrs.is_empty() {
            let _ = write!(body, "<pre class=\"attrs\">{}</pre>", esc(&m.inner_attrs.join("\n")));
        }
        body.push_str(&markdown(&m.docs));

        let subs: Vec<&Module> = k.modules.iter().filter(|s| s.path.len() == m.path.len() + 1 && s.path.starts_with(&m.path)).collect();
        // Table of contents.
        let mut toc = String::new();
        if !subs.is_empty() {
            toc.push_str("<h2>Modules</h2><table class=\"toc\">");
            for s in &subs {
                let name = s.path.last().unwrap();
                let _ = write!(toc, "<tr><td><a href=\"{}/index.html\">{}</a></td><td>{}</td></tr>", esc(name), esc(name), summary_html(&s.docs));
                index.push(entry(name, &s.path.join("::"), "mod", &format!("{}{}/index.html", url_dir, name), &s.docs));
            }
            toc.push_str("</table>");
        }
        let mut details = String::new();
        let mut ids: HashMap<String, usize> = HashMap::new();
        for (kind, heading) in SECTIONS {
            let items: Vec<&Item> = m.items.iter().filter(|i| section_of(i.kind) == *kind).collect();
            if items.is_empty() {
                continue;
            }
            let _ = write!(toc, "<h2>{heading}</h2><table class=\"toc\">");
            let _ = write!(details, "<h2 id=\"{}\">{heading}</h2>", kind);
            for it in items {
                let id = unique(&mut ids, anchor(it));
                let _ = write!(toc, "<tr><td><a href=\"#{id}\">{}</a></td><td>{}</td></tr>", esc(&title(it)), summary_html(&it.docs));
                let page_url = format!("{url_dir}index.html");
                details.push_str(&item_html(k, it, &id, &root, &modpath, &page_url, index, &mut totals));
            }
            toc.push_str("</table>");
        }
        body.push_str(&toc);
        body.push_str(&details);
        let html = page(&format!("{modpath} - Rattle"), &root, &body);
        std::fs::write(dir.join("index.html"), html)?;
        totals.pages += 1;
    }
    for f in &k.files {
        let rel = format!("src/{}/{}.html", k.name, f.rel);
        let depth = rel.matches('/').count();
        let root = "../".repeat(depth);
        let mut body = format!("<h1 class=\"srcname\">{}/{}</h1><pre class=\"source\">", esc(&k.name), esc(&f.rel));
        for (i, line) in f.text.lines().enumerate() {
            let n = i + 1;
            let _ = writeln!(body, "<span class=\"line\" id=\"L{n}\"><a class=\"ln\" href=\"#L{n}\">{n}</a>{}</span>", esc(line));
        }
        body.push_str("</pre>");
        let path = out.join(&rel);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, page(&format!("{} - source", f.rel), &root, &body))?;
    }
    Ok(totals)
}

#[allow(clippy::too_many_arguments)]
fn item_html(k: &Crate, it: &Item, id: &str, root: &str, modpath: &str, page_url: &str, index: &mut Vec<serde_json::Value>, totals: &mut Totals) -> String {
    totals.items += 1;
    let mut h = String::new();
    let kind = if it.kind == "impl_item" { String::new() } else { format!("<span class=\"kind\">{}</span> ", kind_word(it.kind)) };
    let _ = write!(h, "<section class=\"item\" id=\"{id}\"><h3>{kind}<a href=\"#{id}\">{}</a>", esc(&title(it)));
    let _ = write!(h, " <a class=\"src\" href=\"{}\">source</a></h3>", src_link(root, k, it.file, it.lines));
    if let Some(o) = &it.origin {
        let _ = write!(h, "<p class=\"origin\">Written in the private module <code>{}</code>.</p>", esc(o));
    }
    let attrs: Vec<&String> = it.attrs.iter().collect();
    let mut sig = String::new();
    for a in attrs {
        let _ = writeln!(sig, "<span class=\"attr\">{}</span>", esc(a));
    }
    sig.push_str(&esc(&it.sig));
    let _ = write!(h, "<pre class=\"sig\"><code>{sig}</code></pre>");
    if !it.contracts.is_empty() {
        let label = if it.kind == "struct_item" { "Invariants" } else { "Contract" };
        let _ = write!(h, "<div class=\"contract\"><h4>{label}</h4><pre><code>{}</code></pre></div>", esc(&it.contracts.join("\n")));
    }
    h.push_str(&markdown(&it.docs));
    let full = match it.kind {
        "impl_item" => format!("{modpath}::{}", it.name.split('<').next().unwrap_or("").trim()),
        "use_declaration" => format!("{modpath}::{}", it.name),
        _ => format!("{modpath}::{}", it.name),
    };
    if it.kind != "impl_item" {
        index.push(entry(&it.name, &full, kind_word(it.kind), &format!("{page_url}#{id}"), &it.docs));
    }
    if !it.members.is_empty() || it.hidden > 0 {
        h.push_str("<div class=\"members\">");
        let mut ids = HashMap::new();
        for m in &it.members {
            let mid = unique(&mut ids, format!("{id}.{}", anchor(m)));
            if m.kind == "field" || m.kind == "variant" {
                totals.members += 1;
                let _ = write!(h, "<div class=\"member\" id=\"{mid}\"><pre class=\"sig\"><code>");
                for a in &m.attrs {
                    let _ = writeln!(h, "<span class=\"attr\">{}</span>", esc(a));
                }
                let _ = write!(h, "{}</code></pre>{}</div>", esc(&m.sig), markdown(&m.docs));
                index.push(entry(&m.name, &format!("{full}::{}", m.name), m.kind, &format!("{page_url}#{mid}"), &m.docs));
            } else {
                h.push_str(&item_html(k, m, &mid, root, &full, page_url, index, totals));
            }
        }
        if it.hidden > 0 {
            let _ = write!(h, "<p class=\"hidden\">{} private member{} not shown.</p>", it.hidden, if it.hidden == 1 { "" } else { "s" });
        }
        h.push_str("</div>");
    }
    h.push_str("</section>");
    h
}

fn section_of(kind: &str) -> &str {
    if kind == "function_signature_item" { "function_item" } else { kind }
}

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "function_item" | "function_signature_item" => "fn",
        "struct_item" => "struct",
        "enum_item" => "enum",
        "trait_item" => "trait",
        "impl_item" => "impl",
        "const_item" => "const",
        "static_item" => "static",
        "type_item" => "type",
        "macro_definition" => "macro",
        "ghost_item" => "ghost",
        "use_declaration" => "use",
        "field" => "field",
        "variant" => "variant",
        _ => "item",
    }
}

fn title(it: &Item) -> String {
    match it.kind {
        "impl_item" => it.sig.split_whitespace().collect::<Vec<_>>().join(" "),
        "macro_definition" => format!("{}!", it.name),
        _ => it.name.clone(),
    }
}

fn anchor(it: &Item) -> String {
    let name: String = it.name.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect();
    format!("{}.{}", kind_word(it.kind), name)
}

fn unique(ids: &mut HashMap<String, usize>, id: String) -> String {
    let n = ids.entry(id.clone()).or_default();
    *n += 1;
    if *n == 1 { id } else { format!("{id}-{n}") }
}

fn src_link(root: &str, k: &Crate, file: usize, lines: (usize, usize)) -> String {
    let rel = &k.files[file].rel;
    if lines.0 == lines.1 {
        format!("{root}src/{}/{rel}.html#L{}", k.name, lines.0)
    } else {
        format!("{root}src/{}/{rel}.html#L{}-L{}", k.name, lines.0, lines.1)
    }
}

fn breadcrumbs(path: &[String]) -> String {
    let mut s = String::new();
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            s.push_str("::");
        }
        let up = path.len() - 1 - i;
        let _ = write!(s, "<a href=\"{}index.html\">{}</a>", "../".repeat(up), esc(p));
    }
    s
}

fn entry(name: &str, path: &str, kind: &str, url: &str, docs: &str) -> serde_json::Value {
    serde_json::json!({ "n": name, "p": path, "k": kind, "u": url, "d": summary_text(docs) })
}

/// The first paragraph of the docs.
fn first_para(docs: &str) -> String {
    docs.split("\n\n").next().unwrap_or("").trim().to_string()
}

fn summary_html(docs: &str) -> String {
    let h = markdown(&first_para(docs));
    h.trim().trim_start_matches("<div class=\"docs\">").trim_end_matches("</div>").trim().trim_start_matches("<p>").trim_end_matches("</p>").to_string()
}

fn summary_text(docs: &str) -> String {
    let p = first_para(docs).replace('`', "").replace('\n', " ");
    if p.chars().count() > 140 { format!("{}…", p.chars().take(140).collect::<String>()) } else { p }
}

pub fn markdown(src: &str) -> String {
    if src.trim().is_empty() {
        return String::new();
    }
    use pulldown_cmark::{html, Options, Parser};
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_FOOTNOTES | Options::ENABLE_TASKLISTS;
    let mut out = String::from("<div class=\"docs\">");
    html::push_html(&mut out, Parser::new_ext(src, opts));
    out.push_str("</div>");
    out
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

pub fn page(title: &str, root: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
<title>{}</title><link rel=\"stylesheet\" href=\"{root}style.css\"></head>\
<body data-root=\"{root}\"><header><a href=\"{root}index.html\">rattledoc</a>\
<input id=\"search\" type=\"search\" placeholder=\"Search (press /)\" autocomplete=\"off\"></header>\
<div id=\"results\" hidden></div><main>{body}</main>\
<script src=\"{root}search-index.js\"></script><script src=\"{root}search.js\"></script></body></html>\n",
        esc(title)
    )
}

pub fn write_shared(out: &Path, crates: &[(String, String)], index: &[serde_json::Value]) -> std::io::Result<()> {
    let json = serde_json::to_string(index).unwrap();
    std::fs::write(out.join("search-index.json"), &json)?;
    // file:// pages can't fetch() the JSON, so the same data also comes as a script.
    std::fs::write(out.join("search-index.js"), format!("window.RATTLEDOC_INDEX = {json};\n"))?;
    std::fs::write(out.join("search.js"), SEARCH_JS)?;
    std::fs::write(out.join("style.css"), STYLE)?;
    let mut body = String::from("<h1>Crates</h1><table class=\"toc\">");
    for (name, docs) in crates {
        let _ = write!(body, "<tr><td><a href=\"{0}/index.html\">{0}</a></td><td>{1}</td></tr>", esc(name), summary_html(docs));
    }
    body.push_str("</table>");
    std::fs::write(out.join("index.html"), page("Rattle docs", "", &body))
}
