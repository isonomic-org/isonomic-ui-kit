use super::*;

#[gpui::test]
fn a_group_announces_its_first_panel_active(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a"], cx);
    cx.run_until_parked();

    assert_eq!(drain_active(&log), vec![("a", true)]);
    let _ = (group, panels);
}

#[gpui::test]
fn selecting_another_tab_deactivates_then_activates(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
    cx.run_until_parked();
    drain_active(&log);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| group.select_tab(1, window, cx));
    });
    cx.run_until_parked();

    assert_eq!(drain_active(&log), vec![("a", false), ("b", true)]);
}

#[gpui::test]
fn the_context_snapshots_the_group_state(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

    let seen = cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            let context = group.context(cx);
            (
                context.panels().len(),
                context.active_ix(),
                context.is_zoomed(),
            )
        })
    });

    assert_eq!(seen, (2, 0, false));
}

/// A panel hidden while it holds the displayed slot is still the panel
/// told it is active; only what gets drawn falls back to a visible one.
#[gpui::test]
fn a_hidden_displayed_panel_is_still_the_active_one(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
    cx.update(|_, cx| {
        panels[0].update(cx, |panel, cx| panel.set_visible(false, cx));
    });
    cx.run_until_parked();

    assert_eq!(drain_active(&log), vec![("a", true)]);
    assert_eq!(
        cx.update(|_, cx| group.read(cx).active_panel(cx).unwrap().panel_name(cx)),
        "b",
        "rendering falls back to the first visible panel"
    );
}

/// `on_removed` is a departing panel's deactivation signal, so the group
/// must not also announce `false` to it.
#[gpui::test]
fn a_panel_dropped_from_the_group_is_never_told_it_went_inactive(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
    cx.run_until_parked();
    drain(&log);

    cx.update(|window, cx| {
        let remaining: Vec<Arc<dyn PanelView>> = vec![Arc::new(panels[1].clone())];
        group.update(cx, |group, cx| {
            group.sync_from_tree(remaining, 0, window, cx)
        });
    });
    cx.run_until_parked();

    assert_eq!(drain_active(&log), vec![("b", true)]);
}

#[gpui::test]
fn selecting_a_tab_that_is_not_there_changes_nothing(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
    cx.run_until_parked();
    drain_active(&log);
    let events = record_events(&group, cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| group.select_tab(5, window, cx));
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| group.read(cx).active_ix()), 0);
    assert!(events.borrow().is_empty());
    assert!(drain_active(&log).is_empty());
}

#[gpui::test]
fn a_locked_group_can_be_neither_dragged_nor_dropped_into(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
        })
    });
    let unlocked = cx.update(|_, cx| {
        let context = group.read(cx).context(cx);
        (context.is_draggable(), context.is_droppable())
    });
    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(
                TabGroupConstraints::in_split(false).dock_locked(true),
                window,
                cx,
            )
        })
    });
    let locked = cx.update(|_, cx| {
        let context = group.read(cx).context(cx);
        (context.is_draggable(), context.is_droppable())
    });

    assert_eq!(unlocked, (true, true));
    assert_eq!(locked, (false, false));
}

/// Zooming is a lock of its own: a zoomed group fills the dock, so there
/// is nothing beside it to drop against.
#[gpui::test]
fn a_zoomed_group_takes_no_drops(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx);
            group.set_zoomed(true, window, cx);
        })
    });

    assert!(!cx.update(|_, cx| group.read(cx).context(cx).is_droppable()));
}

/// Dragging the last visible panel out of the only group would leave the
/// dock empty and undroppable, so it is refused.
#[gpui::test]
fn the_only_groups_last_visible_panel_cannot_be_dragged_out(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(true), window, cx)
        })
    });
    let alone = cx.update(|_, cx| group.read(cx).context(cx).is_draggable());
    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
        })
    });
    let beside_others = cx.update(|_, cx| group.read(cx).context(cx).is_draggable());

    assert!(!alone);
    assert!(beside_others);
}

