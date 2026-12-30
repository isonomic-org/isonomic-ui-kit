use super::*;

#[test]
fn search_reads_text_and_source() {
    let item = MemoryItem::new("a", "Pays suppliers on Fridays", "March close");
    assert!(matches_search(&item, "friday"));
    assert!(matches_search(&item, "MARCH"));
    assert!(matches_search(&item, "  "));
    assert!(!matches_search(&item, "payroll"));
}

#[test]
fn scopes_count_in_first_seen_order() {
    let items = [
        MemoryItem::new("a", "A", "x").scope("Team"),
        MemoryItem::new("b", "B", "x"),
        MemoryItem::new("c", "C", "x").scope("Me"),
        MemoryItem::new("d", "D", "x").scope("Team"),
    ];
    assert_eq!(
        scopes_of(&items),
        [("Team".into(), 2), ("Me".into(), 1)] as [(SharedString, usize); 2]
    );
    assert!(scopes_of(&items[1..2]).is_empty());
}

#[test]
fn edit_keys_save_and_cancel() {
    assert_eq!(edit_key("escape", false), Some(EditKey::Cancel));
    assert_eq!(edit_key("enter", true), Some(EditKey::Save));
    assert_eq!(edit_key("enter", false), Some(EditKey::Save));
    assert_eq!(edit_key("a", true), None);
    assert_eq!(edit_key_with_shift("enter", true, false), None);
    assert_eq!(
        edit_key_with_shift("enter", true, true),
        Some(EditKey::Save)
    );
}

#[test]
fn leaving_rows_stay_where_they_were() {
    let item = |id: &str| MemoryItem::new(id, id, "");
    let ids = |rows: Vec<(MemoryItem, bool)>| {
        rows.into_iter()
            .map(|(i, leaving)| format!("{}{}", i.id, if leaving { "-" } else { "" }))
            .collect::<Vec<_>>()
    };
    let previous = [item("a"), item("b"), item("c"), item("d")];
    let leaving: HashSet<SharedString> = ["a".into(), "c".into()].into_iter().collect();
    let shown = [item("b"), item("d"), item("e")];
    assert_eq!(
        ids(rows_with_leaving(&previous, &shown, &leaving)),
        ["a-", "b", "c-", "d", "e"]
    );
    // Nothing leaving: just the shown rows.
    assert_eq!(
        ids(rows_with_leaving(&previous, &shown, &HashSet::new())),
        ["b", "d", "e"]
    );
}

#[test]
fn rows_say_scope_and_state() {
    let item = MemoryItem::new("a", "Year end is December", "Setup")
        .scope("Workspace")
        .paused(true);
    assert_eq!(
        memory_words(&item),
        "Year end is December, for Workspace, paused"
    );
    assert_eq!(memory_words(&MemoryItem::new("b", "Hi", "x")), "Hi");
    let pinned = MemoryItem::new("c", "Hi", "x").pinned(true).fresh(true);
    assert_eq!(memory_words(&pinned), "Hi, pinned, new");
}

#[test]
fn the_count_agrees_with_its_number() {
    assert_eq!(count_words(1), "memory");
    assert_eq!(count_words(0), "memories");
    assert_eq!(count_words(12), "memories");
}

struct Page(Entity<MemoryManagerPanel>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(806.)).h(px(600.)).child(self.0.clone())
    }
}

fn page(
    cx: &mut isonomic_ui::TestAppContext,
    make: impl FnOnce(MemoryManagerPanel) -> MemoryManagerPanel + 'static,
) -> (
    Entity<MemoryManagerPanel>,
    &mut isonomic_ui::VisualTestContext,
) {
    cx.update(isonomic_ui::init);
    let (page, cx) = cx.add_window_view(|window, cx| {
        let items = vec![
            MemoryItem::new("a", "Year end is December", "Setup").scope("Business"),
            MemoryItem::new("b", "Maya approves", "Approvals").scope("About you"),
        ];
        Page(cx.new(|cx| make(MemoryManagerPanel::new(items, window, cx))))
    });
    let panel = page.read_with(cx, |page, _| page.0.clone());
    (panel, cx)
}

fn events(
    panel: &Entity<MemoryManagerPanel>,
    cx: &mut isonomic_ui::VisualTestContext,
) -> Rc<RefCell<Vec<MemoryEvent>>> {
    let seen: Rc<RefCell<Vec<MemoryEvent>>> = Rc::default();
    let sink = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(panel, move |_, event: &MemoryEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
    });
    seen
}

#[isonomic_ui::test]
fn the_switch_and_new_memory_row_can_be_hidden(cx: &mut isonomic_ui::TestAppContext) {
    let (panel, cx) = page(cx, |panel| panel.in_use_switch(false).add_row(false));
    panel.read_with(cx, |panel, _| {
        assert!(!panel.show_in_use);
        assert!(!panel.show_add);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Shown again later, both draw.
    panel.update(cx, |panel, cx| {
        panel.set_in_use_switch(true, cx);
        panel.set_add_row(true, cx);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    panel.read_with(cx, |panel, _| assert!(panel.show_in_use && panel.show_add));
}

#[isonomic_ui::test]
fn closing_the_new_memory_field_keeps_the_focus_on_what_is_drawn(
    cx: &mut isonomic_ui::TestAppContext,
) {
    let (panel, cx) = page(cx, |panel| panel);
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.focus_after_adding(), &panel.add_focus)
    });
    panel.update(cx, |panel, cx| panel.set_add_row(false, cx));
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.focus_after_adding(), &panel.focus)
    });
}

