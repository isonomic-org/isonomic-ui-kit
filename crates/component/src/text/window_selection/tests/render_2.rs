use super::*;

impl PlainSelectableText {
    pub(super) fn new(selection: TextSelectionHandle, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            selection,
            styled_text: StyledText::new(text.clone()),
            text,
            document_order: 0,
        }
    }

    pub(super) fn document_order(mut self, document_order: u64) -> Self {
        self.document_order = document_order;
        self
    }
}

impl MixedAdapterView {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            plain_selection: TextSelectionHandle::new("", cx),
            text_view: cx.new(|cx| TextViewState::markdown("TextView adapter", cx)),
        }
    }
}

impl CrossRendererVirtualView {
    pub(super) fn new(format: crate::text::SelectionFormat, cx: &mut Context<Self>) -> Self {
        let source = (0..20)
            .map(|ix| format!("**Paragraph{ix}**"))
            .collect::<Vec<_>>()
            .join("\n\n");
        Self {
            top_selection: TextSelectionHandle::new("", cx),
            bottom_selection: TextSelectionHandle::new("", cx),
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
            format,
        }
    }
}

#[gpui::test]
fn plain_to_virtual_tail_exports_unpainted_plain_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Plain,
        CrossRendererVirtualScenario::PlainToVirtualTail,
        cx,
    );
}

#[gpui::test]
fn plain_to_virtual_tail_exports_unpainted_source_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Source,
        CrossRendererVirtualScenario::PlainToVirtualTail,
        cx,
    );
}

#[gpui::test]
fn virtual_head_to_plain_exports_unpainted_plain_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Plain,
        CrossRendererVirtualScenario::VirtualHeadToPlain,
        cx,
    );
}

#[gpui::test]
fn virtual_head_to_plain_exports_unpainted_source_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Source,
        CrossRendererVirtualScenario::VirtualHeadToPlain,
        cx,
    );
}

#[gpui::test]
fn middle_virtual_renderer_exports_all_plain_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Plain,
        CrossRendererVirtualScenario::VirtualInMiddle,
        cx,
    );
}

#[gpui::test]
fn middle_virtual_renderer_exports_all_source_blocks(cx: &mut TestAppContext) {
    assert_cross_renderer_virtual_export(
        crate::text::SelectionFormat::Source,
        CrossRendererVirtualScenario::VirtualInMiddle,
        cx,
    );
}

impl BaseOwnedTextViewSelection {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            text_view: cx.new(|cx| TextViewState::markdown("Single authority", cx)),
        }
    }
}

impl ChatTestView {
    pub(super) fn new(second_selectable: bool, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            first: cx.new(|cx| TextViewState::markdown("Hello world", cx)),
            second: cx.new(|cx| TextViewState::markdown("Second message", cx)),
            second_selectable,
            top_offset: px(10.),
            mid_gap: px(0.),
            first_style: crate::text::TextViewStyle::default(),
        }
    }
}

#[gpui::test]
fn base_plain_selection_and_text_view_share_one_cross_renderer_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(MixedAdapterView::new);
        Root::new(content, window, cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    cx.simulate_mouse_down(
        point(px(1.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(300.), px(70.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(300.), px(70.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let selected = cx.update(|window, cx| TextSelection::selected_text(window, cx));
    assert_eq!(selected.trim(), "Plain adapter\nTextView adapter");
}

#[gpui::test]
fn source_format_maps_offsets_per_rendered_run(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| InlineImageSourceTestView {
            text_view: cx.new(|cx| {
                TextViewState::markdown(
                    "Build **status** ![img](https://example.com/i.svg) after text",
                    cx,
                )
            }),
        });
        Root::new(view, window, cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    drag(cx, point(px(0.), px(11.)), point(px(600.), px(80.)));

    let text = window_selected_text(cx);
    assert_eq!(
        text.trim(),
        "Build **status** ![img](https://example.com/i.svg) after text"
    );
}

impl ModalScopeTestView {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            base: cx.new(|cx| TextViewState::markdown("Hello world", cx)),
        }
    }
}

#[gpui::test]
fn drag_inside_drawer_still_selects_its_text(cx: &mut TestAppContext) {
    let (_, cx) = setup_modal(cx);
    let drawer_state = open_drawer_with_text(cx, "Drawer text");

    let bounds = drawer_state.read_with(cx, |state, _| state.bounds());
    drag(
        cx,
        point(bounds.origin.x + px(1.), bounds.center().y),
        point(bounds.right() + px(80.), bounds.center().y),
    );

    let text = window_selected_text(cx);
    assert!(
        text.contains("Drawer text"),
        "drawer text was not selectable: {text:?}"
    );
}

/// The same guard for a Drawer.
#[gpui::test]
fn selection_behind_active_drawer_is_excluded(cx: &mut TestAppContext) {
    let (view, cx) = setup_modal(cx);
    let drawer_state = open_drawer_with_text(cx, "Drawer text");

    let from = drawer_state.read_with(cx, |s, _| s.bounds().center());
    let to = view.read_with(cx, |v, cx| {
        let b = v.base.read(cx).bounds();
        point(b.origin.x + px(4.), b.center().y)
    });
    drag(cx, from, to);

    let behind = view.read_with(cx, |v, cx| v.base.read(cx).selected_text());
    assert!(
        behind.trim().is_empty(),
        "view behind the drawer overlay was selected: {behind:?}"
    );
}
