use super::*;

#[gpui::test]
fn text_view_follows_the_text_color_of_its_container(cx: &mut TestAppContext) {
    struct Root {
        inherited: Entity<TextViewState>,
        explicit: Entity<TextViewState>,
        surface_text: gpui::Hsla,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.))
                .text_color(crate::ColorTokens::light().foreground)
                .child(
                    div()
                        .text_color(self.surface_text)
                        .child(TextView::new(&self.inherited))
                        .child(TextView::new(&self.explicit).style(TextViewStyle::default())),
                )
        }
    }

    let colors = crate::ColorTokens::light();
    cx.update(|cx| {
        crate::init(cx);
        super::super::TextViewDefaults::new()
            .with_style(TextViewStyle::default())
            .with_inherit_text_color(true)
            .install(cx);
    });
    let (root, cx) = cx.add_window_view(|_, cx| Root {
        inherited: cx.new(|cx| TextViewState::markdown("[link](https://a.b) `code`", cx)),
        explicit: cx.new(|cx| TextViewState::markdown("text", cx)),
        surface_text: colors.primary_foreground,
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });

    root.read_with(cx, |root, cx| {
        let inherited = &root.inherited.read(cx).text_view_style;
        assert_eq!(inherited.foreground(), colors.primary_foreground);
        assert_eq!(inherited.link(), colors.primary_foreground);
        assert!(inherited.is_dark());

        let explicit = &root.explicit.read(cx).text_view_style;
        assert_eq!(explicit.foreground(), colors.foreground);
        assert_eq!(explicit.link(), TextViewStyle::default().link());
    });
}

impl TextViewPlugin for DummyTextViewPlugin {
    fn setup(self, mut text_view: TextView) -> TextView {
        text_view.selectable = true;
        text_view
    }
}

#[gpui::test]
fn stateless_markdown_with_rebuilt_parser_settles(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let renders = Arc::new(AtomicUsize::new(0));
    let (_, cx) = cx.add_window_view({
        let renders = renders.clone();
        move |_, _| StatelessMarkdownRoot { renders }
    });
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let renders_after_redraw = renders.load(Ordering::Relaxed);
    cx.run_until_parked();
    assert_eq!(
        renders.load(Ordering::Relaxed),
        renders_after_redraw,
        "an unchanged TextView must not schedule another render after its parser is rebuilt",
    );
}

