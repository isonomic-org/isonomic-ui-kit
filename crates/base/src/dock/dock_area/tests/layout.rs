use super::*;

/// The file holds pixels measured in whatever window last saved it, so its
/// total is off the container the layout is restored into.
#[test]
fn slot_sizes_are_re_expressed_as_shares_of_the_container() {
    let scaled = scale_sizes_to(px(800.), &[Some(px(300.)), Some(px(100.))]);

    assert_eq!(scaled, vec![Some(px(600.)), Some(px(200.))]);
}

/// An unconstrained slot is laid out by flex and takes the leftover, so
/// scaling only its siblings would move a divider nothing asked to move.
#[test]
fn an_unconstrained_slot_leaves_every_size_alone() {
    let sizes = [Some(px(300.)), None];

    assert_eq!(scale_sizes_to(px(800.), &sizes), sizes.to_vec());
}

/// Nothing to scale against before the first layout pass, or when the
/// recorded sizes carry no length at all.
#[test]
fn an_unusable_container_or_total_leaves_every_size_alone() {
    let sizes = [Some(px(300.)), Some(px(100.))];
    assert_eq!(scale_sizes_to(px(0.), &sizes), sizes.to_vec());

    let zeroed = [Some(px(0.)), Some(px(0.))];
    assert_eq!(scale_sizes_to(px(800.), &zeroed), zeroed.to_vec());
}

#[gpui::test]
fn dock_size_change_emits_one_layout_event(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(TestPanel::new("Left", cx)),
                window,
                cx,
            );
        });
    });

    let events = Rc::new(Cell::new(0));
    let observed = events.clone();
    let _subscription = cx.update(|window, cx| {
        window.subscribe(&area, cx, move |_, event: &DockEvent, _, _| {
            if matches!(event, DockEvent::LayoutChanged) {
                observed.set(observed.get() + 1);
            }
        })
    });

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_dock_size(DockPlacement::Left, px(320.), window, cx);
            area.set_dock_size(DockPlacement::Left, px(320.), window, cx);
        });
    });
    assert_eq!(
        events.get(),
        1,
        "only an effective size change is persisted"
    );
}

#[gpui::test]
fn a_layout_installs_and_dumps_back_to_the_same_state(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), Some(px(300.)))
                    .child(DockLayout::tabs().panel(beta), None),
                window,
                cx,
            );
        });
    });

    let state = cx.read(|cx| area.read(cx).dump(cx));
    assert_eq!(state.center.panel_name, "StackPanel");
    assert_eq!(state.center.children.len(), 2);
    assert_eq!(state.center.children[0].children[0].panel_name, "Alpha");
    assert_eq!(state.center.children[1].children[0].panel_name, "Beta");
}

#[gpui::test]
fn a_loaded_layout_round_trips_through_dump(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|_, cx| register_test_panels(cx));

    let json = include_str!("../../fixtures/nested_splits.json");
    let state: DockAreaState = serde_json::from_str(json).unwrap();

    cx.update(|window, cx| {
        area.update(cx, |area, cx| area.load(state.clone(), window, cx).unwrap())
    });
    let dumped = cx.read(|cx| area.read(cx).dump(cx));

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.load(dumped.clone(), window, cx).unwrap()
        })
    });
    let again = cx.read(|cx| area.read(cx).dump(cx));

    assert_eq!(dumped, again, "load/dump must reach a fixpoint");
    assert_eq!(
        dumped.center.children.len(),
        3,
        "the fixture's nesting is flattened, as the state layer already pins"
    );
    assert_eq!(dumped.center.children[0].children[0].panel_name, "Alpha");
}