#[gpui::test]
fn dropping_a_panel_back_onto_its_own_group_is_ignored(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
    let events = record_events(&group, cx);

    let panel = panel_id(&panels[0], cx);
    let drag = DragPanel::new(panel, group_node());
    cx.update(|_, cx| {
        group.update(cx, |group, cx| group.on_drop(&drag, None, true, cx));
    });
    cx.run_until_parked();

    assert!(events.borrow().is_empty());
}

#[gpui::test]
fn a_hovering_split_turns_a_drop_into_a_split(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
    cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.sync_drop_placeholder(
                content_bounds(),
                Some(Placement::Right),
                drag.drag_session_id(),
                DropPlaceholderBounds::for_placement(content_bounds(), None),
                cx,
            );
            group.on_drop(&drag, None, true, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(*events.borrow(), vec!["drop panel 99 from 7 split 1 Right"]);
}

/// The tab bar reports the slot a drop landed on, and a slot always means
/// "into these tabs" however the content area had resolved the cursor.
#[gpui::test]
fn a_tab_slot_overrides_the_hovering_split(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
    cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.sync_drop_placeholder(
                content_bounds(),
                Some(Placement::Right),
                drag.drag_session_id(),
                DropPlaceholderBounds::for_placement(content_bounds(), None),
                cx,
            );
            group.on_drop(&drag, Some(0), true, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(
        *events.borrow(),
        vec!["drop panel 99 from 7 into tabs 1 at Some(0) activate=true"]
    );
}

/// A lone panel splitting out of its own group would empty that group and
/// refill it, which is no move at all.
#[gpui::test]
fn a_lone_panel_cannot_split_out_of_its_own_group(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    let drag = DragPanel::new(panel_id(&panels[0], cx), group_node());
    cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.sync_drop_placeholder(
                content_bounds(),
                Some(Placement::Right),
                drag.drag_session_id(),
                DropPlaceholderBounds::for_placement(content_bounds(), None),
                cx,
            );
            group.on_drop(&drag, None, true, cx);
        });
    });
    cx.run_until_parked();

    assert!(events.borrow().is_empty());
}

/// The indicator is hit state, not a latch: a drag cancelled while
/// hovering must not leave the placeholder painted.
#[gpui::test]
fn the_indicator_is_withheld_when_no_drag_is_in_flight(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);

    let (stored, published) = cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.sync_drop_placeholder(
                content_bounds(),
                Some(Placement::Top),
                42,
                DropPlaceholderBounds::for_placement(content_bounds(), None),
                cx,
            );
            (
                group.drop_indicator.is_some(),
                group.context(cx).drop_indicator().is_some(),
            )
        })
    });

    assert!(stored);
    assert!(!published);
}

#[gpui::test]
fn a_host_drag_reports_the_group_and_the_edge_it_resolved(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    cx.update(|_, cx| {
        group.update(cx, |group, cx| {
            group.emit_drag_drop(&AnyDrag::new(7u32), Some(Placement::Bottom), cx)
        });
    });
    cx.run_until_parked();

    assert_eq!(*events.borrow(), vec!["item onto 1 at Some(Bottom)"]);
}

#[gpui::test]
fn zooming_toggles_and_tells_the_displayed_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);
    let events = record_events(&group, cx);

    cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
    cx.run_until_parked();

    assert_eq!(*events.borrow(), vec!["zoom in", "zoom out"]);
    assert!(!cx.update(|_, cx| group.read(cx).is_zoomed()));
    assert_eq!(
        drain(&log)
            .into_iter()
            .filter(|(_, signal)| matches!(signal, PanelSignal::Zoomed(_)))
            .collect::<Vec<_>>(),
        vec![
            ("a", PanelSignal::Zoomed(true)),
            ("a", PanelSignal::Zoomed(false))
        ],
        "the old TabPanel sent this to itself, where the default no-op swallowed it"
    );
}

