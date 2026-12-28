use super::*;

#[gpui::test]
fn moving_a_panel_reuses_its_entity(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    let destination = child_node(&area, 1, cx);
    let destination_entity = cx.read(|cx| {
        area.read(cx)
            .groups
            .get(&destination)
            .unwrap()
            .entity
            .entity_id()
    });

    move_alpha_into_the_other_group(&area, &alpha, cx);

    assert_eq!(
        cx.read(|cx| area
            .read(cx)
            .groups
            .get(&destination)
            .unwrap()
            .entity
            .entity_id()),
        destination_entity,
        "the group the panel arrived in was reused, not rebuilt"
    );

    // A liveness flag on the panel would not say this. The invariant is
    // that the panel is still in the tree and was never told it was
    // removed — which is exactly what `EditResult::removed_panels` encodes
    // by excluding moves.
    let alpha_id = panel_id_of(&alpha);
    assert!(
        cx.read(|cx| area
            .read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .find_panel_node(alpha_id))
            .is_some(),
        "the moved panel is still in the tree"
    );

    let state = cx.read(|cx| area.read(cx).dump(cx));
    // One child, not two: emptying the first group removes it, and a
    // `RootKind::Split` root is never collapsed, so what is left is a
    // one-child split root.
    assert_eq!(
        state.center.children.len(),
        1,
        "the emptied group collapsed out of the split"
    );
    assert_eq!(
        state.center.children[0].children.len(),
        2,
        "both panels now share the surviving group"
    );
}

#[gpui::test]
fn removing_a_panel_does_tell_it_it_was_removed(cx: &mut TestAppContext) {
    // Without this, `a_moved_panel_is_not_told_it_was_removed` would pass
    // just as well against a `DockArea` that never calls `on_removed` at
    // all.
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| area.remove_panel(alpha.clone(), window, cx));
    });
    cx.run_until_parked();

    assert!(
        drain(&log).contains(&("Alpha", PanelSignal::Removed)),
        "a genuine removal must deliver on_removed"
    );
}

#[gpui::test]
fn reconciling_an_unchanged_tree_creates_no_entities(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    let before = cx.read(|cx| area.read(cx).container_entity_ids());
    cx.update(|window, cx| area.update(cx, |area, cx| area.reconcile(window, cx)));
    let after = cx.read(|cx| area.read(cx).container_entity_ids());

    assert!(!before.is_empty(), "there were containers to preserve");
    assert_eq!(
        before, after,
        "a steady-state pass creates and drops nothing"
    );
    cx.run_until_parked();
    assert_eq!(
        drain(&log),
        vec![],
        "and no panel was re-added or re-activated by it"
    );
}

/// A drop that splits carries no size — `TabGroup` builds
/// `InsertTarget::Split { size: None }` — so the split has to decide one,
/// and sharing the container equally is the decision. Passing the `None`
/// straight to `ResizableState` instead makes the new slot the flexible
/// one among fixed siblings, and it stops looking like a half.
#[gpui::test]
fn a_panel_dropped_beside_another_takes_half_the_split(cx: &mut TestAppContext) {
    let log = Log::default();
    let (area, panels, cx) = one_group(&log, &["Alpha", "Beta"], None, cx);
    let group = child_node(&area, 0, cx);
    let beta = panel_id_of(&panels[1]);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                beta,
                InsertTarget::Split {
                    node: group,
                    placement: Placement::Right,
                    size: None,
                },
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
    let sizes = cx.read(|cx| area.read(cx).splits[&root].entity.read(cx).sizes().clone());

    assert_eq!(sizes.len(), 2, "the drop splits the center in two");
    let (left, right) = (sizes[0].as_f32(), sizes[1].as_f32());
    assert!(
        (left - right).abs() <= (left + right) * 0.02,
        "the two halves must be within 2% of each other, got {left} and {right}"
    );
}