#[gpui::test]
fn a_dumped_live_layout_has_no_zero_sizes(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        let gamma = TestPanel::new("Gamma", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::v_split()
                    // Unconstrained, which the tree stores as `None` and
                    // the writer would otherwise emit as 0.0.
                    .child(DockLayout::tabs().panel(alpha), None)
                    // Already zero. Resolving only the `None` slots would
                    // leave this one writing the same unsafe byte.
                    .child(DockLayout::tabs().panel(beta), Some(px(0.)))
                    .child(DockLayout::tabs().panel(gamma), Some(px(240.))),
                window,
                cx,
            );
        });
    });

    let state = cx.read(|cx| area.read(cx).dump(cx));
    let mut sizes = Vec::new();
    collect_sizes(&state.center, &mut sizes);

    assert!(!sizes.is_empty(), "the layout has slots to check");
    assert!(
        sizes.iter().all(|size| *size > px(0.)),
        "an older build reads a persisted 0.0 back as a real zero-pixel panel: {sizes:?}"
    );
}

#[gpui::test]
fn set_split_sizes_restores_a_share_and_reports_it(cx: &mut TestAppContext) {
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
    let events = Rc::new(Cell::new(0));
    let observed = events.clone();
    let _subscription = cx.update(|window, cx| {
        window.subscribe(&area, cx, move |_, event: &DockEvent, _, _| {
            if matches!(event, DockEvent::LayoutChanged) {
                observed.set(observed.get() + 1);
            }
        })
    });

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_split_sizes(root, vec![px(100.), px(300.)], window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(events.get(), 1);
    let measured = cx.read(|cx| area.read(cx).splits[&root].entity.read(cx).sizes().clone());
    let share = measured[0].as_f32() / (measured[0].as_f32() + measured[1].as_f32());
    assert!((share - 0.25).abs() < 0.01, "measured {measured:?}");

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.set_split_sizes(root, vec![px(10.)], window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(events.get(), 1);
    let after = cx.read(|cx| area.read(cx).splits[&root].entity.read(cx).sizes().clone());
    assert_eq!(after, measured);
}

/// A slot given an explicit size keeps it on the frame after the first.
///
/// The layout is laid out once with a flexible sibling, and the flexible
/// slot's placeholder measurement used to drag the fixed one with it when
/// the container was first measured — the layout visibly jumped once,
/// then settled.
#[gpui::test]
fn an_explicit_slot_size_survives_the_first_layout_pass(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let sidebar = TestPanel::new("Sidebar", cx);
        let content = TestPanel::new("Content", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(sidebar), Some(px(200.)))
                    .child(DockLayout::tabs().panel(content), None),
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

    // Within a couple of pixels of what was asked for — the measured
    // value carries the frame's own rounding. The bug this pins made it
    // 587px.
    let fixed = sizes
        .first()
        .copied()
        .expect("the split has slots")
        .as_f32();
    assert!(
        (fixed - 200.).abs() <= 4.,
        "the fixed slot keeps its 200px instead of being rescaled by the \
             flexible sibling's placeholder, got {fixed}"
    );
}

#[gpui::test]
fn removing_a_non_tail_child_shifts_the_split_sizes_with_it(cx: &mut TestAppContext) {
    // `ResizableState` keeps the authoritative size on `panels[ix]`, so a
    // tail-truncating sync leaves the survivors of a non-tail removal
    // wearing their predecessors' widths.
    let log = log_of();
    let (area, cx) = setup(cx);
    let alpha = cx.update(|window, cx| {
        let alpha = TestPanel::logging("Alpha", &log, cx);
        let beta = TestPanel::logging("Beta", &log, cx);
        let gamma = TestPanel::logging("Gamma", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha.clone()), Some(px(100.)))
                    .child(DockLayout::tabs().panel(beta), Some(px(200.)))
                    .child(DockLayout::tabs().panel(gamma), Some(px(300.))),
                window,
                cx,
            );
        });
        alpha
    });

    let root = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .root()
            .id()
    });
    let split = cx.read(|cx| area.read(cx).splits.get(&root).unwrap().entity.clone());
    let sizes = |cx: &mut VisualTestContext| cx.read(|cx| split.read(cx).sizes().clone());

    // Absolute widths are `ResizableState`'s business — it redistributes
    // against the measured container — so what is asserted is which slot
    // disappeared, through the ratio the survivors keep.
    let before = sizes(cx);
    assert_eq!(before.len(), 3);
    let kept_if_correct = before[1] / before[2];
    let kept_if_truncated = before[0] / before[1];
    assert!(
        (kept_if_correct - kept_if_truncated).abs() > 0.1,
        "the fixture must be able to tell the two outcomes apart"
    );

    cx.update(|window, cx| area.update(cx, |area, cx| area.remove_panel(alpha, window, cx)));

    let after = sizes(cx);
    assert_eq!(after.len(), 2);
    assert!(
        (after[0] / after[1] - kept_if_correct).abs() < 0.01,
        "the survivors kept their own proportions: slot 0 was removed, not \
             the tail — got {after:?} from {before:?}"
    );
}