/// A real drag over a locked group must resolve nothing: base installs no
/// drop handling on one, so the placement is never computed and the layout
/// tree is never asked to move anything.
#[gpui::test]
fn a_drag_over_a_locked_group_resolves_nothing(cx: &mut TestAppContext) {
    let (group, _calls, cx) = build_skinned_group(&["a", "b"], cx);
    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(
                TabGroupConstraints::in_split(false).dock_locked(true),
                window,
                cx,
            )
        })
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    drag_from_the_tab_into_the_content(cx);

    assert!(
        cx.update(|_, cx| group.read(cx).drop_indicator.is_none()),
        "a locked group installs no drag-move listener, so nothing resolved"
    );
}

/// `Dock::new` marks a dock's last group unclosable so the dock cannot be
/// emptied out from under itself.
#[gpui::test]
fn a_group_the_container_sealed_shut_refuses_to_close(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
    let events = record_events(&group, cx);
    let panel = panel_id(&panels[0], cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(
                TabGroupConstraints::in_split(false).closable(false),
                window,
                cx,
            );
            group.close_panel(panel, cx);
        })
    });
    cx.run_until_parked();

    assert!(!cx.update(|_, cx| group.read(cx).context(cx).is_closable()));
    assert!(events.borrow().is_empty());
}

/// The last visible panel of the only group has nowhere to go, so it is
/// not closable either — closing it would empty the region out from under
/// itself. Placing a sibling beside the group makes the same panel
/// closable again, which is what pins the reason to `alone` rather than to
/// something else the sealed default also forbids.
#[gpui::test]
fn the_only_groups_last_panel_is_not_closable(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a"], cx);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(true), window, cx)
        })
    });
    let alone = cx.update(|_, cx| group.read(cx).context(cx).is_closable());

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
        })
    });
    let beside_a_sibling = cx.update(|_, cx| group.read(cx).context(cx).is_closable());

    assert!(!alone);
    assert!(beside_a_sibling);
}

/// Collapsing takes the displayed panel off screen, and the active-state
/// contract counts that as no panel being displayed.
#[gpui::test]
fn collapsing_deactivates_the_displayed_panel_and_expanding_restores_it(cx: &mut TestAppContext) {
    let log = log_of();
    let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
    cx.run_until_parked();
    assert_eq!(drain_active(&log), vec![("a", true)]);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(
                TabGroupConstraints::in_split(false).collapsed(true),
                window,
                cx,
            )
        })
    });
    cx.run_until_parked();
    assert_eq!(drain_active(&log), vec![("a", false)]);

    cx.update(|window, cx| {
        group.update(cx, |group, cx| {
            group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(drain_active(&log), vec![("a", true)]);
}

/// The drop listeners must sit on the content frame, not the outer frame:
/// a drag over the group resolves against the content frame's own bounds,
/// which the skin — not base — decides.
#[gpui::test]
fn the_content_frame_is_what_a_drag_is_measured_against(cx: &mut TestAppContext) {
    let (group, calls, cx) = build_skinned_group(&["a", "b"], cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    drag_from_the_tab_into_the_content(cx);

    let indicator = cx
        .update(|_, cx| group.read(cx).drop_indicator)
        .expect("the content frame's drag-move listener ran");

    assert_eq!(
        indicator.bounds(),
        skin_content(),
        "measured against the content frame, not the full-size outer frame"
    );
    assert_eq!(indicator.placement(), Some(Placement::Right));

    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        calls.borrow().contains(&"drop_indicator"),
        "a published indicator is handed to the renderer to draw"
    );
}

/// A drop landing on the content frame reports a move the container can
/// apply, and clears the hover state behind it.
#[gpui::test]
fn dropping_on_the_content_frame_reports_the_move(cx: &mut TestAppContext) {
    let (group, _calls, cx) = build_skinned_group(&["a", "b"], cx);
    let events = record_events(&group, cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    drag_from_the_tab_into_the_content(cx);
    cx.simulate_mouse_up(
        point(px(450.), px(200.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();

    assert_eq!(events.borrow().len(), 1, "got {:?}", events.borrow());
    assert!(
        events.borrow()[0].ends_with("split 1 Right"),
        "got {:?}",
        events.borrow()
    );
    assert!(cx.update(|_, cx| group.read(cx).drop_indicator.is_none()));
}
