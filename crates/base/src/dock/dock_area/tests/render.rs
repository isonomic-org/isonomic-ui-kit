use super::*;

#[gpui::test]
fn a_moved_panel_is_not_told_it_was_removed(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    move_alpha_into_the_other_group(&area, &alpha, cx);

    assert!(
        !drain(&log).contains(&("Alpha", PanelSignal::Removed)),
        "moving a panel between groups must never deliver on_removed"
    );
}

/// The tree only hears about slot sizes a drag finished on: the `Resized`
/// subscription fires from `done_resizing`, while every window resize
/// rescales `ResizableState::sizes()` silently. So `dump` reads the
/// measurement for a split it has on screen, and this pins that it does —
/// preferring the tree here would persist the described `300.0` after a
/// layout pass has already rescaled that slot to fit the window.
#[gpui::test]
fn a_dumped_split_writes_the_sizes_it_is_actually_drawn_at(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), Some(px(300.)))
                    .child(DockLayout::tabs().panel(beta), Some(px(300.))),
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();

    let root = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .root()
            .id()
    });
    let measured = cx.read(|cx| area.read(cx).splits[&root].entity.read(cx).sizes().clone());
    assert_ne!(
        measured,
        vec![px(300.), px(300.)],
        "the split has to have been rescaled by a layout pass, or this \
             test cannot tell the two preferences apart"
    );

    let state = cx.read(|cx| area.read(cx).dump(cx));
    let PanelInfo::Stack { sizes, .. } = &state.center.info else {
        panic!("the center writes a stack");
    };
    assert_eq!(
        sizes, &measured,
        "the written sizes are the ones on screen, not the ones the tree \
             was built from"
    );
}

/// Moving a panel this area does not own is a no-op, not a ghost insert.
#[gpui::test]
fn a_move_of_an_unowned_panel_is_ignored(cx: &mut TestAppContext) {
    let log = Log::default();
    let (area, _panels, cx) = one_group(&log, &["Alpha", "Beta"], None, cx);
    let group = child_node(&area, 0, cx);
    let before = cx.read(|cx| area.read(cx).dump(cx));

    // A PanelId from nowhere, as if dropped from another DockArea.
    move_panel_into(&area, PanelId::from_u64(9_999_999), group, None, true, cx);

    let after = cx.read(|cx| area.read(cx).dump(cx));
    assert_eq!(
        before, after,
        "an unowned panel move must not touch the tree"
    );
}

/// Switching a tab edits one group, yet `commit` reconciles every
/// container. Reconciling a split the edit did not touch re-adopted the
/// tree's `None` for its flexible slot, un-pinning the size the first
/// layout pass had measured for it, so the split re-flexed from scratch
/// and its sized neighbour shrank. This is the dock example's left column
/// getting shorter on every tab click in the bottom dock.
#[gpui::test]
fn switching_a_tab_leaves_an_untouched_split_where_it_was_drawn(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::tabs().panel(TestPanel::new("Center", cx)),
                window,
                cx,
            );
            area.set_dock(
                DockPlacement::Left,
                DockLayout::v_split()
                    .child(
                        DockLayout::tabs().panel(MeasuredPanel::new("upper-left", cx)),
                        None,
                    )
                    .child(
                        DockLayout::tabs().panel(MeasuredPanel::new("lower-left", cx)),
                        Some(px(360.)),
                    ),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(350.), window, cx);
            area.set_dock(
                DockPlacement::Bottom,
                DockLayout::tabs()
                    .panel(TestPanel::new("Tooltip", cx))
                    .panel(TestPanel::new("Icon", cx)),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
        });
    });
    cx.run_until_parked();
    draw_frames(cx, 3);
    let before = (
        cx.debug_bounds("upper-left").unwrap(),
        cx.debug_bounds("lower-left").unwrap(),
    );

    let bottom = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Bottom)
            .unwrap()
            .root()
            .id()
    });
    let group = cx.read(|cx| area.read(cx).groups[&bottom].entity.clone());
    cx.update(|window, cx| {
        group.update(cx, |group, cx| group.select_tab(1, window, cx));
    });
    cx.run_until_parked();
    draw_frames(cx, 3);
    let after = (
        cx.debug_bounds("upper-left").unwrap(),
        cx.debug_bounds("lower-left").unwrap(),
    );

    assert_eq!(
        before, after,
        "a tab change in the bottom dock must not move the left split"
    );
}