#[isonomic_ui::test]
fn the_switch_and_a_typed_memory_reach_the_owner(cx: &mut isonomic_ui::TestAppContext) {
    let (panel, cx) = page(cx, |panel| panel);
    let seen = events(&panel, cx);
    panel.update(cx, |panel, cx| panel.turn_in_use(false, cx));
    panel.read_with(cx, |panel, _| assert!(!panel.in_use));
    // The page's own button opens the field, with the row hidden too.
    panel.update_in(cx, |panel, window, cx| {
        panel.set_add_row(false, cx);
        panel.set_scope(Some("About you".into()), cx);
        panel.open_new_memory(window, cx);
    });
    let field = panel.read_with(cx, |panel, _| {
        panel.adding.as_ref().map(|(field, _)| field.clone())
    });
    let field = field.expect("the field opens");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    field.update_in(cx, |field, window, cx| {
        field.set_value("Likes short replies", window, cx);
        cx.emit(InputEvent::PressEnter {
            secondary: false,
            shift: false,
        });
    });
    cx.run_until_parked();
    assert_eq!(
        *seen.borrow(),
        [
            MemoryEvent::Used(false),
            MemoryEvent::Added {
                text: "Likes short replies".into(),
                scope: Some("About you".into()),
            },
        ]
    );
}

#[isonomic_ui::test]
fn a_bare_panel_draws_without_its_own_chrome(cx: &mut isonomic_ui::TestAppContext) {
    let (panel, cx) = page(cx, |panel| {
        panel
            .bare(true)
            .toolbar(false)
            .footer(false)
            .in_use_switch(false)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The page's own search drives the list.
    panel.update_in(cx, |panel, window, cx| panel.set_query("maya", window, cx));
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.search.read(cx).value().as_str(), "maya");
        assert!(panel.bare && !panel.show_toolbar && !panel.show_footer);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[isonomic_ui::test]
fn dismissing_a_refusal_keeps_the_filtered_draft_and_restores_counts(
    cx: &mut isonomic_ui::TestAppContext,
) {
    use isonomic_ui::test::TestWindowExt as _;

    let (panel, cx) = page(cx, |panel| panel.bare(true).footer(false));
    let seen = events(&panel, cx);
    let retained = vec![
        MemoryItem::new("b", "Window shades", "Setup").scope("About you"),
        MemoryItem::new("c", "Desk", "Setup").scope("About you"),
    ];
    let editor = panel.update_in(cx, |panel, window, cx| {
        window.activate_window();
        panel.remove(&"a".into(), cx);
        let mut reserved = retained.clone();
        reserved.push(MemoryItem::new("a", "", ""));
        panel.set_items(reserved, cx);
        panel.set_scope(Some("About you".into()), cx);
        panel.set_query("Window", window, cx);
        panel.start_edit(&"b".into(), window, cx);
        panel.editing.as_ref().unwrap().1.clone()
    });
    editor.update_in(cx, |field, window, cx| {
        field.set_value("Window blinds", window, cx)
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(editor.focus_handle(cx).is_focused(window));
        assert!(window.try_find("memory-undo").is_none());
    });
    panel.update(cx, |panel, cx| {
        assert_eq!(panel.items.len(), 3);
        panel.dismiss_removal("a", cx);
        assert!(panel.removed.is_none());
        assert!(panel._undo_timer.is_none());
        assert_eq!(
            panel.items.len(),
            3,
            "only the owner releases the reservation"
        );
        panel.set_items(retained, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let panel = panel.read(cx);
        assert_eq!(panel.items.len(), 2);
        assert_eq!(
            scopes_of(&panel.items),
            [(SharedString::from("About you"), 2usize)]
        );
        assert_eq!(panel.scope.as_deref(), Some("About you"));
        assert_eq!(panel.edit_scope.as_deref(), Some("About you"));
        assert_eq!(panel.search.read(cx).value().as_str(), "Window");
        let (id, field) = panel.editing.as_ref().expect("still editing");
        assert_eq!(id.as_ref(), "b");
        assert_eq!(field.entity_id(), editor.entity_id());
        assert_eq!(field.read(cx).value().as_str(), "Window blinds");
        assert!(field.focus_handle(cx).is_focused(window));
        assert!(window.try_find("memory-undo").is_none());
    });
    assert_eq!(*seen.borrow(), [MemoryEvent::Removed("a".into())]);
}

#[isonomic_ui::test]
fn a_late_refusal_and_cancelled_timer_leave_a_newer_undo_alone(
    cx: &mut isonomic_ui::TestAppContext,
) {
    use isonomic_ui::test::TestWindowExt as _;

    let (panel, cx) = page(cx, |panel| panel.footer(false));
    let seen = events(&panel, cx);
    panel.update(cx, |panel, cx| panel.remove(&"a".into(), cx));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(2));
    panel.update(cx, |panel, cx| {
        panel.dismiss_removal("a", cx);
        panel.remove(&"b".into(), cx);
        panel.set_items(vec![panel.items[0].clone()], cx);
        panel.dismiss_removal("a", cx);
        assert_eq!(panel.removed.as_ref().unwrap().id.as_ref(), "b");
        assert!(panel._undo_timer.is_some());
    });
    cx.run_until_parked();
    // Past the first deadline but still inside the second undo window.
    cx.executor()
        .advance_clock(UNDO_WINDOW - Duration::from_secs(1));
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find("memory-undo").is_some());
    });
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    panel.update(cx, |panel, cx| {
        assert!(panel.removed.is_none());
        panel.dismiss_removal("b", cx);
        assert_eq!(panel.items.len(), 1);
    });
    assert_eq!(
        *seen.borrow(),
        [
            MemoryEvent::Removed("a".into()),
            MemoryEvent::Removed("b".into()),
        ]
    );
}