/// The other drop geometry: a placement whose axis differs from the
/// parent's wraps the target in a fresh split, so the sizes are decided
/// by a `ResizableState` that has never been measured.
#[gpui::test]
fn a_panel_dropped_across_the_axis_still_takes_half(cx: &mut TestAppContext) {
    let log = Log::default();
    let (area, panels, cx) = one_group(&log, &["Alpha", "Beta"], None, cx);
    let group = child_node(&area, 0, cx);
    let beta = panel_id_of(&panels[1]);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                beta,
                InsertTarget::Split {
                    node: group,
                    placement: Placement::Bottom,
                    size: None,
                },
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();

    // Dropping across the axis wraps the target in a new split, which
    // becomes the center root's only child — the root itself still holds
    // one slot.
    let wrapper = child_node(&area, 0, cx);
    let sizes = cx.read(|cx| {
        area.read(cx).splits[&wrapper]
            .entity
            .read(cx)
            .sizes()
            .clone()
    });
    assert_eq!(sizes.len(), 2, "the drop splits the group in two");
    let (top, bottom) = (sizes[0].as_f32(), sizes[1].as_f32());
    assert!(
        (top - bottom).abs() <= (top + bottom) * 0.02,
        "the two halves must be within 2% of each other, got {top} and {bottom}"
    );
}

/// A drop into a split that already holds more than one slot, which is the
/// shape a real workspace is in by the time anyone drags anything.
#[gpui::test]
fn a_panel_dropped_into_a_populated_split_takes_an_even_share(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    let panels = cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        let gamma = TestPanel::new("Gamma", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha.clone()), Some(px(240.)))
                    .child(
                        DockLayout::tabs().panel(beta.clone()).panel(gamma.clone()),
                        None,
                    ),
                window,
                cx,
            );
        });
        vec![alpha, beta, gamma]
    });
    cx.run_until_parked();

    let right = child_node(&area, 1, cx);
    let gamma = panel_id_of(&panels[2]);
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.move_panel(
                gamma,
                InsertTarget::Split {
                    node: right,
                    placement: Placement::Right,
                    size: None,
                },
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
    let sizes = cx.read(|cx| area.read(cx).splits[&root].entity.read(cx).sizes().clone());
    assert_eq!(sizes.len(), 3, "three slots side by side");
    let dropped = sizes[2].as_f32();
    let neighbour = sizes[1].as_f32();
    assert!(
        (dropped - neighbour).abs() <= (dropped + neighbour) * 0.02,
        "the dropped panel splits its neighbour evenly, got neighbour {neighbour} and dropped {dropped}"
    );
}

/// A dock's root is usually a bare tab group, so a drop beside it takes
/// the "wrap the target in a new split" path rather than the "insert into
/// the existing split" one — and that split has never been measured.
#[gpui::test]
fn a_panel_dropped_beside_a_dock_takes_half(cx: &mut TestAppContext) {
    for placement in [DockPlacement::Bottom, DockPlacement::Left] {
        let (area, cx) = setup(cx);
        let dropped = cx.update(|window, cx| {
            let resident = TestPanel::new("Resident", cx);
            let dropped = TestPanel::new("Dropped", cx);
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(TestPanel::new("Center", cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    placement,
                    DockLayout::tabs().panel(resident).panel(dropped.clone()),
                    window,
                    cx,
                );
                area.set_dock_size(placement, px(400.), window, cx);
            });
            dropped
        });
        cx.run_until_parked();

        let group = cx.read(|cx| {
            area.read(cx)
                .layout(placement)
                .unwrap()
                .find_panel_node(panel_id_of(&dropped))
                .expect("both panels start in the dock's only group")
        });

        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.move_panel(
                    panel_id_of(&dropped),
                    InsertTarget::Split {
                        node: group,
                        placement: Placement::Bottom,
                        size: None,
                    },
                    window,
                    cx,
                );
            });
        });
        cx.run_until_parked();

        let split = cx.read(|cx| {
            let tree = area.read(cx).layout(placement).unwrap();
            let root = tree.root();
            match root.kind() {
                PaneRef::Split { .. } => root.id(),
                _ => panic!("the drop must have produced a split"),
            }
        });
        let sizes = cx.read(|cx| area.read(cx).splits[&split].entity.read(cx).sizes().clone());

        assert_eq!(sizes.len(), 2, "{placement:?}: the drop splits in two");
        let (first, second) = (sizes[0].as_f32(), sizes[1].as_f32());
        assert!(
            (first - second).abs() <= (first + second) * 0.02,
            "{placement:?}: expected halves, got {first} and {second}"
        );
    }
}

