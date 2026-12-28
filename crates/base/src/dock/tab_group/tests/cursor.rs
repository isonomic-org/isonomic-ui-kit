use super::*;

#[gpui::test]
fn a_panel_from_another_group_lands_as_one_move(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
    cx.update(|_, cx| {
        group.update(cx, |group, cx| group.on_drop(&drag, None, true, cx));
    });
    cx.run_until_parked();

    assert_eq!(
        *events.borrow(),
        vec!["drop panel 99 from 7 into tabs 1 at None activate=true"]
    );
}

#[gpui::test]
fn the_placeholder_replays_only_when_the_target_moves(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let bounds = content_bounds();
    let source = DropPlaceholderBounds::new(point(px(10.), px(10.)), size(px(96.), px(30.)));

    let sync = |placement: Option<Placement>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(bounds, placement, 42, source, cx);
                group.drop_indicator.unwrap()
            })
        })
    };

    let first = sync(Some(Placement::Left), cx);
    let again = sync(Some(Placement::Left), cx);
    let moved = sync(Some(Placement::Right), cx);

    assert_eq!(first.epoch(), 0);
    assert_eq!(first.from(), source, "the first run flies in from the drag");
    assert_eq!(again.epoch(), 0, "an unchanged target keeps animating");
    assert_eq!(again.from(), source);
    assert_eq!(moved.epoch(), 1, "a moved target replays from where it was");
    assert_eq!(moved.from(), first.to());
    assert_eq!(
        moved.to(),
        DropPlaceholderBounds::for_placement(bounds, Some(Placement::Right))
    );
}

#[gpui::test]
fn closing_asks_the_container_rather_than_editing_the_group(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
    let events = record_events(&group, cx);
    let panel = panel_id(&panels[1], cx);

    cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.close_panel(panel, cx);
            // A panel that is not a member is not this group's to close.
            group.close_panel(PanelId::from_u64(4242), cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(*events.borrow(), vec![format!("close {}", panel.as_u64())]);
    assert_eq!(
        cx.update(|_, cx| group.read(cx).panels().len()),
        2,
        "the group still holds both panels until the container edits the tree"
    );
}

impl RecordingRenderer {
    pub(super) fn saw(&self, call: &'static str) {
        self.calls.borrow_mut().push(call);
    }
}

impl TabGroupRenderer for RecordingRenderer {
    fn frame(&self, _: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        self.saw("frame");
        div().id("skin-frame").relative().size_full()
    }

    fn content_frame(&self, _: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        self.saw("content_frame");
        div()
            .id("skin-content")
            .absolute()
            .left(skin_content().origin.x)
            .top(skin_content().origin.y)
            .w(skin_content().size.width)
            .h(skin_content().size.height)
    }

    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        self.saw("tab_bar");
        div()
            .id("skin-tab")
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(80.))
            .h(px(24.))
            .when_some(group.drag_panel(0, cx), |this, drag| {
                this.on_drag(drag, |drag, offset, _, cx| {
                    drag.set_drag_offset(offset);
                    cx.new(|_| drag.clone())
                })
            })
            .into_any_element()
    }

    fn render_active_panel(
        &self,
        panel: AnyView,
        _: &TabGroupContext,
        _: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        self.saw("active_panel");
        panel.into_any_element()
    }

    fn render_empty(&self, _: &TabGroupContext, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        self.saw("empty");
        None
    }

    fn render_drop_indicator(
        &self,
        _: DropIndicator,
        _: &mut Window,
        _: &mut App,
    ) -> Option<AnyElement> {
        self.saw("drop_indicator");
        None
    }
}

/// The composition contract every later renderer copies: which hooks base
/// calls, and in what order.
#[gpui::test]
fn the_renderer_composes_frame_then_tab_bar_then_content(cx: &mut TestAppContext) {
    let (_group, calls, cx) = build_skinned_group(&["a"], cx);

    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(
        *calls.borrow(),
        vec!["frame", "tab_bar", "content_frame", "active_panel"],
        "the tab bar is a sibling of the content, not a child of it"
    );
}

/// With nothing to display base asks for the empty element instead of the
/// active panel, and never for both.
#[gpui::test]
fn an_empty_group_asks_the_renderer_for_its_empty_state(cx: &mut TestAppContext) {
    let (_group, calls, cx) = build_skinned_group(&[], cx);

    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(
        *calls.borrow(),
        vec!["frame", "tab_bar", "content_frame", "empty"]
    );
}