#[gpui::test]
fn list_and_blockquote_view_refinements_keep_unspecified_style_properties(cx: &mut TestAppContext) {
    use super::super::{TextViewDefaults, TextViewStyle};
    struct StyledBlocks(Entity<TextViewState>);
    impl Render for StyledBlocks {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TextView::new(&self.0)
                .list_style(StyleRefinement::default().text_color(gpui::blue()))
                .blockquote_style(StyleRefinement::default().border_color(gpui::blue()))
                .into_any_element()
        }
    }
    cx.update(crate::init);
    cx.update(|cx| {
        cx.set_global(
            TextViewDefaults::default().with_style(
                TextViewStyle::default()
                    .with_list_style(StyleRefinement::default().font_weight(gpui::FontWeight::BOLD))
                    .with_blockquote_style(StyleRefinement::default().border_l_4()),
            ),
        )
    });
    let (root, cx) = cx.add_window_view(|_, cx| {
        StyledBlocks(cx.new(|cx| TextViewState::markdown("- item\n\n> quote", cx)))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    root.read_with(cx, |root, cx| {
        let style = &root.0.read(cx).text_view_style;
        let marker = style.list_style();
        assert_eq!(marker.text.color, Some(gpui::blue()));
        assert_eq!(marker.text.font_weight, Some(gpui::FontWeight::BOLD));
        let quote = style.blockquote_style();
        assert_eq!(quote.border_color, Some(gpui::blue()));
        assert_eq!(quote.border_widths.left, Some(px(4.).into()));
    });
}

#[gpui::test]
fn heading_view_refinement_keeps_each_level_s_own_style(cx: &mut TestAppContext) {
    use super::super::{TextViewDefaults, TextViewStyle};
    struct StyledHeadings(Entity<TextViewState>);
    impl Render for StyledHeadings {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TextView::new(&self.0)
                .heading_style(StyleRefinement::default().font_family("Headings"))
                .into_any_element()
        }
    }
    cx.update(crate::init);
    cx.update(|cx| {
        cx.set_global(
            TextViewDefaults::default().with_style(TextViewStyle::default().with_heading(
                |level| StyleRefinement::default().text_size(px(40. - level as f32)),
            )),
        )
    });
    let (root, cx) = cx.add_window_view(|_, cx| {
        StyledHeadings(cx.new(|cx| TextViewState::markdown("# One\n\n## Two\n\ntext", cx)))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    root.read_with(cx, |root, cx| {
        let style = &root.0.read(cx).text_view_style;
        for level in 1..=6 {
            let heading = style.heading(level);
            assert_eq!(heading.text.font_family.as_deref(), Some("Headings"));
            assert_eq!(heading.text.font_size, Some(px(40. - level as f32).into()));
        }
    });
}

#[gpui::test]
fn code_block_view_refinement_keeps_the_resolved_block_style(cx: &mut TestAppContext) {
    use super::super::{TextViewDefaults, TextViewStyle};
    struct StyledCode(Entity<TextViewState>);
    impl Render for StyledCode {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TextView::new(&self.0)
                .code_block_style(StyleRefinement::default().font_family("Code"))
                .into_any_element()
        }
    }
    cx.update(crate::init);
    cx.update(|cx| {
        cx.set_global(
            TextViewDefaults::default().with_style(
                TextViewStyle::default()
                    .with_code_block(StyleRefinement::default().bg(gpui::blue()).p(px(9.))),
            ),
        )
    });
    let (root, cx) = cx.add_window_view(|_, cx| {
        StyledCode(cx.new(|cx| TextViewState::markdown("```\nlet a = 1;\n```", cx)))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    root.read_with(cx, |root, cx| {
        let block = root.0.read(cx).text_view_style.code_block().clone();
        assert_eq!(block.text.font_family.as_deref(), Some("Code"));
        assert_eq!(block.background, Some(gpui::blue().into()));
        assert_eq!(block.padding.top, Some(px(9.).into()));
    });
}

impl TextViewTestRoot {
    pub(super) fn new(text: &str, cx: &mut Context<Self>) -> Self {
        let text = text.to_string();
        let text_view = cx.new(|cx| TextViewState::markdown(&text, cx));
        Self { text_view }
    }
}

impl InlineImageTextViewTestRoot {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let text_view = cx.new(|cx| {
            TextViewState::markdown(
                "Build Status ![inline image](https://example.com/image.svg) after",
                cx,
            )
        });
        Self { text_view }
    }
}

#[gpui::test]
fn task_checkboxes_without_a_handler_are_not_interactive(cx: &mut TestAppContext) {
    let container_clicks = click_task_list(None, cx);

    assert_eq!(
        container_clicks,
        TASK_LABELS.len() + 1,
        "every click, including those on a checkbox, reaches the container"
    );
}

#[test]
fn plugin_accepts_text_view_plugins_beyond_markdown() {
    let view = TextView::markdown("plugin-test", "").plugin(DummyTextViewPlugin);

    assert!(view.selectable);
}

#[gpui::test]
fn clipped_markdown_link_does_not_open(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| {
        TextViewTestRoot::new("visible\n\n[hidden](https://example.com)", cx)
    });
    let cx: &mut VisualTestContext = cx;

    cx.simulate_click(point(px(10.), px(34.)), Modifiers::default());

    assert_eq!(cx.opened_url(), None);
}

impl MaxLinesTestRoot {
    pub(super) fn new(text: &str, max_lines: usize, cx: &mut Context<Self>) -> Self {
        let text_view = cx.new(|cx| TextViewState::markdown(text, cx));
        Self {
            text_view,
            max_lines,
        }
    }
}

#[test]
fn the_clip_only_moves_for_a_straddling_glyph_line() {
    use super::super::line_safe_clip_bottom;
    use crate::text::state::LineSpan;

    let spans = [
        // Lines end at 20 / 40 / 60.
        LineSpan {
            top: px(0.),
            bottom: px(60.),
            line_height: px(20.),
        },
        // A second block after an 8px gap; lines end at 88 / 108 / 128.
        LineSpan {
            top: px(68.),
            bottom: px(128.),
            line_height: px(20.),
        },
    ];

    // Content continues well past the box in every case but the last.
    let below = px(400.);

    // A box ending inside the line 88..108 leaves that line out whole.
    assert_eq!(
        line_safe_clip_bottom(&spans, px(100.), below),
        Some(px(88.))
    );

    // A box ending on a line boundary has nothing to pull the clip up for.
    assert_eq!(line_safe_clip_bottom(&spans, px(88.), below), None);

    // A strip below the last line shorter than a line — the border and
    // padding a block leads with — is not worth showing.
    assert_eq!(line_safe_clip_bottom(&spans, px(64.), below), Some(px(60.)));

    // One taller than a line is: whatever crosses the edge keeps the part
    // that fits rather than leaving the box half empty.
    let one_block = [LineSpan {
        top: px(0.),
        bottom: px(60.),
        line_height: px(20.),
    }];
    assert_eq!(line_safe_clip_bottom(&one_block, px(200.), below), None);

    // Nothing crosses the edge at all: the space under the last line is
    // the box's own, not a scrap of something below.
    assert_eq!(line_safe_clip_bottom(&spans, px(130.), px(128.)), None);
}

#[gpui::test]
fn markdown_link_opens_url_without_handler(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) =
        cx.add_window_view(|_, cx| TextViewTestRoot::new("[example](https://example.com)", cx));
    let cx: &mut VisualTestContext = cx;

    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());

    assert_eq!(cx.opened_url(), Some("https://example.com".to_string()));
}