#[gpui::test]
fn a_panel_moved_between_regions_keeps_its_active_state(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    // Alpha is the displayed tab of its own group, so it has been told
    // `true` exactly once.
    assert!(drain(&log).contains(&("Alpha", PanelSignal::Active(true))));

    move_alpha_into_the_other_group(&area, &alpha, cx);

    assert!(
        !drain(&log).contains(&("Alpha", PanelSignal::Active(true))),
        "a displayed panel dragged to another group must not be told `true` twice"
    );
}

#[gpui::test]
fn a_panel_moves_between_the_center_and_a_dock(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.update(|window, cx| {
        let gamma = TestPanel::logging("Gamma", &log, cx);
        area.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(gamma),
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();
    drain(&log);

    let alpha_id = panel_id_of(&alpha);
    let dock_group = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Left)
            .unwrap()
            .root()
            .id()
    });

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                alpha_id,
                InsertTarget::Tabs {
                    node: dock_group,
                    ix: None,
                    activate: true,
                },
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();

    assert!(
        cx.read(|cx| area
            .read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .find_panel_node(alpha_id))
            .is_none(),
        "the panel left the center"
    );
    assert_eq!(
        cx.read(|cx| area
            .read(cx)
            .layout(DockPlacement::Left)
            .unwrap()
            .find_panel_node(alpha_id)),
        Some(dock_group),
        "and arrived in the dock's group"
    );

    let seen = drain(&log);
    assert!(
        !seen.contains(&("Alpha", PanelSignal::Removed)),
        "crossing regions is still a move, not a removal"
    );
    assert!(
        !seen.contains(&("Alpha", PanelSignal::Active(true))),
        "and it was displayed in both, so it is not told `true` twice"
    );
}

#[gpui::test]
fn a_move_onto_an_unusable_target_leaves_no_stranded_panel(cx: &mut TestAppContext) {
    // `apply_insert` is a silent no-op when the target node's kind does
    // not match. Committing on the insert alone would early-return with
    // the panel already gone from the source tree but still in the view
    // map, for some later unrelated edit to prune and destroy.
    let log = log_of();
    let (area, _alpha, cx) = two_groups(&log, cx);
    let gamma = cx.update(|window, cx| {
        let gamma = TestPanel::logging("Gamma", &log, cx);
        area.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(gamma.clone()),
                window,
                cx,
            );
        });
        gamma
    });
    cx.run_until_parked();
    drain(&log);

    let gamma_id = panel_id_of(&gamma);
    // The center root is a split, so a `Tabs` insert naming it does
    // nothing at all.
    let center_root = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .root()
            .id()
    });

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                gamma_id,
                InsertTarget::Tabs {
                    node: center_root,
                    ix: None,
                    activate: true,
                },
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();

    assert!(
        cx.read(|cx| area.read(cx).panel(gamma_id).is_none()),
        "the view map agrees with the trees straight away, rather than \
             carrying a panel that belongs to no tree"
    );
    assert!(
        drain(&log).contains(&("Gamma", PanelSignal::Removed)),
        "and the panel was told so at the point of the call"
    );
}

#[gpui::test]
fn select_panel_displays_that_tab_where_it_sits(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, panels, cx) = one_group(&log, &["A", "B", "C"], None, cx);
    cx.run_until_parked();
    drain(&log);

    let b = panel_id_of(&panels[1]);
    cx.update(|window, cx| area.update(cx, |area, cx| area.select_panel(b, window, cx)));
    cx.run_until_parked();

    assert_eq!(drain_active(&log), [("A", false), ("B", true)]);
    let (order, active_ix) = cx.read(|cx| {
        let tree = area.read(cx).layout(DockPlacement::Center).unwrap();
        let node = tree.find_panel_node(b).unwrap();
        match tree.find_node(node).unwrap().kind() {
            PaneRef::Tabs { panels, active_ix } => (panels.to_vec(), active_ix),
            PaneRef::Split { .. } => panic!("a tab group"),
        }
    });
    assert_eq!(active_ix, 1, "the selected tab is displayed");
    assert_eq!(
        order,
        panels.iter().map(panel_id_of).collect::<Vec<_>>(),
        "selecting a tab does not move it"
    );
}

