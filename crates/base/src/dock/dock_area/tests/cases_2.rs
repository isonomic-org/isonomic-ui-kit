use super::*;

#[gpui::test]
fn a_dock_carries_its_own_tree_and_survives_a_round_trip(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        area.update(cx, |area, cx| {
            area.set_center(DockLayout::tabs().panel(alpha), window, cx);
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(beta),
                window,
                cx,
            );
        });
    });

    // Node ids are globally allocated, so the center and the dock never
    // claim the same entity-cache slot.
    //
    // Comparing the two *roots* would not pin this: under a per-tree
    // counter the center's root is minted after its tab group and the
    // dock's is not, so the roots differ anyway. The collision is between
    // the two trees' tab-group nodes, and the property the cache actually
    // depends on is that no id is shared at all.
    let center_ids = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .node_ids()
    });
    let dock_ids = cx.read(|cx| {
        area.read(cx)
            .layout(DockPlacement::Left)
            .unwrap()
            .node_ids()
    });
    assert!(!center_ids.is_empty() && !dock_ids.is_empty());
    assert!(
        center_ids.iter().all(|id| !dock_ids.contains(id)),
        "every tree in one area must draw from one id space: \
             center {center_ids:?} vs left {dock_ids:?}"
    );

    let state = cx.read(|cx| area.read(cx).dump(cx));
    let left = state.left_dock.clone().expect("the left dock is written");
    assert_eq!(left.placement(), DockPlacement::Left);
    assert!(left.open());
    assert_eq!(left.panel().children[0].panel_name, "Beta");
    assert!(state.right_dock.is_none());
}

#[gpui::test]
fn a_groups_close_intent_reaches_the_tree(cx: &mut TestAppContext) {
    // Nothing else here proves `DockArea` subscribes to `TabGroupEvent`
    // at all: a group reports intents and does nothing itself, so an
    // unsubscribed area is a dock region that silently does nothing.
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    let node = child_node(&area, 0, cx);
    let alpha_id = panel_id_of(&alpha);
    cx.update(|_, cx| {
        let group = area.read(cx).groups.get(&node).unwrap().entity.clone();
        group.update(cx, |group, cx| group.close_panel(alpha_id, cx));
    });
    cx.run_until_parked();

    assert!(
        cx.read(|cx| area
            .read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .find_panel_node(alpha_id))
            .is_none(),
        "the close intent was applied to the tree"
    );
    assert!(drain(&log).contains(&("Alpha", PanelSignal::Removed)));
}

#[gpui::test]
fn replacing_the_center_tells_the_panels_that_left(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    cx.update(|window, cx| {
        let gamma = TestPanel::new("Gamma", cx);
        area.update(cx, |area, cx| {
            area.set_center(DockLayout::tabs().panel(gamma), window, cx)
        });
    });
    cx.run_until_parked();

    let seen = drain(&log);
    assert!(seen.contains(&("Alpha", PanelSignal::Removed)));
    assert!(seen.contains(&("Beta", PanelSignal::Removed)));
}

#[gpui::test]
fn closing_a_zoomed_panel_clears_the_zoom(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();

    let node = child_node(&area, 0, cx);
    cx.update(|window, cx| area.update(cx, |area, cx| area.set_zoomed_in(node, window, cx)));
    assert!(cx.read(|cx| area.read(cx).is_zoomed()));

    cx.update(|window, cx| {
        area.update(cx, |area, cx| area.remove_panel(alpha.clone(), window, cx))
    });

    assert!(
        !cx.read(|cx| area.read(cx).is_zoomed()),
        "a zoomed panel that left the dock must not keep filling it"
    );
}

/// A panel no builder answers for becomes the skin's placeholder rather
/// than base's draw-nothing one, so the "unknown panel" message the old
/// `InvalidPanel` drew has somewhere to live.
#[gpui::test]
fn an_unbuildable_panel_becomes_the_skins_placeholder(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let _ = crate::Theme::global_mut(cx);
    });
    let asked: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let skin = Rc::new(PlaceholderSkin {
        asked: asked.clone(),
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("test-dock", None, window, cx).with_renderer(skin)
    });

    // Nothing is registered, so the round trip cannot rebuild this panel.
    cx.update(|window, cx| {
        let ghost = TestPanel::new("Ghost", cx);
        area.update(cx, |area, cx| {
            area.set_center(DockLayout::tabs().panel(ghost), window, cx)
        });
    });
    let state = cx.read(|cx| area.read(cx).dump(cx));
    cx.update(|window, cx| area.update(cx, |area, cx| area.load(state, window, cx).unwrap()));
    cx.run_until_parked();

    assert_eq!(*asked.borrow(), vec!["Ghost".to_string()]);
    assert_eq!(
        cx.read(|cx| area
            .read(cx)
            .panels
            .values()
            .map(|panel| panel.panel_name(cx))
            .collect::<Vec<_>>()),
        vec!["SkinPlaceholder"],
        "base installed the skin's placeholder, not its own"
    );
    assert_eq!(
        cx.read(|cx| area.read(cx).dump(cx)).center.children[0].children[0].panel_name,
        "Ghost",
        "and the unknown panel still survives the next save"
    );
}