/// The other way a reconcile could move an untouched split: its file holds
/// pixels measured in some other window, the first layout pass rescaled
/// the state to the container it actually has, and handing the file's
/// pixels back on a tab change slides the divider to a third position.
#[gpui::test]
fn switching_a_tab_keeps_a_restored_split_at_its_rescaled_share(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(
                        DockLayout::tabs()
                            .panel(TestPanel::new("Alpha", cx))
                            .panel(TestPanel::new("Beta", cx)),
                        Some(px(620.)),
                    )
                    .child(
                        DockLayout::tabs().panel(MeasuredPanel::new("second", cx)),
                        Some(px(350.)),
                    ),
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();
    draw_frames(cx, 3);
    // The second slot's box tells where the divider is: its left edge is
    // the first slot's width, and the two add up to the container.
    let before = cx.debug_bounds("second").unwrap();
    assert_ne!(
        before.right(),
        px(970.),
        "the window must not match the recorded total, or this test cannot \
             tell a rescaled split from the file's pixels"
    );

    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| {
        group.update(cx, |group, cx| group.select_tab(1, window, cx));
    });
    cx.run_until_parked();
    draw_frames(cx, 3);
    let after = cx.debug_bounds("second").unwrap();

    assert_eq!(
        before, after,
        "a tab change must not hand the file's pixels back to the split"
    );
}

/// The headline claim of the whole extraction, in one place: a layout
/// written by the shipped dock loads into the tree world, draws, and saves
/// back to a state the next load reproduces exactly.
///
/// The fixture is a real user's file — a two-group center plus all three
/// docks — and its panels are not registered here, so every leaf takes the
/// placeholder path that carries the original `PanelState` forward. That
/// is the load-bearing half: a build that dropped an unknown panel would
/// still reach a fixpoint, so the region assertions below check the
/// content is *there* before the fixpoint says it is stable.
#[gpui::test]
fn the_shipped_fixture_survives_a_load_dump_load_round_trip(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    let fixture: DockAreaState =
        serde_json::from_str(include_str!("../../fixtures/layout.json")).unwrap();

    cx.update(|window, cx| area.update(cx, |area, cx| area.load(fixture, window, cx).unwrap()));
    cx.run_until_parked();
    let first = cx.read(|cx| area.read(cx).dump(cx));

    assert_eq!(first.center.children.len(), 2, "the center's two groups");
    assert_eq!(first.center.children[0].children.len(), 15);
    assert_eq!(first.center.children[1].children.len(), 1);
    for dock in [&first.left_dock, &first.bottom_dock, &first.right_dock] {
        let dock = dock.as_ref().expect("all three docks are attached");
        assert!(dock.open());
        assert!(
            !dock.panel().children.is_empty(),
            "a dock that loaded empty would round-trip just as stably"
        );
    }
    assert_eq!(first.left_dock.as_ref().unwrap().size(), px(350.));
    assert_eq!(first.bottom_dock.as_ref().unwrap().size(), px(200.));
    assert_eq!(first.right_dock.as_ref().unwrap().size(), px(320.));

    cx.update(|window, cx| {
        area.update(cx, |area, cx| area.load(first.clone(), window, cx).unwrap())
    });
    cx.run_until_parked();
    let second = cx.read(|cx| area.read(cx).dump(cx));

    assert_eq!(second, first, "dump == dump(load(dump))");
}

#[gpui::test]
fn an_unregistered_panel_survives_a_load_and_save_round_trip(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|_, cx| register_test_panels(cx));

    let json = include_str!("../../fixtures/unregistered_panel.json");
    let state: DockAreaState = serde_json::from_str(json).unwrap();

    cx.update(|window, cx| area.update(cx, |area, cx| area.load(state, window, cx).unwrap()));
    let dumped = cx.read(|cx| area.read(cx).dump(cx));

    let leaf = &dumped.center.children[0].children[0];
    assert_eq!(leaf.panel_name, "PanelFromTheFuture");
    assert_eq!(
        leaf.info,
        PanelInfo::panel(serde_json::json!({"keep": "me"})),
        "a panel this build cannot construct keeps its payload"
    );
}