#[gpui::test]
fn select_panel_is_silent_for_the_displayed_or_an_unknown_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();
    drain(&log);

    let a = panel_id_of(&panels[0]);
    let stranger = cx.update(|_, cx| panel_id_of(&TestPanel::logging("Z", &log, cx)));
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.select_panel(a, window, cx);
            area.select_panel(stranger, window, cx);
        })
    });
    cx.run_until_parked();

    assert_eq!(drain_active(&log), []);
}

#[gpui::test]
fn reselecting_active_tab_stays_silent(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();
    drain(&log);

    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| group.update(cx, |group, cx| group.select_tab(0, window, cx)));
    cx.run_until_parked();

    assert_eq!(drain_active(&log), []);
}

/// The old `TabPanel::insert_panel_at` took a brand-new panel; the tree
/// API inserts a panel that is already in the dock, so `C` arrives from a
/// second group. It was a background tab there and so has been told
/// nothing, which is what makes the arrival a genuine activation rather
/// than a seeded handoff.
#[gpui::test]
fn inserting_at_active_ix_swaps_notifications(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, cx) = setup(cx);
    let c = cx.update(|window, cx| {
        let a = TestPanel::logging("A", &log, cx);
        let b = TestPanel::logging("B", &log, cx);
        let x = TestPanel::logging("X", &log, cx);
        let c = TestPanel::logging("C", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(a).panel(b), None)
                    .child(DockLayout::tabs().panel(x).panel(c.clone()), None),
                window,
                cx,
            );
        });
        c
    });
    cx.run_until_parked();
    drain(&log);

    let destination = child_node(&area, 0, cx);
    let c_id = panel_id_of(&c);
    move_panel_into(&area, c_id, destination, Some(0), true, cx);

    assert_eq!(drain_active(&log), [("A", false), ("C", true)]);
    let group = group_of(&area, 0, cx);
    assert_eq!(cx.read(|cx| group.read(cx).active_ix()), 0);
    assert_eq!(
        cx.read(|cx| group.read(cx).panels()[0].panel_id(cx)),
        c_id,
        "the arriving panel took the slot it named"
    );
}

/// The regression this exists for: zooming shows the *group*, tab bar and
/// all, not the panel inside it.
///
/// The old dock zoomed the whole `TabPanel` — every `subscribe_panel` call
/// site handed it one — so the tab bar, the toolbar and the panel menu
/// stayed on screen, and that is where the control that zooms back out
/// lives. A zoom rendering the bare panel would still fill the area and
/// still answer `is_zoomed()`; only the tab bar tells the two apart.
#[gpui::test]
fn a_zoomed_group_is_drawn_whole_rather_than_as_its_bare_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, tab_bars, cx) = setup_recording(cx);
    cx.update(|window, cx| {
        let alpha = TestPanel::logging("Alpha", &log, cx);
        let beta = TestPanel::logging("Beta", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), None)
                    .child(DockLayout::tabs().panel(beta), None),
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();

    let zoomed = child_node(&area, 0, cx);
    let other = child_node(&area, 1, cx);
    assert!(
        tab_bars.borrow().contains(&zoomed) && tab_bars.borrow().contains(&other),
        "both groups draw their own tab bar while nothing is zoomed"
    );

    tab_bars.borrow_mut().clear();
    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
    cx.run_until_parked();

    assert!(
        tab_bars.borrow().contains(&zoomed),
        "a zoomed group is rendered whole: its own tab bar is still drawn, \
             which is exactly what the bare panel does not carry"
    );
    assert!(
        !tab_bars.borrow().contains(&other),
        "and it is the only thing on screen"
    );
}

/// A group that refuses to zoom must not leave the area showing it as
/// zoomed: the area records a zoom only once the container agrees.
#[gpui::test]
fn a_group_that_refuses_to_zoom_leaves_the_area_unzoomed(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    cx.update(|_, cx| alpha.update(cx, |panel, cx| panel.set_zoomable(false, cx)));

    let node = child_node(&area, 0, cx);
    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| area.update(cx, |area, cx| area.set_zoomed_in(node, window, cx)));
    cx.run_until_parked();

    assert!(!cx.read(|cx| group.read(cx).is_zoomed()));
    assert!(
        !cx.read(|cx| area.read(cx).is_zoomed()),
        "the area must not fill itself with a group that never zoomed"
    );
}