#[gpui::test]
fn link_handler_receives_button_and_modifiers(cx: &mut TestAppContext) {
    use std::sync::{Arc, Mutex};

    struct LinkRoot {
        text_view: Entity<TextViewState>,
        clicks: Arc<Mutex<Vec<(SharedString, ClickEvent)>>>,
    }

    impl Render for LinkRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div()
                .w(px(240.))
                .child(
                    TextView::new(&self.text_view).on_link_click(move |url, event, _, _| {
                        clicks.lock().unwrap().push((url.clone(), event.clone()));
                    }),
                )
        }
    }

    cx.update(crate::init);
    let clicks = Arc::new(Mutex::new(Vec::new()));
    let captured = clicks.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| LinkRoot {
        text_view: cx.new(|cx| TextViewState::markdown("[example](https://example.com)", cx)),
        clicks,
    });
    let cx: &mut VisualTestContext = cx;

    let mut modifiers = Modifiers::default();
    modifiers.control = true;
    cx.simulate_click(point(px(10.), px(10.)), modifiers);
    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Middle,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(10.), px(10.)),
        MouseButton::Middle,
        Modifiers::default(),
    );
    cx.simulate_mouse_down(
        point(px(10.), px(10.)),
        MouseButton::Right,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(10.), px(10.)),
        MouseButton::Right,
        Modifiers::default(),
    );

    let clicks = captured.lock().unwrap();
    assert_eq!(clicks.len(), 3);
    assert_eq!(clicks[0].0, "https://example.com");
    assert!(!clicks[0].1.is_right_click() && !clicks[0].1.is_middle_click());
    assert!(clicks[0].1.modifiers().control);
    assert!(clicks[1].1.is_middle_click());
    assert!(clicks[2].1.is_right_click());
    assert_eq!(cx.opened_url(), None);
}

impl ClippedTallTextViewTestRoot {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        // Four separate blocks; only the first (and maybe part of the
        // second) fit inside the 40px clip. "charlie"/"delta" render well
        // below it.
        let text_view =
            cx.new(|cx| TextViewState::markdown("alpha\n\nbravo\n\ncharlie\n\ndelta", cx));
        Self { text_view }
    }
}
