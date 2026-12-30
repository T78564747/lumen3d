//! Word (.docx) and PowerPoint (.pptx) files (M4): Office Open XML archives, read as Markdown so the Markdown
//! reader finds headings, **bold** terms, tables and equations. Office Math (OMML) equations become LaTeX.
//! Provenance points at the paragraph (DOCX, as `line`: the n-th paragraph or table of the body) or the slide
//! (PPTX, as `page`). Nothing in the archive is run: macros, embedded objects and links are never opened.

use crate::{convert::remap, ingest_markdown, IngestError, Ingested};
use lumen_core::spec::Locator;
use quick_xml::events::Event;
use std::io::{Cursor, Read};

/// The largest XML part read from an archive; a zip bomb stops here.
const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SLIDES: usize = 2000;
const MAX_DEPTH: usize = 512;

/// A parsed XML element: local name (namespace prefix dropped), attributes by qualified name (`w:val`, `r:id`), children.
#[derive(Debug, Default)]
struct El { name: String, attrs: Vec<(String, String)>, kids: Vec<Node> }
#[derive(Debug)]
enum Node { El(El), Text(String) }

impl El {
    /// An attribute by local name, unprefixed (`id`) or with any prefix (`w:val`).
    fn attr(&self, local: &str) -> Option<&str> { self.attrs.iter().find(|(k, _)| k == local || k.rsplit_once(':').is_some_and(|(_, l)| l == local)).map(|(_, v)| v.as_str()) }
    /// A prefixed attribute only: `r:id` on a slide entry, which also has a plain `id`.
    fn prefixed_attr(&self, local: &str) -> Option<&str> { self.attrs.iter().find(|(k, _)| k.rsplit_once(':').is_some_and(|(_, l)| l == local)).map(|(_, v)| v.as_str()) }
    fn els(&self) -> impl Iterator<Item = &El> { self.kids.iter().filter_map(|k| match k { Node::El(e) => Some(e), Node::Text(_) => None }) }
    fn child(&self, local: &str) -> Option<&El> { self.els().find(|e| e.name == local) }
    /// The first descendant with this name, depth first.
    fn find(&self, local: &str) -> Option<&El> { self.els().find_map(|e| if e.name == local { Some(e) } else { e.find(local) }) }
    /// The text of every `t` element (w:t, a:t, m:t) below, in order.
    fn t_text(&self) -> String {
        let mut s = String::new();
        fn walk(e: &El, in_t: bool, s: &mut String) {
            for k in &e.kids { match k { Node::Text(t) if in_t => s.push_str(t), Node::Text(_) => {}, Node::El(c) => walk(c, c.name == "t", s) } }
        }
        walk(self, self.name == "t", &mut s);
        s
    }
}

fn parse_xml(xml: &str) -> Result<El, String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut stack = vec![El::default()];
    let open = |e: &quick_xml::events::BytesStart| El {
        name: String::from_utf8_lossy(e.local_name().as_ref()).into_owned(),
        attrs: e.attributes().flatten().map(|a| (String::from_utf8_lossy(a.key.as_ref()).into_owned(), String::from_utf8_lossy(&a.value).into_owned())).collect(),
        kids: Vec::new(),
    };
    let text = |stack: &mut Vec<El>, t: String| { let top = stack.last_mut().expect("root"); if let Some(Node::Text(prev)) = top.kids.last_mut() { prev.push_str(&t) } else { top.kids.push(Node::Text(t)) } };
    loop {
        match reader.read_event().map_err(|e| format!("bad XML: {e}"))? {
            Event::Start(e) => { if stack.len() > MAX_DEPTH { return Err("XML nested too deeply".into()); } stack.push(open(&e)); }
            Event::Empty(e) => { let el = open(&e); stack.last_mut().expect("root").kids.push(Node::El(el)); }
            Event::End(_) => { let el = stack.pop().expect("balanced"); stack.last_mut().ok_or("unbalanced XML")?.kids.push(Node::El(el)); }
            Event::Text(t) => text(&mut stack, t.decode().map_err(|e| e.to_string())?.into_owned()),
            Event::CData(t) => text(&mut stack, String::from_utf8_lossy(&t).into_owned()),
            Event::GeneralRef(r) => {
                let c = match r.resolve_char_ref().map_err(|e| e.to_string())? {
                    Some(c) => c,
                    None => match r.decode().map_err(|e| e.to_string())?.as_ref() { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', _ => continue },
                };
                text(&mut stack, c.to_string());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 { return Err("unbalanced XML".into()); }
    stack.pop().expect("one").kids.into_iter().find_map(|k| match k { Node::El(e) => Some(e), Node::Text(_) => None }).ok_or_else(|| "empty XML".into())
}

type Archive<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn open<'a>(name: &str, bytes: &'a [u8], kind: &str) -> Result<Archive<'a>, IngestError> {
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| IngestError::Unreadable(format!("{name}: not a {kind} file ({e}); a password-protected file must be saved without a password first")))
}