#[gpui::test]
fn an_all_hidden_container_reports_itself_invisible(cx: &mut TestAppContext) {
    // What the old `StackPanel::render` asked of each slot before hiding
    // it. `render_node` feeds this straight to `resizable_panel().visible`.
    let (area, cx) = setup(cx);
    let beta = cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        let beta = TestPanel::new("Beta", cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), None)
                    .child(DockLayout::tabs().panel(beta.clone()), None),
                window,
                cx,
            );
        });
        beta
    });

    let visible = |ix: usize, cx: &mut VisualTestContext| {
        let node = child_node(&area, ix, cx);
        cx.read(|cx| {
            let area = area.read(cx);
            let tree = area.layout(DockPlacement::Center).unwrap();
            area.is_node_visible(tree.find_node(node).unwrap(), cx)
        })
    };

    assert!(visible(0, cx) && visible(1, cx));

    cx.update(|_, cx| beta.update(cx, |beta, cx| beta.set_visible(false, cx)));

    assert!(visible(0, cx), "the visible group still holds its slot");
    assert!(
        !visible(1, cx),
        "a group whose every panel is hidden must give its slot up"
    );
}

#[gpui::test]
fn a_locked_area_seals_its_groups(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();

    let node = child_node(&area, 0, cx);
    let group = cx.read(|cx| area.read(cx).groups.get(&node).unwrap().entity.clone());
    assert!(
        cx.read(|cx| group.read(cx).is_closable(cx)),
        "an unlocked group's panel can be closed"
    );

    cx.update(|window, cx| area.update(cx, |area, cx| area.set_locked(true, window, cx)));

    assert!(
        !cx.read(|cx| group.read(cx).is_closable(cx)),
        "the lock reaches every group through the constraints push"
    );
}

// The tests below were ported from `crates/component/src/dock/tab_panel.rs` when
// the dock skin was rebuilt on this crate. They are the surviving record
// of the `is_empty` semantics and the documented `set_active` contract.

/// An empty `StackPanel` used to dump as `PanelInfo::Panel`, the
/// `PanelState` default, so restoring looked it up in `PanelRegistry` and
/// failed.
#[gpui::test]
fn empty_center_round_trips_as_a_stack(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    let center = cx.read(|cx| area.read(cx).dump(cx).center);

    assert_eq!(center.panel_name, "StackPanel");
    assert!(
        matches!(center.info, PanelInfo::Stack { .. }),
        "got {:?}",
        center.info
    );
}

#[gpui::test]
fn fresh_center_is_empty(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);

    assert!(
        is_center_empty(&area, cx),
        "DockArea::new starts with an empty split centre"
    );
}

#[gpui::test]
fn center_holding_a_tab_group_is_not_empty(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();

    assert!(!is_center_empty(&area, cx));
}

/// The tree still lists the group's node here until the last panel goes,
/// so anything reading node counts rather than panels would report
/// non-empty.
#[gpui::test]
fn center_is_empty_again_once_every_panel_is_removed(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();

    for panel in panels {
        cx.update(|window, cx| {
            area.update(cx, |area, cx| area.remove_panel(panel.clone(), window, cx))
        });
    }
    cx.run_until_parked();

    assert!(is_center_empty(&area, cx));
}

#[gpui::test]
fn center_is_not_empty_after_adding_to_a_tab_group(cx: &mut TestAppContext) {
    let (area, cx) = setup(cx);
    assert!(is_center_empty(&area, cx));

    cx.update(|window, cx| {
        let alpha = TestPanel::new("Alpha", cx);
        area.update(cx, |area, cx| {
            area.add_panel(alpha, DockPlacement::Center, None, window, cx)
        });
    });
    cx.run_until_parked();

    assert!(!is_center_empty(&area, cx));
}

/// Rendering skips invisible panels, so a centre holding only hidden ones
/// draws nothing and counts as empty.
#[gpui::test]
fn center_holding_only_hidden_panels_is_empty(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();
    assert!(!is_center_empty(&area, cx));

    cx.update(|_, cx| {
        for panel in &panels {
            panel.update(cx, |panel, cx| panel.set_visible(false, cx));
        }
    });
    cx.run_until_parked();

    assert_eq!(
        cx.read(|cx| area
            .read(cx)
            .layout(DockPlacement::Center)
            .unwrap()
            .panels()
            .count()),
        2,
        "hiding a panel does not remove it from the tab group"
    );
    assert!(is_center_empty(&area, cx));
}

#[gpui::test]
fn single_panel_group_receives_initial_active(cx: &mut TestAppContext) {
    let log = log_of();
    let (_area, _panels, cx) = one_group(&log, &["A"], None, cx);
    cx.run_until_parked();

    assert_eq!(drain_active(&log), [("A", true)]);
}

