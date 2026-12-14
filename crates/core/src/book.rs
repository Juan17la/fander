//! Book formats -> one simple document model (chapters of styled text blocks).
//! Every UI renders this model; nobody renders raw XHTML.

use anyhow::{Context, Result, anyhow, bail};
use scraper::{Html, node::Node};
use std::io::Read;
use std::ops::Range;
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Default, Clone)]
pub struct Document {
    pub title: String,
    pub author: String,
    /// EPUB `dc:subject` entries (AO3 puts fandoms, ships and tags there).
    pub tags: Vec<String>,
    /// Plain-text `dc:description`.
    pub summary: String,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Default, Clone)]
pub struct Chapter {
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Para,
    Heading,
    Quote,
    Rule,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub text: String,
    /// Byte ranges into `text` that are bold/italic.
    pub styles: Vec<(Range<usize>, Style)>,
}

impl Chapter {
    /// This chapter with block texts replaced where `texts` has one (a translation as it comes
    /// in); replaced blocks lose their bold/italic, whose ranges no longer fit.
    pub fn with_texts(&self, texts: &[Option<String>]) -> Chapter {
        let blocks = self
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| match texts.get(i) {
                Some(Some(t)) if b.kind != BlockKind::Rule => Block { kind: b.kind, text: t.clone(), styles: vec![] },
                _ => b.clone(),
            })
            .collect();
        Chapter { title: self.title.clone(), blocks }
    }
}

impl Block {
    /// Byte ranges of sentences worth speaking (skips whitespace/punctuation-only pieces).
    /// Unicode's sentence rules also split after "Mr." and "Dr." and before a dialogue tag
    /// (`"Really?" she asked.`); those pieces are put back together.
    pub fn sentences(&self) -> Vec<Range<usize>> {
        let pieces = self
            .text
            .split_sentence_bound_indices()
            .filter(|(_, s)| s.chars().any(char::is_alphanumeric))
            .map(|(i, s)| i..i + s.trim_end().len());
        let mut out: Vec<Range<usize>> = vec![];
        for p in pieces {
            match out.last_mut() {
                Some(prev) if continues(&self.text[prev.clone()], &self.text[p.clone()]) => prev.end = p.end,
                _ => out.push(p),
            }
        }
        out
    }
}

/// Words that end in a period without ending the sentence ("Mr.", "Dr.", "e.g.").
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "mx", "dr", "prof", "sr", "jr", "st", "mt", "vs", "gen", "col", "capt", "lt", "sgt", "cpt", "rev", "hon", "fig", "approx", "inc", "ltd", "e.g", "i.e", "cf",
];

/// Whether `next` belongs to the sentence `prev` (cut off by the sentence rules): `prev` ends in
/// an abbreviation or a single initial, or `next` carries on in lower case (a dialogue tag).
fn continues(prev: &str, next: &str) -> bool {
    let last = prev.rsplit(char::is_whitespace).next().unwrap_or("");
    let word = last.trim_start_matches(|c: char| !c.is_alphanumeric());
    if let Some(w) = word.strip_suffix('.') {
        let single_initial = w.chars().count() == 1 && w.chars().all(char::is_uppercase);
        if single_initial || ABBREVIATIONS.contains(&w.to_lowercase().as_str()) {
            return true;
        }
    }
    next.chars().find(|c| c.is_alphanumeric()).is_some_and(char::is_lowercase) && next.chars().next().is_some_and(|c| c.is_alphanumeric())
}

impl Document {
    pub fn word_count(&self) -> usize {
        self.chapters
            .iter()
            .flat_map(|c| &c.blocks)
            .map(|b| b.text.split_whitespace().count())
            .sum()
    }
}

pub fn open(path: &Path) -> Result<Document> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled");
    open_titled(path, stem)
}

/// Opens a book whose plain TXT/HTML chapter is named `title` (the library title) instead of
/// the stored file's name, which carries a uniqueness suffix ("My_Fic-18eeb…").
pub fn open_titled(path: &Path, title: &str) -> Result<Document> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let bytes = match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            bail!("its file is no longer in the library folder. Download it again, or delete it from the library")
        }
        r => r.with_context(|| format!("reading {}", path.display()))?,
    };
    match ext.as_str() {
        "epub" => parse_epub(&bytes),
        "html" | "htm" | "xhtml" => Ok(parse_html_document(&String::from_utf8_lossy(&bytes), title)),
        "txt" => Ok(single(title.to_string(), parse_txt(&String::from_utf8_lossy(&bytes)))),
        "md" => Ok(single(title.to_string(), parse_markdown(&String::from_utf8_lossy(&bytes)))),
        _ => bail!("Unsupported format: .{ext}"),
    }
}