/// The pre-wrapped companion of `add_panel`, for a layer that hands base
/// its own handle. The panel it registers is the very handle it was
/// given, keyed by the id that handle reports.
#[gpui::test]
fn add_panel_view_registers_the_handle_it_was_given(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);

    let view = cx.update(|window, cx| {
        let view: Arc<dyn PanelView> = Arc::new(TestPanel::new("Alpha", cx));
        area.update(cx, |area, cx| {
            area.add_panel_view(view.clone(), DockPlacement::Center, None, window, cx)
        });
        view
    });
    cx.run_until_parked();

    let id = cx.read(|cx| view.panel_id(cx));
    assert!(
        cx.read(|cx| area
            .read(cx)
            .panel(id)
            .is_some_and(|stored| Arc::ptr_eq(stored, &view))),
        "the stored handle is the one that was handed over, under its own id"
    );
    assert!(!is_center_empty(&area, cx));
}

#[gpui::test]
fn active_index_restore_notifies_that_panel_only(cx: &mut TestAppContext) {
    let log = log_of();
    let (_area, _panels, cx) = one_group(&log, &["A", "B", "C"], Some(2), cx);
    cx.run_until_parked();

    assert_eq!(drain_active(&log), [("C", true)]);
}

#[gpui::test]
fn drag_active_panel_to_other_group_stays_silent_for_it(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, cx) = setup(cx);
    let a = cx.update(|window, cx| {
        let a = TestPanel::logging("A", &log, cx);
        let b = TestPanel::logging("B", &log, cx);
        let c = TestPanel::logging("C", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(a.clone()).panel(b), None)
                    .child(DockLayout::tabs().panel(c), None),
                window,
                cx,
            );
        });
        a
    });
    cx.run_until_parked();
    drain(&log);

    // A was already told `true`; becoming the target's displayed tab must
    // not repeat it.
    let destination = child_node(&area, 1, cx);
    move_panel_into(&area, panel_id_of(&a), destination, None, true, cx);

    // Two groups reconcile independently, so their deliveries interleave
    // in no guaranteed order; what is pinned is which ones happen.
    let seen = drain_active(&log);
    assert!(seen.contains(&("B", true)), "got {seen:?}");
    assert!(seen.contains(&("C", false)), "got {seen:?}");
    assert!(
        !seen.iter().any(|(name, _)| *name == "A"),
        "the moved panel was displayed before and after: {seen:?}"
    );
}

#[gpui::test]
fn drag_active_panel_to_background_slot_deactivates_it(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, cx) = setup(cx);
    let a = cx.update(|window, cx| {
        let a = TestPanel::logging("A", &log, cx);
        let c = TestPanel::logging("C", &log, cx);
        let d = TestPanel::logging("D", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(a.clone()), None)
                    .child(DockLayout::tabs().panel(c).panel(d), None),
                window,
                cx,
            );
        });
        a
    });
    cx.run_until_parked();
    drain(&log);

    // A was told `true` and becomes a background tab, so it gets one
    // `false`.
    let destination = child_node(&area, 1, cx);
    move_panel_into(&area, panel_id_of(&a), destination, None, false, cx);

    assert_eq!(drain_active(&log), [("A", false)]);
}
