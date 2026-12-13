//! Lines of formatted text for the interface (`Markdown` global).

use apply_nook_core::markdown::{self, BlockKind, Span};
use slint::{ComponentHandle, ModelRc, StyledText, VecModel};
use std::rc::Rc;

use crate::{AppWindow, Markdown, MdBlock};

pub fn bind(app: &AppWindow) {
    app.global::<Markdown>().on_blocks(|source| ModelRc::from(Rc::new(VecModel::from(blocks(&source)))));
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