/// One XML part of the archive as text, or None when the archive has no such part.
fn part(zip: &mut Archive, name: &str, limit: u64) -> Result<Option<String>, IngestError> {
    let f = match zip.by_name(name) { Ok(f) => f, Err(zip::result::ZipError::FileNotFound) => return Ok(None), Err(e) => return Err(IngestError::Unreadable(format!("{name}: {e}"))) };
    let mut s = String::new();
    f.take(limit + 1).read_to_string(&mut s).map_err(|e| IngestError::Unreadable(format!("{name}: {e}")))?;
    if s.len() as u64 > limit { return Err(IngestError::LimitExceeded(format!("{name} unpacks to more than {limit} bytes"))); }
    Ok(Some(s))
}

// ---- Office Math (OMML) to LaTeX -------------------------------------------------------------------------

fn omml(e: &El) -> String {
    let all = |e: &El| e.els().map(omml).collect::<String>();
    let part = |name: &str| e.child(name).map(all).unwrap_or_default();
    let val = |pr: &str, key: &str| e.child(pr).and_then(|p| p.child(key)).and_then(|k| k.attr("val")).map(str::to_string);
    let scripts = |sub: String, sup: String| format!("{}{}", if sub.is_empty() { String::new() } else { format!("_{{{sub}}}") }, if sup.is_empty() { String::new() } else { format!("^{{{sup}}}") });
    match e.name.as_str() {
        n if n.ends_with("Pr") => String::new(), // properties: fonts, sizes, alignment
        "r" => e.t_text(),
        "f" => format!("\\frac{{{}}}{{{}}}", part("num"), part("den")),
        "sSup" => format!("{{{}}}{}", part("e"), scripts(String::new(), part("sup"))),
        "sSub" => format!("{{{}}}{}", part("e"), scripts(part("sub"), String::new())),
        "sSubSup" => format!("{{{}}}{}", part("e"), scripts(part("sub"), part("sup"))),
        "sPre" => format!("{{}}{}{{{}}}", scripts(part("sub"), part("sup")), part("e")),
        "rad" => { let deg = part("deg"); if deg.is_empty() { format!("\\sqrt{{{}}}", part("e")) } else { format!("\\sqrt[{deg}]{{{}}}", part("e")) } }
        "d" => {
            let brace = |c: String| match c.as_str() { "{" => "\\{".to_string(), "}" => "\\}".to_string(), _ => c };
            let (beg, end) = (brace(val("dPr", "begChr").unwrap_or_else(|| "(".into())), brace(val("dPr", "endChr").unwrap_or_else(|| ")".into())));
            let sep = val("dPr", "sepChr").unwrap_or_else(|| ",".into());
            format!("{beg}{}{end}", e.els().filter(|k| k.name == "e").map(all).collect::<Vec<_>>().join(&sep))
        }
        "nary" => {
            let op = match val("naryPr", "chr").as_deref() { Some("∑") => "\\sum", Some("∏") => "\\prod", Some("∬") => "\\iint", Some("∭") => "\\iiint", Some("∮") => "\\oint", _ => "\\int" };
            format!("{op}{} {}", scripts(part("sub"), part("sup")), part("e"))
        }
        "func" => {
            let f = part("fName");
            let name = if ["sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "exp", "ln", "log", "arcsin", "arccos", "arctan"].contains(&f.trim()) { format!("\\{} ", f.trim()) } else { f };
            format!("{name}({})", part("e"))
        }
        "acc" => match val("accPr", "chr").as_deref() {
            Some("\u{307}" | "˙") => format!("\\dot{{{}}}", part("e")),
            Some("\u{308}" | "¨") => format!("\\ddot{{{}}}", part("e")),
            Some("\u{20D7}" | "→") => format!("\\vec{{{}}}", part("e")),
            _ => format!("\\hat{{{}}}", part("e")),
        },
        "bar" => format!("\\bar{{{}}}", part("e")),
        "limLow" => format!("{}_{{{}}}", part("e"), part("lim")),
        "limUpp" => format!("{}^{{{}}}", part("e"), part("lim")),
        "eqArr" => e.els().filter(|k| k.name == "e").map(all).collect::<Vec<_>>().join(", "),
        _ => all(e), // oMath, e, num, den, box, groupChr, borderBox, phant, m (matrix): their parts in order
    }
}

/// The formulas of an `oMathPara` (one per `oMath`) or a single `oMath`.
fn formulas(e: &El) -> Vec<String> {
    if e.name == "oMath" { return vec![omml(e)]; }
    e.els().filter(|k| k.name == "oMath").map(omml).collect()
}

// ---- Shared text building -----------------------------------------------------------------------------

/// Runs of one paragraph: text with its bold flag, merged so "**Hoo**" + "**ke**" stays one bold term.
#[derive(Default)]
struct Line { runs: Vec<(String, bool)> }
impl Line {
    fn push(&mut self, text: &str, bold: bool) {
        if text.is_empty() { return; }
        match self.runs.last_mut() { Some((t, b)) if *b == bold => t.push_str(text), _ => self.runs.push((text.to_string(), bold)) }
    }
    fn markdown(&self) -> String {
        self.runs.iter().map(|(t, bold)| {
            if !bold || t.trim().is_empty() { return t.clone(); }
            let core = t.trim();
            let (lead, tail) = (&t[..t.len() - t.trim_start().len()], &t[t.trim_end().len()..]);
            format!("{lead}**{core}**{tail}")
        }).collect::<String>().trim().to_string()
    }
}

/// A table as Markdown rows (first row = header), cells' paragraphs joined by spaces.
fn table_markdown(rows: Vec<Vec<String>>) -> Vec<String> {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if rows.len() < 2 || width == 0 { return rows.into_iter().map(|r| r.join(" ")).filter(|r| !r.trim().is_empty()).collect(); }
    let row = |r: &Vec<String>| format!("| {} |", (0..width).map(|i| r.get(i).map_or("", |c| c.as_str()).replace('|', "\\|")).collect::<Vec<_>>().join(" | "));
    let mut out = vec![row(&rows[0]), format!("|{}", " --- |".repeat(width))];
    out.extend(rows[1..].iter().map(row));
    out
}

// ---- Word -----------------------------------------------------------------------------------------------

fn bold_on(rpr: Option<&El>, tag: &str) -> bool { rpr.and_then(|p| p.child(tag)).is_some_and(|b| !matches!(b.attr("val"), Some("0" | "false" | "off"))) }

/// A Word paragraph: its text line, and the display formulas it holds on lines of their own.
fn docx_paragraph(p: &El) -> (String, Vec<String>) {
    let (mut line, mut display) = (Line::default(), Vec::new());
    fn walk(e: &El, line: &mut Line, display: &mut Vec<String>) {
        for k in e.els() {
            match k.name.as_str() {
                "pPr" | "rPr" | "del" | "moveFrom" | "instrText" => {} // properties, deleted text, field codes
                "r" => {
                    let bold = bold_on(k.child("rPr"), "b");
                    for part in k.els() { match part.name.as_str() { "t" => line.push(&part.t_text(), bold), "tab" | "br" | "cr" => line.push(" ", bold), _ => {} } }
                }
                "oMathPara" => display.extend(formulas(k)),
                "oMath" => { let f = omml(k); line.push(&format!(" ${f}$ "), false); }
                _ => walk(k, line, display), // hyperlink, ins, smartTag, sdt/sdtContent, fldSimple, customXml
            }
        }
    }
    walk(p, &mut line, &mut display);
    (line.markdown(), display)
}

/// Heading level by paragraph style id, from `word/styles.xml`: built-in names ("heading 2", "Title") stay English
/// in every language although the ids do not (German Word's id for "heading 1" is "berschrift1"); custom
/// styles count when they set an outline level. shortcut: `basedOn` inheritance is not followed.
fn style_levels(styles: &El) -> std::collections::HashMap<String, usize> {
    styles.els().filter(|s| s.name == "style" && s.attr("type") == Some("paragraph")).filter_map(|s| {
        let name = s.child("name").and_then(|n| n.attr("val")).unwrap_or_default().to_ascii_lowercase();
        let level = if name == "title" { Some(1) } else { name.strip_prefix("heading ").and_then(|n| n.parse().ok()) }
            .or_else(|| s.child("pPr")?.child("outlineLvl")?.attr("val")?.parse::<usize>().ok().map(|l| l + 1))?;
        Some((s.attr("styleId")?.to_string(), level))
    }).filter(|(_, l)| (1..=6).contains(l)).collect()
}

fn heading_level(p: &El, levels: &std::collections::HashMap<String, usize>) -> Option<usize> {
    let ppr = p.child("pPr");
    if let Some(l) = ppr.and_then(|p| p.child("outlineLvl")).and_then(|o| o.attr("val")).and_then(|v| v.parse::<usize>().ok()).filter(|l| *l < 6) { return Some(l + 1); }
    if let Some(id) = ppr.and_then(|p| p.child("pStyle")).and_then(|s| s.attr("val")) {
        if let Some(&l) = levels.get(id) { return Some(l); }
        let id = id.to_ascii_lowercase();
        if id == "title" { return Some(1); }
        if let Some(l) = id.strip_prefix("heading").and_then(|n| n.parse().ok()).filter(|n| (1..=6).contains(n)) { return Some(l); }
    }
    // A heading made by formatting: a short paragraph all in large bold type (14 pt or more; size is in half points).
    let runs: Vec<&El> = p.els().filter(|r| r.name == "r" && !r.t_text().trim().is_empty()).collect();
    let size = |r: &El| r.child("rPr").and_then(|p| p.child("sz")).and_then(|s| s.attr("val")).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let words = runs.iter().map(|r| r.t_text()).collect::<String>().split_whitespace().count();
    (!runs.is_empty() && words <= 12 && runs.iter().all(|r| bold_on(r.child("rPr"), "b") && size(r) >= 28)).then(|| if runs.iter().all(|r| size(r) >= 36) { 1 } else { 2 })
}

/// Word body to Markdown, and for each Markdown line the body block (paragraph or table, 1-based) it came from.
fn docx_markdown(body: &El, levels: &std::collections::HashMap<String, usize>) -> (String, Vec<u32>) {
    let (mut md, mut block_of, mut block) = (String::new(), Vec::new(), 0u32);
    let emit = |md: &mut String, block_of: &mut Vec<u32>, lines: Vec<String>, block: u32| {
        for l in lines { md.push_str(&l); md.push('\n'); block_of.push(block); }
        md.push('\n'); block_of.push(block);
    };
    fn blocks(e: &El) -> Vec<&El> { e.els().flat_map(|k| if k.name == "sdt" { k.child("sdtContent").map(blocks).unwrap_or_default() } else { vec![k] }).collect() }
    for b in blocks(body) {
        match b.name.as_str() {
            "p" => {
                block += 1;
                let (text, display) = docx_paragraph(b);
                let mut lines = Vec::new();
                if !text.is_empty() {
                    let list = b.child("pPr").and_then(|p| p.child("numPr")).is_some();
                    // A heading's own bold is not a term: the heading text is used plain.
                    lines.push(match heading_level(b, levels) { Some(n) => format!("{} {}", "#".repeat(n), text.replace("**", "")), None if list => format!("- {text}"), None => text });
                }
                lines.extend(display.into_iter().filter(|f| !f.trim().is_empty()).map(|f| format!("$${f}$$")));
                if !lines.is_empty() { emit(&mut md, &mut block_of, lines, block); }
            }
            "tbl" => {
                block += 1;
                let rows: Vec<Vec<String>> = b.els().filter(|r| r.name == "tr").map(|r| r.els().filter(|c| c.name == "tc").map(|c| c.els().filter(|p| p.name == "p").map(|p| docx_paragraph(p).0).collect::<Vec<_>>().join(" ")).collect()).collect();
                emit(&mut md, &mut block_of, table_markdown(rows), block);
            }
            _ => {}
        }
    }
    (md, block_of)
}

pub fn ingest_docx(name: &str, bytes: &[u8]) -> Result<Ingested, IngestError> {
    let mut zip = open(name, bytes, "Word (.docx)")?;
    let xml = part(&mut zip, "word/document.xml", MAX_PART_BYTES)?.ok_or_else(|| IngestError::Unreadable(format!("{name}: no word/document.xml (not a Word document)")))?;
    let doc = parse_xml(&xml).map_err(|e| IngestError::Unreadable(format!("{name}: {e}")))?;
    let body = doc.child("body").ok_or_else(|| IngestError::Unreadable(format!("{name}: the document has no body")))?;
    let levels = match part(&mut zip, "word/styles.xml", MAX_PART_BYTES)? { Some(x) => parse_xml(&x).map(|s| style_levels(&s)).unwrap_or_default(), None => Default::default() };
    let (md, block_of) = docx_markdown(body, &levels);
    let mut ing = ingest_markdown(name, &md)?;
    // Markdown line -> Word paragraph, keeping the heading path.
    let fix = |l: &mut Locator| if let Locator::Heading { line, .. } = l && let Some(&b) = block_of.get(line.saturating_sub(1) as usize) { *line = b; };
    for n in &mut ing.graph.nodes { for p in &mut n.provenance { fix(&mut p.locator); } }
    for e in &mut ing.graph.edges { if let Some(p) = &mut e.provenance { fix(&mut p.locator); } }
    Ok(ing)
}

// ---- PowerPoint -----------------------------------------------------------------------------------------

/// A DrawingML paragraph (`a:p`): runs, line breaks, fields, and equations (`a14:m`, the Choice of an
/// AlternateContent; its Fallback is a picture of the same equation and is skipped).
fn pptx_paragraph(p: &El) -> String {
    let mut line = Line::default();
    fn walk(e: &El, line: &mut Line) {
        for k in e.els() {
            match k.name.as_str() {
                "pPr" | "rPr" | "endParaRPr" | "Fallback" => {}
                "r" | "fld" => { let bold = k.child("rPr").and_then(|p| p.attr("b")).is_some_and(|b| b == "1" || b == "true"); line.push(&k.t_text(), bold); }
                "br" => line.push(" ", false),
                "oMathPara" | "oMath" => for f in formulas(k) { line.push(&format!(" $${f}$$ "), false); },
                _ => walk(k, line), // AlternateContent, Choice, a14:m
            }
        }
    }
    walk(p, &mut line);
    line.markdown()
}

/// A slide's text: the title first (as a heading), then every other shape's paragraphs and tables, in order.
fn slide_lines(slide: &El, first: bool) -> Vec<String> {
    let (mut title, mut body) = (None, Vec::new());
    fn shapes<'a>(e: &'a El, out: &mut Vec<&'a El>) { for k in e.els() { match k.name.as_str() { "sp" | "graphicFrame" => out.push(k), "grpSp" => shapes(k, out), _ => {} } } }
    let mut all = Vec::new();
    if let Some(tree) = slide.find("spTree") { shapes(tree, &mut all); }
    for sh in all {
        if sh.name == "graphicFrame" {
            if let Some(tbl) = sh.find("tbl") {
                let rows = tbl.els().filter(|r| r.name == "tr").map(|r| r.els().filter(|c| c.name == "tc").map(|c| c.find("txBody").map(|t| t.els().filter(|p| p.name == "p").map(pptx_paragraph).collect::<Vec<_>>().join(" ")).unwrap_or_default()).collect()).collect();
                body.push(String::new());
                body.extend(table_markdown(rows));
                body.push(String::new());
            }
            continue;
        }
        let is_title = sh.find("nvPr").and_then(|n| n.child("ph")).and_then(|ph| ph.attr("type")).is_some_and(|t| t == "title" || t == "ctrTitle");
        let paras: Vec<String> = sh.child("txBody").map(|t| t.els().filter(|p| p.name == "p").map(pptx_paragraph).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
        if is_title && title.is_none() { title = Some(paras.join(" ")); } else { for p in paras { body.push(p); body.push(String::new()); } }
    }
    let mut out = Vec::new();
    if let Some(t) = title.filter(|t| !t.is_empty()) { out.push(format!("{} {t}", if first { "#" } else { "##" })); out.push(String::new()); }
    out.extend(body);
    out
}

/// Slide part names in presentation order (`p:sldIdLst`, resolved through the relationships part); falls back
/// to the slide files' numbers when the deck has no list.
fn slide_order(zip: &mut Archive) -> Result<Vec<String>, IngestError> {
    let mut by_number: Vec<(u32, String)> = zip.file_names().filter_map(|n| n.ok().map(|n| n.into_owned()))
        .filter_map(|n| n.strip_prefix("ppt/slides/slide").and_then(|r| r.strip_suffix(".xml")).and_then(|k| k.parse().ok()).map(|k| (k, n.clone()))).collect();
    by_number.sort();
    let fallback = by_number.into_iter().map(|(_, n)| n).collect::<Vec<_>>();
    let (Some(pres), Some(rels)) = (part(zip, "ppt/presentation.xml", MAX_PART_BYTES)?, part(zip, "ppt/_rels/presentation.xml.rels", MAX_PART_BYTES)?) else { return Ok(fallback) };
    let (Ok(pres), Ok(rels)) = (parse_xml(&pres), parse_xml(&rels)) else { return Ok(fallback) };
    let target = |id: &str| rels.els().find(|r| r.attr("Id") == Some(id)).and_then(|r| r.attr("Target")).map(|t| format!("ppt/{}", t.trim_start_matches('/').trim_start_matches("ppt/")));
    let ordered: Vec<String> = pres.child("sldIdLst").map(|l| l.els().filter_map(|s| s.prefixed_attr("id")).filter_map(target).collect()).unwrap_or_default();
    Ok(if ordered.is_empty() { fallback } else { ordered })
}

pub fn ingest_pptx(name: &str, bytes: &[u8]) -> Result<Ingested, IngestError> {
    let mut zip = open(name, bytes, "PowerPoint (.pptx)")?;
    let slides = slide_order(&mut zip)?;
    if slides.is_empty() { return Err(IngestError::Unreadable(format!("{name}: no slides (not a PowerPoint deck)"))); }
    if slides.len() > MAX_SLIDES { return Err(IngestError::LimitExceeded(format!("{name} has {} slides (limit {MAX_SLIDES})", slides.len()))); }
    let (mut md, mut slide_of) = (String::new(), Vec::new());
    for (k, s) in slides.iter().enumerate() {
        let Some(xml) = part(&mut zip, s, MAX_PART_BYTES)? else { continue };
        let slide = parse_xml(&xml).map_err(|e| IngestError::Unreadable(format!("{name}: slide {}: {e}", k + 1)))?;
        for l in slide_lines(&slide, k == 0) { md.push_str(&l); md.push('\n'); slide_of.push(k as u32 + 1); }
        md.push('\n'); slide_of.push(k as u32 + 1);
    }
    let mut ing = ingest_markdown(name, &md)?;
    remap(&mut ing, |line| slide_of.get(line.checked_sub(1)? as usize).map(|&n| Locator::Page { n, bbox: None }));
    Ok(ing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::graph::NodeKind;
    use std::io::Write;

    fn zip_of(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in parts {
            w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

    fn docx(body: &str) -> Vec<u8> { zip_of(&[("word/document.xml", &format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document {W}><w:body>{body}<w:sectPr/></w:body></w:document>"#))]) }

    /// Word: headings by style, bold terms (split across runs), values, Office Math equations (display and
    /// inline, fractions, roots, scripts, Greek), a table; provenance by paragraph.
    #[test]
    fn a_word_document_with_office_math() {
        let body = r#"
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Hooke&apos;s law</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">A spring of </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>stiff</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>ness</w:t></w:r><w:r><w:t xml:space="preserve"> k = 200 N/m pulls back:</w:t></w:r></w:p>
<w:p><m:oMathPara><m:oMath><m:r><m:t>F=-k</m:t></m:r><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara></w:p>
<w:p><w:r><w:t xml:space="preserve">It oscillates with period </w:t></w:r><m:oMath><m:r><m:t>T=2π</m:t></m:r><m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e><m:f><m:num><m:r><m:t>m</m:t></m:r></m:num><m:den><m:r><m:t>k</m:t></m:r></m:den></m:f></m:e></m:rad></m:oMath><w:r><w:t>.</w:t></w:r></w:p>
<w:p><m:oMathPara><m:oMath><m:r><m:t>E=</m:t></m:r><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f><m:r><m:t>k</m:t></m:r><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></m:oMathPara></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>mass (kg)</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>period (s)</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>0.5</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>0.314</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:del><w:r><w:delText>deleted words</w:delText></w:r></w:del><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>HYPERLINK "x"</w:instrText></w:r></w:p>"#;
        let ing = ingest_docx("spring.docx", &docx(body)).unwrap();
        let g = &ing.graph;
        let label = |k: NodeKind| g.of_kind(k).map(|n| n.label.clone()).collect::<Vec<_>>();
        assert!(label(NodeKind::Concept).iter().any(|l| l == "Hooke's law"), "{:?}", label(NodeKind::Concept));
        assert!(label(NodeKind::Entity).iter().any(|l| l == "stiffness"), "bold runs merge: {:?}", label(NodeKind::Entity));
        let eqs = label(NodeKind::Equation);
        for want in ["F=-kx", "\\frac{m}{k}", "\\frac{1}{2}k{x}^{2}"] { assert!(eqs.iter().any(|e| e.replace(' ', "").contains(want)), "{want} in {eqs:?}"); }
        let hooke = g.of_kind(NodeKind::Equation).find(|n| n.label.contains("-k")).unwrap();
        assert!(hooke.equation.as_ref().unwrap().ast.is_some(), "Office Math parses: {}", hooke.label);
        assert!(matches!(&hooke.provenance[0].locator, Locator::Heading { line: 3, path } if path[0] == "Hooke's law"), "paragraph 3: {:?}", hooke.provenance[0].locator);
        let k = g.nodes.iter().find(|n| n.variable.as_ref().is_some_and(|v| v.symbol == "k" && v.value.is_some())).expect("k = 200 N/m");
        assert_eq!(k.variable.as_ref().unwrap().value, Some(200.0));
        assert_eq!(ing.tables[0].columns, ["mass (kg)", "period (s)"]);
        assert!(!g.nodes.iter().any(|n| n.label.contains("deleted") || n.label.contains("HYPERLINK")), "deleted text and field codes are not read");
    }

    const P: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

    fn slide(title: &str, body: &str) -> String {
        format!(r#"<p:sld {P}><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>{title}</a:t></a:r></a:p></p:txBody></p:sp>{body}</p:spTree></p:cSld></p:sld>"#)
    }

    /// PowerPoint: slides in the deck's order (not their file numbers), titles as headings, equations from the
    /// AlternateContent choice (not the picture fallback), a table; provenance by slide.
    #[test]
    fn a_powerpoint_deck_in_presentation_order() {
        let text = |t: &str| format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Body"/><p:cNvSpPr/><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:rPr b="1"/><a:t>{t}</a:t></a:r></a:p></p:txBody></p:sp>"#);
        let math = r#"<p:sp><p:txBody><a:p><mc:AlternateContent><mc:Choice Requires="a14"><a14:m><m:oMathPara><m:oMath><m:r><m:t>v=g</m:t></m:r><m:r><m:t>t</m:t></m:r></m:oMath></m:oMathPara></a14:m></mc:Choice><mc:Fallback><a:r><a:t>PICTURE OF THE EQUATION</a:t></a:r></mc:Fallback></mc:AlternateContent></a:p></p:txBody></p:sp>"#;
        let table = r#"<p:graphicFrame><a:graphic><a:graphicData><a:tbl><a:tr><a:tc><a:txBody><a:p><a:r><a:t>t (s)</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>v (m/s)</a:t></a:r></a:p></a:txBody></a:tc></a:tr><a:tr><a:tc><a:txBody><a:p><a:r><a:t>1</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>9.8</a:t></a:r></a:p></a:txBody></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#;
        // slide2.xml is shown first: the author moved it to the front.
        let deck = zip_of(&[
            ("ppt/presentation.xml", &format!(r#"<p:presentation {P}><p:sldIdLst><p:sldId id="257" r:id="rId3"/><p:sldId id="256" r:id="rId2"/></p:sldIdLst></p:presentation>"#)),
            ("ppt/_rels/presentation.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="slide" Target="slides/slide1.xml"/><Relationship Id="rId3" Type="slide" Target="slides/slide2.xml"/></Relationships>"#),
            ("ppt/slides/slide1.xml", &slide("Measuring g", &format!("{}{table}", text("drop timing")))),
            ("ppt/slides/slide2.xml", &slide("Free fall", &format!("{}{math}", text("acceleration")))),
        ]);
        let ing = ingest_pptx("fall.pptx", &deck).unwrap();
        let g = &ing.graph;
        let concept = |l: &str| g.of_kind(NodeKind::Concept).find(|n| n.label == l).unwrap_or_else(|| panic!("{l}: {:?}", g.of_kind(NodeKind::Concept).map(|n| &n.label).collect::<Vec<_>>()));
        assert!(matches!(concept("Free fall").provenance[0].locator, Locator::Page { n: 1, .. }), "the moved slide is slide 1");
        assert!(matches!(concept("Measuring g").provenance[0].locator, Locator::Page { n: 2, .. }));
        let eq = g.of_kind(NodeKind::Equation).find(|n| n.label.replace(' ', "") == "v=gt").expect("the equation from the choice");
        assert!(matches!(eq.provenance[0].locator, Locator::Page { n: 1, .. }));
        assert!(!g.nodes.iter().any(|n| n.label.contains("PICTURE") || n.text.as_deref().is_some_and(|t| t.contains("PICTURE"))), "the fallback picture is not read as text");
        assert!(g.of_kind(NodeKind::Entity).any(|n| n.label == "acceleration"), "bold text");
        assert_eq!(ing.tables[0].columns, ["t (s)", "v (m/s)"]);
    }

    /// Heading levels from styles.xml (ids are localised, names are not), direct outline levels, and headings
    /// made by formatting alone (large bold type, as macOS textutil and many authors write them).
    #[test]
    fn headings_in_any_language_and_by_formatting() {
        let styles = format!(r#"<w:styles {W}><w:style w:type="paragraph" w:styleId="berschrift2"><w:name w:val="heading 2"/></w:style><w:style w:type="paragraph" w:styleId="Kapitel"><w:name w:val="Kapitel"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style></w:styles>"#);
        let doc = format!(r#"<w:document {W}><w:body>
<w:p><w:pPr><w:pStyle w:val="Kapitel"/></w:pPr><w:r><w:t>Mechanik</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="berschrift2"/></w:pPr><w:r><w:t>Federpendel</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/><w:sz w:val="32"/></w:rPr><w:t>Damping</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/><w:sz w:val="32"/></w:rPr><w:t>A whole bold paragraph in a large font is still body text when it runs on for many more words than any heading would.</w:t></w:r></w:p>
</w:body></w:document>"#);
        let ing = ingest_docx("de.docx", &zip_of(&[("word/document.xml", &doc), ("word/styles.xml", &styles)])).unwrap();
        let path = |l: &str| ing.graph.of_kind(NodeKind::Concept).find(|n| n.label == l).map(|n| match &n.provenance[0].locator { Locator::Heading { path, .. } => path.clone(), _ => vec![] });
        assert_eq!(path("Mechanik"), Some(vec!["Mechanik".to_string()]));
        assert_eq!(path("Federpendel"), Some(vec!["Mechanik".to_string(), "Federpendel".to_string()]));
        assert_eq!(path("Damping"), Some(vec!["Mechanik".to_string(), "Damping".to_string()]), "a large bold short line is a level-2 heading");
        assert!(!ing.graph.of_kind(NodeKind::Concept).any(|n| n.label.starts_with("A whole bold")), "long bold text is not a heading");
    }

    #[test]
    fn office_math_structures_become_latex() {
        let m = |xml: &str| omml(&parse_xml(&format!(r#"<m:oMath xmlns:m="m">{xml}</m:oMath>"#)).unwrap());
        assert_eq!(m(r#"<m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub><m:r><m:t>i=1</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:sSub><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sub><m:r><m:t>i</m:t></m:r></m:sub></m:sSub></m:e></m:nary>"#), r"\sum_{i=1}^{n} {x}_{i}");
        assert_eq!(m(r#"<m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:d>"#), "[a,b]");
        assert_eq!(m(r#"<m:func><m:fName><m:r><m:t>sin</m:t></m:r></m:fName><m:e><m:r><m:t>ωt</m:t></m:r></m:e></m:func>"#), r"\sin (ωt)");
        assert_eq!(m(r#"<m:acc><m:accPr><m:chr m:val="̇"/></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>"#), r"\dot{x}");
        assert_eq!(m(r#"<m:rad><m:deg><m:r><m:t>3</m:t></m:r></m:deg><m:e><m:r><m:t>V</m:t></m:r></m:e></m:rad>"#), r"\sqrt[3]{V}");
    }

    #[test]
    fn not_an_office_file_and_a_zip_bomb_are_refused() {
        assert!(matches!(ingest_docx("x.docx", b"plain text"), Err(IngestError::Unreadable(m)) if m.contains("not a Word")));
        assert!(matches!(ingest_pptx("x.pptx", &zip_of(&[("readme.txt", "hi")])), Err(IngestError::Unreadable(m)) if m.contains("no slides")));
        assert!(matches!(ingest_docx("x.docx", &zip_of(&[("readme.txt", "hi")])), Err(IngestError::Unreadable(m)) if m.contains("no word/document.xml")));
        // A part that unpacks past the limit stops there (tested with a small limit; the real one is 64 MB).
        let bomb = zip_of(&[("word/document.xml", &"<w:p/>".repeat(200_000))]);
        assert!(bomb.len() < 20_000, "compresses well: {}", bomb.len());
        let mut z = open("bomb.docx", &bomb, "Word").unwrap();
        assert!(matches!(part(&mut z, "word/document.xml", 100_000), Err(IngestError::LimitExceeded(_))));
        assert!(parse_xml(&format!("{}{}", "<a>".repeat(MAX_DEPTH + 5), "</a>".repeat(MAX_DEPTH + 5))).is_err(), "deep nesting is refused");
    }
}
