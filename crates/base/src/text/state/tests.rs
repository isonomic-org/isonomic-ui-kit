use super::*;
use crate::text::{
    MarkdownNode,
    node::{BlockNode, Span},
};
use gpui::{Entity, TestAppContext};

/// A view reading a text view state, inside a view notified on every
/// frame, counting its renders.
#[cfg(feature = "gpui-fast")]
mod parse_ack {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, TestAppContext,
        Window, div,
    };

    use super::super::TextViewState;

    struct Reader {
        state: Entity<TextViewState>,
        renders: Rc<Cell<usize>>,
    }

    impl Render for Reader {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().child(self.state.read(cx).text.clone())
        }
    }

    struct Holder {
        reader: Entity<Reader>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(self.reader.clone())
        }
    }

    /// The background parser acknowledging a text parsed as it was set
    /// commits nothing, and leaves the state alone: a view that read it,
    /// in a view notified for something else, is not built again.
    #[gpui::test]
    fn acknowledging_a_parse_leaves_its_readers_retained(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let renders = Rc::new(Cell::new(0));
        let (holder, cx) = cx.add_window_view(|_, cx| Holder {
            reader: cx.new(|cx| Reader {
                state: cx.new(|cx| TextViewState::markdown("Some **text**.", cx)),
                renders: renders.clone(),
            }),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let before = renders.get();
        cx.run_until_parked();
        holder.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(renders.get(), before, "the reader rendered again");
    }
}

mod stream_fade;

/// Push `chunk` and parse it the way the background parser would, without
/// running the parser, returning the update it would send.
fn push_and_parse(
    state: &Entity<TextViewState>,
    chunk: &str,
    cx: &mut TestAppContext,
) -> ParsedUpdate {
    let (revision, baseline) = state.update(cx, |state, cx| {
        state.push_str(chunk, cx);
        (state.revision, state.parsed_content.clone())
    });
    let options = UpdateOptions {
        revision,
        pending_text: chunk.to_string(),
        append: true,
        mode: ParseMode::Compatible,
        markdown_extensions: Arc::default(),
    };
    ParsedUpdate {
        revision,
        full_parse: false,
        selection_compatible: true,
        baseline_ack: false,
        result: parse_content(TextViewFormat::Markdown, baseline, &options),
    }
}

fn parsed_blocks(
    state: &Entity<TextViewState>,
    cx: &mut TestAppContext,
) -> Vec<(String, Option<Span>)> {
    state.read_with(cx, |state, _| {
        state
            .parsed_content
            .document
            .blocks
            .iter()
            .map(|block| (block.text(), block.span()))
            .collect()
    })
}

mod range_highlights;

mod reveal_range;

mod editing;
mod selection;
