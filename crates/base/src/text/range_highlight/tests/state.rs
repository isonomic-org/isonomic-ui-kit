use super::*;

impl LeafNode<'_> {
    pub(super) fn text(&self) -> String {
        match self {
            Self::Paragraph(paragraph) => paragraph
                .children
                .iter()
                .map(|child| child.text.as_ref())
                .collect(),
            Self::Code(code_block) => code_block.code().to_string(),
        }
    }

    /// Selects `range` of its text, as painting a selection does.
    ///
    /// A paragraph paints the run of text before each inline image in
    /// that image's state and the rest in its own, so each state gets its
    /// run and the part of `range` inside it.
    pub(super) fn select(&self, range: Option<Range<usize>>) {
        match self {
            Self::Paragraph(paragraph) => {
                let text = self.text();
                let select_run = |state: &std::sync::Mutex<_>, run: Range<usize>| {
                    let mut state: std::sync::MutexGuard<'_, crate::text::inline::InlineState> =
                        state.lock().unwrap();
                    state.set_text(text[run.clone()].to_string().into());
                    state.selection = range
                        .as_ref()
                        .map(|range| range.start.max(run.start)..range.end.min(run.end))
                        .filter(|selected| selected.start < selected.end)
                        .map(|selected| {
                            (selected.start - run.start..selected.end - run.start).into()
                        });
                };
                let (mut run_start, mut offset) = (0, 0);
                for child in &paragraph.children {
                    assert!(child.custom.is_none(), "inline objects select on their own");
                    if child.image.is_some() {
                        select_run(&child.state, run_start..offset);
                        run_start = offset;
                    }
                    offset += child.text.len();
                }
                select_run(&paragraph.state, run_start..offset);
            }
            Self::Code(code_block) => match range {
                Some(range) => code_block.set_selection(range),
                None => code_block.clear_selection(),
            },
        }
    }
}