fn single(title: String, blocks: Vec<Block>) -> Document {
    Document { title: title.clone(), chapters: vec![Chapter { title, blocks }], ..Default::default() }
}

pub fn parse_epub(bytes: &[u8]) -> Result<Document> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("not a valid EPUB (zip)")?;
    let mut read = |name: &str| -> Result<String> {
        let mut f = zip.by_name(name).with_context(|| format!("EPUB missing {name}"))?;
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        Ok(s)
    };

    let container = read("META-INF/container.xml")?;
    let container = roxmltree::Document::parse(&container)?;
    let opf_path = container
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| anyhow!("EPUB container has no rootfile"))?
        .to_string();
    let base = opf_path.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();

    let opf_text = read(&opf_path)?;
    let opf = roxmltree::Document::parse(&opf_text)?;
    let meta = |tag: &str| {
        opf.descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let tags = opf
        .descendants()
        .filter(|n| n.tag_name().name() == "subject")
        .filter_map(|n| n.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    let summary = parse_html(&meta("description")).into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n");
    let mut doc = Document { title: meta("title"), author: meta("creator"), tags, summary, chapters: vec![] };

    // The table-of-contents page (`properties="nav"`) and `linear="no"` items are not story text.
    let manifest: std::collections::HashMap<&str, &str> = opf
        .descendants()
        .filter(|n| n.tag_name().name() == "item" && !n.attribute("properties").is_some_and(|p| p.split_whitespace().any(|w| w == "nav")))
        .filter_map(|n| Some((n.attribute("id")?, n.attribute("href")?)))
        .collect();
    let spine: Vec<&str> = opf
        .descendants()
        .filter(|n| n.tag_name().name() == "itemref" && n.attribute("linear") != Some("no"))
        .filter_map(|n| n.attribute("idref"))
        .collect();

    for idref in spine {
        let Some(href) = manifest.get(idref) else { continue };
        let name = resolve(&base, &percent_decode(href));
        let Ok(html) = read(&name) else { continue };
        let blocks = parse_html(&html);
        if blocks.is_empty() {
            continue;
        }
        let title = blocks
            .iter()
            .find(|b| b.kind == BlockKind::Heading)
            .map(|b| b.text.clone())
            .unwrap_or_else(|| format!("Section {}", doc.chapters.len() + 1));
        doc.chapters.push(Chapter { title, blocks });
    }
    if doc.chapters.is_empty() {
        bail!("EPUB has no readable text");
    }
    Ok(doc)
}

/// `href` (from the package file in `base`, e.g. "OEBPS/Content/") as a path inside the zip:
/// "../Text/a.xhtml" climbs out of `base`, and a "#fragment" is dropped.
fn resolve(base: &str, href: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for p in href.split('#').next().unwrap_or("").split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An HTML file as a document. AO3's HTML download is split into its chapters (its
/// `#chapters` part, one chapter per heading, preface and end notes left out); any other
/// HTML is one chapter titled `fallback_title`.
pub fn parse_html_document(html: &str, fallback_title: &str) -> Document {
    let doc = Html::parse_document(html);
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let text_of = |s: &str| doc.select(&sel(s)).next().map(|e| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
    let Some(chapters) = doc.select(&sel("#chapters")).next() else {
        return single(fallback_title.to_string(), parse_html(html));
    };
    let title = text_of("#preface h1").filter(|t| !t.is_empty()).unwrap_or_else(|| fallback_title.to_string());
    let author = doc.select(&sel("#preface a[rel=author]")).map(|a| a.text().collect::<String>()).collect::<Vec<_>>().join(", ");

    // Every block of #chapters in order; a heading starts the next chapter.
    let mut b = Builder::default();
    b.walk(*chapters, Style::default(), BlockKind::Para);
    b.flush();
    let mut out: Vec<Chapter> = vec![];
    for block in b.blocks {
        if block.kind == BlockKind::Heading && block.text.to_lowercase().starts_with("chapter") {
            out.push(Chapter { title: block.text.clone(), blocks: vec![block] });
        } else {
            match out.last_mut() {
                Some(c) => c.blocks.push(block),
                None => out.push(Chapter { title: title.clone(), blocks: vec![block] }),
            }
        }
    }
    if out.is_empty() {
        out.push(Chapter { title: title.clone(), blocks: vec![] });
    }
    Document { title, author, chapters: out, ..Default::default() }
}

/// Plain text as paragraphs: blank lines separate them (any line ending); a text with no blank
/// line at all has one paragraph per line, and a hard-wrapped line joins its paragraph.
pub fn parse_txt(text: &str) -> Vec<Block> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.lines().collect();
    let paras: Vec<String> = if lines.iter().any(|l| l.trim().is_empty()) {
        lines.split(|l| l.trim().is_empty()).map(|g| g.join(" ")).collect()
    } else {
        lines.iter().map(|l| l.to_string()).collect()
    };
    paras
        .iter()
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .map(|text| Block { kind: BlockKind::Para, text, styles: vec![] })
        .collect()
}

/// Markdown as blocks: `#` headings, `---` rules, `>` quotes, `*italic*` and `**bold**`; the rest
/// is plain paragraphs (lists, links and code are shown as written).
pub fn parse_markdown(text: &str) -> Vec<Block> {
    let mut out = vec![];
    for p in text.replace("\r\n", "\n").split("\n\n") {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        if p.len() >= 3 && p.chars().all(|c| "-*_ ".contains(c)) && p.chars().any(|c| c != ' ') {
            out.push(Block { kind: BlockKind::Rule, text: String::new(), styles: vec![] });
            continue;
        }
        let (kind, body) = match p.chars().next() {
            Some('#') => (BlockKind::Heading, p.trim_start_matches('#')),
            Some('>') => (BlockKind::Quote, p),
            _ => (BlockKind::Para, p),
        };
        let body: Vec<&str> = body.lines().map(|l| l.trim_start().trim_start_matches('>')).flat_map(str::split_whitespace).collect();
        let body = body.join(" ");
        let (mut text, mut styles) = (String::new(), vec![]);
        let mut rest = body.as_str();
        while let Some(c) = rest.chars().next() {
            let mark = ["**", "__", "*", "_"].into_iter().find(|m| rest.starts_with(m) && rest[m.len()..].find(m).is_some_and(|e| e > 0));
            if let Some(m) = mark {
                let end = rest[m.len()..].find(m).unwrap();
                let start = text.len();
                text.push_str(&rest[m.len()..m.len() + end]);
                styles.push((start..text.len(), Style { bold: m.len() == 2, italic: m.len() == 1 }));
                rest = &rest[m.len() * 2 + end..];
            } else {
                text.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
        out.push(Block { kind, text, styles });
    }
    out
}

/// Lenient HTML/XHTML -> blocks. Keeps paragraphs, headings, quotes, rules, bold, italic.
pub fn parse_html(html: &str) -> Vec<Block> {
    let doc = Html::parse_document(html);
    let mut b = Builder::default();
    b.walk(*doc.root_element(), Style::default(), BlockKind::Para);
    b.flush();
    b.blocks
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    text: String,
    styles: Vec<(Range<usize>, Style)>,
    kind: Option<BlockKind>,
}

impl Builder {
    fn walk(&mut self, node: ego_tree::NodeRef<Node>, style: Style, kind: BlockKind) {
        for child in node.children() {
            match child.value() {
                Node::Text(t) => self.push_text(&t.text, style, kind),
                Node::Element(e) => {
                    let tag = e.name();
                    match tag {
                        "head" | "script" | "style" | "title" | "svg" => {}
                        "br" => self.push_text("\n", style, kind),
                        "td" | "th" => {
                            // Cells of a row share one block, "A | B".
                            if !self.text.is_empty() && !self.text.ends_with('\n') {
                                self.push_text(" | ", style, kind);
                            }
                            self.walk(child, style, kind);
                        }
                        "pre" => {
                            self.flush();
                            let text: String = child.descendants().filter_map(|n| n.value().as_text().map(|t| t.text.to_string())).collect();
                            for (i, line) in text.lines().enumerate() {
                                if i > 0 {
                                    self.push_text("\n", style, kind);
                                }
                                self.push_text(line, style, kind);
                            }
                            self.flush();
                        }
                        "hr" => {
                            self.flush();
                            self.blocks.push(Block { kind: BlockKind::Rule, text: String::new(), styles: vec![] });
                        }
                        _ => {
                            let mut s = style;
                            match tag {
                                "b" | "strong" => s.bold = true,
                                "i" | "em" | "cite" => s.italic = true,
                                _ => {}
                            }
                            let block_kind = match tag {
                                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Some(BlockKind::Heading),
                                "blockquote" => Some(BlockKind::Quote),
                                "p" | "div" | "li" | "section" | "article" | "body" | "dd" | "dt" | "pre"
                                | "tr" | "center" | "figure" | "dl" | "ul" | "ol" | "table" => Some(kind),
                                _ => None,
                            };
                            match block_kind {
                                Some(k) => {
                                    self.flush();
                                    self.walk(child, s, k);
                                    self.flush();
                                }
                                None => self.walk(child, s, kind),
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn push_text(&mut self, t: &str, style: Style, kind: BlockKind) {
        let start = self.text.len();
        let mut chars = t.chars().peekable();
        while let Some(c) = chars.next() {
            // Typographic punctuation: curly quotes and spaced en dashes, decided by the
            // previous character, so apostrophes ("it's") close correctly.
            if matches!(c, '\u{200b}' | '\u{feff}' | '\u{2060}' | '\u{ad}') {
                continue; // invisible: it would only break sentences and highlights
            }
            let next_is_word = chars.peek().is_some_and(|n| !n.is_whitespace());
            let opens = self.text.chars().last().is_none_or(|p| {
                p.is_whitespace() || "([{\u{201C}\u{2018}".contains(p) || ("\u{2013}\u{2014}".contains(p) && next_is_word)
            });
            let c = match c {
                '"' if opens => '\u{201C}',
                '"' => '\u{201D}',
                '\'' if opens => '\u{2018}',
                '\'' => '\u{2019}',
                // A cut-off line ("please -\"") gets an em dash; a spaced aside gets an en dash.
                '-' if self.text.ends_with(' ') && chars.peek().is_some_and(|n| *n == '"' || *n == '\'') => '\u{2014}',
                '-' if self.text.ends_with(' ') && chars.peek().is_none_or(|n| n.is_whitespace()) => '\u{2013}',
                c => c,
            };
            if c == '\n' && t == "\n" {
                // explicit <br>
                if !self.text.is_empty() && !self.text.ends_with('\n') {
                    if self.text.ends_with(' ') {
                        self.text.pop();
                    }
                    self.text.push('\n');
                }
            } else if c.is_whitespace() {
                if !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
                    self.text.push(' ');
                }
            } else {
                self.text.push(c);
            }
        }
        if self.text.len() > start {
            self.kind.get_or_insert(kind);
            if style != Style::default() {
                self.styles.push((start..self.text.len(), style));
            }
        }
    }

    fn flush(&mut self) {
        let trimmed = self.text.trim_end().len();
        self.text.truncate(trimmed);
        if !self.text.is_empty() {
            let len = self.text.len();
            let styles = std::mem::take(&mut self.styles)
                .into_iter()
                .map(|(r, s)| (r.start.min(len)..r.end.min(len), s))
                .filter(|(r, _)| !r.is_empty())
                .collect();
            self.blocks.push(Block {
                kind: self.kind.unwrap_or(BlockKind::Para),
                text: std::mem::take(&mut self.text),
                styles,
            });
        }
        self.text.clear();
        self.styles.clear();
        self.kind = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_chapter_takes_the_given_title() {
        let path = std::env::temp_dir().join(format!("My_Fic-{}.txt", std::process::id()));
        std::fs::write(&path, "One.\n\nTwo.").unwrap();
        let titled = open_titled(&path, "My Fic").map(|d| d.chapters[0].title.clone());
        let plain = open(&path).map(|d| d.chapters[0].title.clone());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(titled.unwrap(), "My Fic");
        assert_eq!(plain.unwrap(), path.file_stem().unwrap().to_str().unwrap());
        let gone = open(&path).unwrap_err().to_string();
        assert!(gone.contains("no longer in the library folder"), "{gone}");
    }

    #[test]
    fn html_blocks_and_styles() {
        let blocks = parse_html(
            "<html><head><title>x</title></head><body><h2>Chapter 1</h2>\
             <p>Hello <i>dear</i>   reader.\n Bye!</p><hr/><blockquote><p>Quoted <b>bold</b></p></blockquote>\
             <div>Line one<br/>line two</div></body></html>",
        );
        let kinds: Vec<_> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            [BlockKind::Heading, BlockKind::Para, BlockKind::Rule, BlockKind::Quote, BlockKind::Para]
        );
        let p = &blocks[1];
        assert_eq!(p.text, "Hello dear reader. Bye!");
        assert_eq!(&p.text[p.styles[0].0.clone()], "dear");
        assert!(p.styles[0].1.italic);
        assert_eq!(p.sentences().iter().map(|r| &p.text[r.clone()]).collect::<Vec<_>>(), ["Hello dear reader.", "Bye!"]);
        assert_eq!(&blocks[3].text[blocks[3].styles[0].0.clone()], "bold");
        assert_eq!(blocks[4].text, "Line one\nline two");

        let q = parse_html("<p>\"Fawkes,\" he said, \"help - please.\" It's 'fine'.</p>");
        assert_eq!(q[0].text, "\u{201C}Fawkes,\u{201D} he said, \u{201C}help \u{2013} please.\u{201D} It\u{2019}s \u{2018}fine\u{2019}.");
        let cut = parse_html("<p>\"help him, please -\"</p>");
        assert_eq!(cut[0].text, "\u{201C}help him, please \u{2014}\u{201D}");
    }

    #[test]
    fn splits_ao3_html_download() {
        let page = r#"<html><head><title>My Fic - Author A - Naruto [Archive of Our Own]</title></head><body>
            <div id="preface"><p class="message">Posted originally on the Archive of Our Own.</p>
              <div class="meta"><h1>My Fic</h1><div class="byline">by <a rel="author" href="/u">Author A</a></div>
              <p>Summary</p><blockquote class="userstuff"><p>Not story text.</p></blockquote></div></div>
            <div id="chapters" class="userstuff">
              <div class="meta group"><h2 class="heading">Chapter 1: Start</h2></div>
              <div class="userstuff"><p>First <em>words</em>.</p><p>More.</p></div>
              <div class="meta group"><h2 class="heading">Chapter 2</h2></div>
              <div class="userstuff"><p>Second chapter.</p></div>
            </div>
            <div id="afterword"><p>End notes, not story text.</p></div>
            </body></html>"#;
        let d = parse_html_document(page, "file name");
        assert_eq!((d.title.as_str(), d.author.as_str()), ("My Fic", "Author A"));
        let titles: Vec<_> = d.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["Chapter 1: Start", "Chapter 2"]);
        let texts: Vec<_> = d.chapters[0].blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, ["Chapter 1: Start", "First words.", "More."]);
        assert!(d.chapters[0].blocks[1].styles[0].1.italic);
        assert_eq!(d.word_count(), 10); // headings count too, as in EPUBs

        // One-shot: no chapter headings, one chapter named after the work.
        let one = parse_html_document(r#"<html><body><div id="preface"><h1>Short</h1></div>
            <div id="chapters" class="userstuff"><p>Only text.</p></div></body></html>"#, "x");
        assert_eq!(one.chapters.len(), 1);
        assert_eq!((one.chapters[0].title.as_str(), one.chapters[0].blocks[0].text.as_str()), ("Short", "Only text."));

        // Plain HTML keeps the old behavior.
        let plain = parse_html_document("<html><body><p>Hi.</p></body></html>", "notes");
        assert_eq!((plain.title.as_str(), plain.chapters.len()), ("notes", 1));
    }

    #[test]
    fn abbreviations_and_dialogue_tags_stay_in_their_sentence() {
        let sentences = |t: &str| {
            let b = Block { kind: BlockKind::Para, text: t.into(), styles: vec![] };
            b.sentences().iter().map(|r| b.text[r.clone()].to_string()).collect::<Vec<_>>()
        };
        assert_eq!(
            sentences("Mr. Smith met Dr. Jones at 3.14 p.m. on Jan. 5th. \u{201C}Really?\u{201D} she asked. He said \u{201C}Yes.\u{201D} Then left..."),
            ["Mr. Smith met Dr. Jones at 3.14 p.m. on Jan. 5th.", "\u{201C}Really?\u{201D} she asked.", "He said \u{201C}Yes.\u{201D}", "Then left..."]
        );
        assert_eq!(sentences("J. K. Rowling wrote it. Prof. McGonagall agreed."), ["J. K. Rowling wrote it.", "Prof. McGonagall agreed."]);
        assert_eq!(sentences("One. Two! Three?"), ["One.", "Two!", "Three?"]);
        assert_eq!(sentences("I like it. \u{201C}Go!\u{201D} \u{201C}No.\u{201D}"), ["I like it.", "\u{201C}Go!\u{201D}", "\u{201C}No.\u{201D}"]);
    }

    #[test]
    fn text_and_markdown() {
        let texts = |b: Vec<Block>| b.into_iter().map(|b| b.text).collect::<Vec<_>>();
        assert_eq!(texts(parse_txt("One.\r\n\r\nTwo\r\nwrapped.\r\n\r\n\r\nThree.")), ["One.", "Two wrapped.", "Three."]);
        assert_eq!(texts(parse_txt("A.\nB.\nC.\n")), ["A.", "B.", "C."], "no blank line: a paragraph per line");
        assert!(parse_txt("").is_empty());
        let md = parse_markdown("# Title\n\nBody *it* and **bold** text.\n\n---\n\n> quoted");
        let kinds: Vec<_> = md.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [BlockKind::Heading, BlockKind::Para, BlockKind::Rule, BlockKind::Quote]);
        assert_eq!(md[0].text, "Title");
        assert_eq!(md[1].text, "Body it and bold text.");
        assert_eq!((&md[1].text[md[1].styles[0].0.clone()], md[1].styles[0].1.italic), ("it", true));
        assert_eq!((&md[1].text[md[1].styles[1].0.clone()], md[1].styles[1].1.bold), ("bold", true));
    }

    #[test]
    fn html_odds_and_ends() {
        let t = parse_html("<table><tr><td>A</td><td>B</td></tr><tr><td>C</td><td>D</td></tr></table>");
        assert_eq!(t.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["A | B", "C | D"]);
        let pre = parse_html("<pre>roses are red\nviolets are blue</pre>");
        assert_eq!(pre[0].text, "roses are red\nviolets are blue");
        let zw = parse_html("<p>Hi.\u{200b} There.</p>");
        assert_eq!(zw[0].text, "Hi. There.");
        let nested = parse_html("<p>\"'Hello,' she said.\"</p>");
        assert_eq!(nested[0].text, "\u{201C}\u{2018}Hello,\u{2019} she said.\u{201D}");
    }

    #[test]
    fn epub_paths_and_navigation_pages() {
        assert_eq!(resolve("OEBPS/Content/", "../Text/a.xhtml"), "OEBPS/Text/a.xhtml");
        assert_eq!(resolve("", "ch1.xhtml#start"), "ch1.xhtml");
        assert_eq!(resolve("OEBPS/", "./a/b.xhtml"), "OEBPS/a/b.xhtml");
    }

    #[test]
    fn epub_reads_relative_paths_and_skips_contents_page() {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default();
        let mut put = |name: &str, body: &str| {
            zip.start_file(name, o).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        put("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="OEBPS/Content/book.opf"/></rootfiles></container>"#);
        put("OEBPS/Content/book.opf", r#"<package><metadata><title>T</title></metadata><manifest>
            <item id="a" href="../Text/a.xhtml"/><item id="n" href="../Text/nav.xhtml" properties="nav"/><item id="b" href="../Text/b.xhtml"/><item id="c" href="../Text/c.xhtml"/></manifest>
            <spine><itemref idref="a"/><itemref idref="n"/><itemref idref="b"/><itemref idref="c" linear="no"/></spine></package>"#);
        put("OEBPS/Text/a.xhtml", "<html><body><h1>One</h1><p>Hello.</p></body></html>");
        put("OEBPS/Text/nav.xhtml", "<html><body><nav><ol><li>One</li><li>Two</li></ol></nav></body></html>");
        put("OEBPS/Text/b.xhtml", "<html><body><h1>Two</h1><p>World.</p></body></html>");
        put("OEBPS/Text/c.xhtml", "<html><body><p>Not in reading order.</p></body></html>");
        let bytes = zip.finish().unwrap().into_inner();
        let d = parse_epub(&bytes).unwrap();
        assert_eq!(d.chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
    }

    #[test]
    fn decodes_hrefs() {
        assert_eq!(percent_decode("a%20b.xhtml"), "a b.xhtml");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