#[gpui::test]
fn multi_tab_construction_notifies_only_displayed_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (_area, _panels, cx) = one_group(&log, &["A", "B", "C"], None, cx);
    cx.run_until_parked();

    // No false-then-true flip on A, no duplicate true, B/C silent.
    assert_eq!(drain_active(&log), [("A", true)]);
}

#[gpui::test]
fn switching_tabs_sends_false_then_true(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _panels, cx) = one_group(&log, &["A", "B"], None, cx);
    cx.run_until_parked();
    drain(&log);

    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| group.update(cx, |group, cx| group.select_tab(1, window, cx)));
    cx.run_until_parked();

    assert_eq!(drain_active(&log), [("A", false), ("B", true)]);
}

#[gpui::test]
fn removing_before_active_keeps_displayed_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, panels, cx) = one_group(&log, &["A", "B", "C"], None, cx);
    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| group.update(cx, |group, cx| group.select_tab(1, window, cx)));
    cx.run_until_parked();
    drain(&log);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.remove_panel(panels[0].clone(), window, cx)
        })
    });
    cx.run_until_parked();

    assert_eq!(drain_active(&log), []);
    assert_eq!(cx.read(|cx| group.read(cx).active_ix()), 0);
    assert_eq!(
        cx.read(|cx| group.read(cx).panels()[0].panel_id(cx)),
        panel_id_of(&panels[1]),
        "the same panel is still displayed, at its new index"
    );
}

/// Collapsing is now a dock closing, which is what
/// `TabGroupConstraints::collapsed` carries.
#[gpui::test]
fn collapse_and_expand_notify_active_panel(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, cx) = setup(cx);
    cx.update(|window, cx| {
        let a = TestPanel::logging("A", &log, cx);
        let b = TestPanel::logging("B", &log, cx);
        area.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(a).panel(b),
                window,
                cx,
            );
        });
    });
    cx.run_until_parked();
    drain(&log);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Left, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(drain_active(&log), [("A", false)]);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Left, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(drain_active(&log), [("A", true)]);
}

#[gpui::test]
fn background_add_is_silent_but_first_panel_is_not(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, cx) = setup(cx);
    let d = cx.update(|window, cx| {
        let a = TestPanel::logging("A", &log, cx);
        let b = TestPanel::logging("B", &log, cx);
        let c = TestPanel::logging("C", &log, cx);
        let d = TestPanel::logging("D", &log, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(a).panel(b), None)
                    .child(DockLayout::tabs().panel(c).panel(d.clone()), None),
                window,
                cx,
            );
        });
        d
    });
    cx.run_until_parked();
    drain(&log);

    // D is a background tab in its own group and arrives as a background
    // tab in the other one, so nothing changes for anybody.
    let destination = child_node(&area, 0, cx);
    move_panel_into(&area, panel_id_of(&d), destination, None, false, cx);
    assert_eq!(drain_active(&log), []);

    // The first panel of a region that had none is displayed regardless,
    // so it must be told.
    cx.update(|window, cx| {
        let e = TestPanel::logging("E", &log, cx);
        area.update(cx, |area, cx| {
            area.add_panel(e, DockPlacement::Left, None, window, cx)
        });
    });
    cx.run_until_parked();
    assert_eq!(drain_active(&log), [("E", true)]);
}

/// The area's zoom and the container's own flag are written together, so
/// neither can be left believing something the other does not.
///
/// A group left flagged zoomed reports itself locked for good, and a
/// locked group refuses every drop.
#[gpui::test]
fn clearing_the_zoom_from_outside_puts_the_groups_own_flag_back(cx: &mut TestAppContext) {
    let log = log_of();
    let (area, _alpha, cx) = two_groups(&log, cx);
    cx.run_until_parked();
    drain(&log);

    let node = child_node(&area, 0, cx);
    let group = group_of(&area, 0, cx);
    cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| area.read(cx).zoomed_group()), Some(node));
    assert!(cx.read(|cx| group.read(cx).is_zoomed()));
    assert_eq!(
        zoom_signals(&log),
        vec![("Alpha", PanelSignal::Zoomed(true))]
    );

    cx.update(|window, cx| area.update(cx, |area, cx| area.set_zoomed_out(window, cx)));
    cx.run_until_parked();

    assert!(!cx.read(|cx| area.read(cx).is_zoomed()));
    assert!(
        !cx.read(|cx| group.read(cx).is_zoomed()),
        "a group left flagged zoomed would stay locked and refuse every drop"
    );
    assert!(
        cx.read(|cx| group.read(cx).context(cx).is_droppable()),
        "and the lock the zoom imposed is lifted with it"
    );
    assert_eq!(
        zoom_signals(&log),
        vec![("Alpha", PanelSignal::Zoomed(false))],
        "the panel hears the zoom end too, not just the group"
    );
}
