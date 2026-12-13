//! The small Markdown subset used by job descriptions and profile texts.
//!
//! Every line stands on its own, so pasted plain text keeps its line breaks. A line is a
//! list item **only** when it starts with `- ` (numbered: `1. `): nothing else, `* `
//! included, ever turns a line into a bullet. `#` headings are shown in bold; `**bold**`, `*italic*` and links
//! are read inside a line.
//!
//! Three uses: [`blocks`] to draw the text on screen, [`unformatted`] to hand it to the
//! comparator and to the PDF without markup, and [`fingerprint`] to tell a change of words
//! from a change of formatting.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    Bullet,
    Numbered(u32),
}

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

/// One visible line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
    /// A blank line came before it.
    pub gap_before: bool,
}

impl Block {
    /// The words, without any markup.
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

struct Line<'a> {
    kind: BlockKind,
    /// The marker as written ("- ", "## ", "3. "), with its indentation.
    marker: &'a str,
    content: &'a str,
}

/// Splits a line into its block marker and content. `None` for lines that draw nothing
/// (blank, horizontal rule, code fence).
fn split_line(raw: &str) -> Option<Line<'_>> {
    let line = raw.trim_end();
    let body = line.trim_start();
    if body.is_empty() || body.starts_with("```") || body.starts_with("~~~") {
        return None;
    }
    let bare: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    if bare.len() >= 3 && (bare.chars().all(|c| c == '-') || bare.chars().all(|c| c == '*') || bare.chars().all(|c| c == '_')) {
        return None;
    }
    let indent = line.len() - body.len();
    let (kind, len) = marker_of(body);
    Some(Line { kind, marker: &line[..indent + len], content: &line[indent + len..] })
}

fn marker_of(body: &str) -> (BlockKind, usize) {
    if body.starts_with("- ") {
        return (BlockKind::Bullet, 2);
    }
    let hashes = body.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && body[hashes..].starts_with(' ') {
        return (BlockKind::Heading, hashes + 1);
    }
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits) && (body[digits..].starts_with(". ") || body[digits..].starts_with(") ")) {
        if let Ok(n) = body[..digits].parse() {
            return (BlockKind::Numbered(n), digits + 2);
        }
    }
    (BlockKind::Paragraph, 0)
}

/// Bold, italic and links of one line.
fn spans(content: &str) -> Vec<Span> {
    // A leading word keeps the parser from reading the line as a block of its own.
    let source = format!("x {content}");
    let mut out: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (0u32, 0u32);
    let mut link: Option<(String, usize)> = None;
    let push = |out: &mut Vec<Span>, text: &str, bold: bool, italic: bool| {
        if text.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(last) if last.bold == bold && last.italic == italic => last.text.push_str(text),
            _ => out.push(Span { text: text.to_owned(), bold, italic }),
        }
    };
    for event in Parser::new_ext(&source, Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) | Event::Start(Tag::Image { dest_url, .. }) => {
                let written: usize = out.iter().map(|s| s.text.len()).sum();
                link = Some((dest_url.to_string(), written));
            }
            Event::End(TagEnd::Link) | Event::End(TagEnd::Image) => {
                // The address is shown as text next to its label; nothing is opened.
                if let Some((url, start)) = link.take() {
                    let all: String = out.iter().map(|s| s.text.as_str()).collect();
                    let label = all.get(start..).unwrap_or_default();
                    let bare = url.trim_start_matches("mailto:");
                    if !bare.is_empty() && label != bare && label != url {
                        push(&mut out, &format!(" ({url})"), bold > 0, italic > 0);
                    }
                }
            }
            Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                push(&mut out, &t, bold > 0, italic > 0)
            }
            Event::SoftBreak | Event::HardBreak => push(&mut out, " ", bold > 0, italic > 0),
            _ => {}
        }
    }
    if let Some(first) = out.first_mut() {
        first.text = first.text.strip_prefix('x').unwrap_or(&first.text).trim_start().to_owned();
    }
    out.retain(|s| !s.text.is_empty());
    out
}

/// The text as lines to draw.
pub fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut gap = false;
    for raw in text.lines() {
        match split_line(raw) {
            Some(line) => {
                out.push(Block { kind: line.kind, spans: spans(line.content), gap_before: gap && !out.is_empty() });
                gap = false;
            }
            None => gap = true,
        }
    }
    out
}

/// The same lines without bold, italic, links or `#`. List and number markers stay, so a
/// text that was already plain comes back unchanged.
pub fn unformatted(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        match split_line(raw) {
            Some(line) => {
                let words: String = spans(line.content).iter().map(|s| s.text.as_str()).collect();
                let marker = if line.kind == BlockKind::Heading { "" } else { line.marker };
                out.push(format!("{marker}{words}"));
            }
            None => out.push(String::new()),
        }
    }
    out.join("\n")
}

