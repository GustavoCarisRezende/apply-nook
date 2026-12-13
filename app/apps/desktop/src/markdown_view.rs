//! Lines of formatted text for the interface (`Markdown` global).

use apply_nook_core::markdown::{self, BlockKind, Span};
use slint::{Color, ComponentHandle, ModelRc, StyledText, VecModel};
use std::rc::Rc;

use crate::{AppWindow, Markdown, MdBlock};

pub fn bind(app: &AppWindow) {
    app.global::<Markdown>().on_blocks(|source| ModelRc::from(Rc::new(VecModel::from(blocks(&source)))));
    app.global::<Markdown>()
        .on_highlighted(|source, color| ModelRc::from(Rc::new(VecModel::from(highlighted(&source, color)))));
}

/// Markdown of one plain line in which each "[placeholder]" stands out; nothing else in the
/// line is read as markup.
fn highlight_line(line: &str, color: Color) -> String {
    let plain = |text: &str| markdown::escaped(&[Span { text: text.to_owned(), bold: false, italic: false }]);
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(len) = rest[open..].find(']') else { break };
        out.push_str(&plain(&rest[..open]));
        out.push_str(&format!(
            "**<font color=\"#{:02x}{:02x}{:02x}\">{}</font>**",
            color.red(),
            color.green(),
            color.blue(),
            plain(&rest[open..open + len + 1])
        ));
        rest = &rest[open + len + 1..];
    }
    out.push_str(&plain(rest));
    out
}

fn highlighted(source: &str, color: Color) -> Vec<MdBlock> {
    let mut out = Vec::new();
    let mut gap = false;
    for line in source.lines() {
        if line.trim().is_empty() {
            gap = true;
            continue;
        }
        let text = StyledText::from_markdown(&highlight_line(line, color)).unwrap_or_else(|_| StyledText::from_plain_text(line));
        out.push(MdBlock { marker: "".into(), gap, text });
        gap = false;
    }
    out
}

fn blocks(source: &str) -> Vec<MdBlock> {
    markdown::blocks(source)
        .into_iter()
        .map(|b| {
            let marker = match b.kind {
                BlockKind::Bullet => "•".to_owned(),
                BlockKind::Numbered(n) => format!("{n}."),
                BlockKind::Paragraph | BlockKind::Heading => String::new(),
            };
            let spans: Vec<Span> = b
                .spans
                .iter()
                .cloned()
                .map(|s| Span { bold: s.bold || b.kind == BlockKind::Heading, ..s })
                .collect();
            let text = StyledText::from_markdown(&markdown::escaped(&spans))
                .unwrap_or_else(|_| StyledText::from_plain_text(&b.text()));
            MdBlock { marker: marker.into(), gap: b.gap_before, text }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_stand_out_and_the_rest_stays_literal() {
        let color = Color::from_rgb_u8(0xa9, 0xc2, 0xff);
        for line in ["[cole a vaga aqui]", "Vaga de [cargo] na [empresa]. Use *só* fatos_1 (2 < 3).", "- sem lacuna", "[aberto"] {
            let md = highlight_line(line, color);
            assert!(StyledText::from_markdown(&md).is_ok(), "{md}");
            assert_eq!(md.matches("<font").count(), line.matches(']').count(), "{md}");
        }
    }
}