/// True when the text already uses a title or bold, that is, someone formatted it. Plain
/// pasted postings often have "- " lists, so lists alone do not count. Short texts have
/// nothing to organize and count as formatted.
pub fn is_formatted(text: &str) -> bool {
    let blocks = blocks(text);
    blocks.len() < 4 || blocks.iter().any(|b| b.kind == BlockKind::Heading || b.spans.iter().any(|s| s.bold))
}

/// The words only, in order: equal for two texts that differ just in formatting.
pub fn fingerprint(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for block in blocks(text) {
        let line = block.text();
        // Markers pasted from a posting are not words.
        let line = line.trim_start_matches(['•', '·', '‣', '◦', '*', ' ']);
        words.extend(line.split_whitespace().map(str::to_owned));
    }
    words.join(" ")
}

/// One activity line of an experience: whether it is a list item, and its words.
pub fn activity_line(line: &str) -> (bool, String) {
    match split_line(line) {
        Some(l) => {
            let words: String = spans(l.content).iter().map(|s| s.text.as_str()).collect();
            match l.kind {
                BlockKind::Bullet => (true, words),
                BlockKind::Heading => (false, words),
                _ => (false, format!("{}{words}", l.marker.trim_start())),
            }
        }
        None => (false, String::new()),
    }
}

/// Markdown that renders exactly these spans, with every other character taken literally.
pub fn escaped(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        let trimmed = span.text.trim();
        let lead = span.text.len() - span.text.trim_start().len();
        let tail = span.text.len() - span.text.trim_end().len();
        let mark = match (span.bold, span.italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        if trimmed.is_empty() {
            out.push_str(&span.text);
            continue;
        }
        out.push_str(&span.text[..lead]);
        out.push_str(mark);
        for c in trimmed.chars() {
            if c.is_ascii_punctuation() {
                out.push('\\');
            }
            out.push(c);
        }
        out.push_str(mark);
        out.push_str(&span.text[span.text.len() - tail..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<BlockKind> {
        blocks(text).iter().map(|b| b.kind).collect()
    }

    #[test]
    fn only_marked_lines_are_list_items() {
        use BlockKind::*;
        assert_eq!(
            kinds("Liderei a migração\n- Criei testes\nSem marcador\n* outro\n1. primeiro\n• ponto"),
            vec![Paragraph, Bullet, Paragraph, Paragraph, Numbered(1), Paragraph]
        );
        assert_eq!(activity_line("Fiz APIs"), (false, "Fiz APIs".to_string()));
        assert_eq!(activity_line("- Fiz **APIs**"), (true, "Fiz APIs".to_string()));
        assert_eq!(activity_line("-sem espaço"), (false, "-sem espaço".to_string()));
    }

    #[test]
    fn inline_styles_and_literal_text() {
        let b = &blocks("Time de **pagamentos** e *front-end*")[0];
        assert_eq!(b.text(), "Time de pagamentos e front-end");
        assert!(b.spans.iter().any(|s| s.bold && s.text == "pagamentos"));
        assert!(b.spans.iter().any(|s| s.italic && s.text == "front-end"));
        for literal in ["C# e .NET", "snake_case_name", "A* e C*", "5 * 3 = 15", "x < y > z", "#hashtag"] {
            assert_eq!(blocks(literal)[0].text(), literal);
        }
    }

    #[test]
    fn plain_text_is_left_as_it_is() {
        let plain = "Requisitos\n- Java\n- SQL\n\nDiferenciais\n1. Kafka";
        assert_eq!(unformatted(plain), plain);
        assert_eq!(unformatted("## Requisitos\n- **Java**"), "Requisitos\n- Java");
    }

    #[test]
    fn formatting_does_not_change_the_fingerprint() {
        let plain = "Requisitos\n• Java e SQL\n\nDiferenciais\nKafka";
        let marked = "**Requisitos**\n- Java e *SQL*\n## Diferenciais\n\n- Kafka";
        assert_eq!(fingerprint(plain), fingerprint(marked));
        assert_ne!(fingerprint(plain), fingerprint("Requisitos\n- Java e NoSQL\nDiferenciais\nKafka"));
    }

    #[test]
    fn escaped_markdown_draws_the_same_words() {
        let block = &blocks("Use **C# (.NET)** e a_b [x](http://y.z) <br>")[0];
        let again = &spans(&escaped(&block.spans));
        assert_eq!(again.iter().map(|s| s.text.as_str()).collect::<String>(), block.text());
    }
}
