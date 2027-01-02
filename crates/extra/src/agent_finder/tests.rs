use super::*;

fn run() -> Vec<FinderAgent> {
    vec![
        FinderAgent::new("planner", "Planner")
            .status(FinderStatus::Running)
            .child(FinderAgent::new("research", "Researcher").status(FinderStatus::Done))
            .child(FinderAgent::new("spec", "Spec Writer").status(FinderStatus::Done))
            .file(FinderFile::new("plan", "Release plan.pdf"))
            .file(FinderFile::new("issue", "BIL-482.json")),
        FinderAgent::new("writer", "Writer")
            .status(FinderStatus::Waiting)
            .child(FinderAgent::new("a", "A"))
            .child(FinderAgent::new("b", "B"))
            .file(FinderFile::new("log", "staging-login.log").failed(true)),
        FinderAgent::new("release", "Release"),
    ]
}

#[test]
fn icon_tracks_and_arrow_navigation_share_the_available_width() {
    for (width, details, columns) in [(328., false, 3), (736., false, 6), (900., true, 6)] {
        let grid = FinderGrid::new(px(width));
        assert_eq!(grid.details, details);
        assert_eq!(grid.columns, columns);
        let reserved = if details { DETAILS_WIDTH } else { 0. };
        assert!(grid.cell * columns as f32 + 2. * grid.inset <= width - reserved);
        assert_eq!(grid_step(Some(0), 12, grid.columns, "down"), Some(columns));
    }
}

#[test]
fn folders_say_what_they_hold() {
    let agents = run();
    assert_eq!(holds(&agents[0]), "2 subagents, 2 documents");
    assert_eq!(holds(&agents[1]), "2 subagents, 1 document");
    assert_eq!(holds(&agents[2]), "Empty");
}

#[test]
fn items_are_read_with_their_state() {
    let agents = run();
    assert_eq!(
        agent_name(&agents[1]),
        "Writer, Waiting, 2 subagents, 1 document"
    );
    assert_eq!(agent_name(&agents[2]), "Release");
    assert_eq!(
        file_name(&agents[1].files[0]),
        "staging-login.log, Log file, failed"
    );
}

#[test]
fn the_count_names_what_runs() {
    let agents = run();
    assert_eq!(count_line(&agents, 0), "3 items, 1 running");
    assert_eq!(count_line(&agents[0].children, 2), "4 items");
    assert_eq!(count_line(&[], 1), "1 item");
}

#[test]
fn kinds_come_from_the_extension() {
    assert_eq!(kind_for("Release plan.pdf").as_ref(), "PDF document");
    assert_eq!(kind_for("BIL-482.JSON").as_ref(), "JSON file");
    assert_eq!(kind_for("notes").as_ref(), "Document");
    assert_eq!(kind_for("dump.bin").as_ref(), "BIN file");
}

#[test]
fn tokens_read_with_separators_and_shorten_when_huge() {
    assert_eq!(format_tokens(912), "912");
    assert_eq!(format_tokens(18_240), "18,240");
    assert_eq!(format_tokens(1_204_311), "1,204,311");
    assert_eq!(format_tokens(48_000_000), "48.0M");
    assert_eq!(format_tokens(2_400_000_000), "2.4B");
}

#[test]
fn arrows_move_through_the_grid() {
    assert_eq!(grid_step(None, 6, 5, "down"), Some(0));
    assert_eq!(grid_step(Some(0), 6, 5, "right"), Some(1));
    assert_eq!(grid_step(Some(0), 6, 5, "left"), None);
    assert_eq!(grid_step(Some(1), 6, 5, "down"), None);
    assert_eq!(grid_step(Some(0), 6, 5, "down"), Some(5));
    assert_eq!(grid_step(Some(5), 6, 5, "up"), Some(0));
    assert_eq!(grid_step(Some(2), 6, 5, "end"), Some(5));
    assert_eq!(grid_step(Some(2), 0, 5, "end"), None);
}

#[test]
fn the_list_opens_folders_in_place() {
    let agents = run();
    let mut open = HashSet::new();
    let mut rows = Vec::new();
    list_rows(&agents, &[], &open, 0, None, &mut rows);
    assert_eq!(rows.len(), 3);
    open.insert(SharedString::from("planner"));
    rows.clear();
    list_rows(&agents, &[], &open, 0, None, &mut rows);
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[1].depth, 1);
    assert_eq!(rows[1].parent.as_deref(), Some("planner"));
    assert_eq!(rows[3].item, FinderItem::File("plan".into()));
}

#[test]
fn search_looks_through_the_whole_run() {
    let run = run();
    let name = run[0].name.to_lowercase();
    let (agents, _) = search_run(&run, &name);
    assert_eq!(agents[0].id, run[0].id);
    let (agents, files) = search_run(&run, "no such name");
    assert!(agents.is_empty() && files.is_empty());
    assert!(run_totals(&run).0 >= run.len());
}

#[isonomic_ui::test]
fn tab_reaches_the_view_toolbar_before_grid_navigation(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::test::TestWindowExt as _;
    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (finder, cx) = cx.add_window_view(|_, cx| AgentFinder::new("Run", run(), cx));
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
        window.press("right", cx);
        assert_eq!(finder.read(cx).view, FinderView::List);
        assert!(finder.read(cx).selected().is_none());
        window.press("space", cx);
        assert_eq!(finder.read(cx).view, FinderView::Icons);
        assert!(finder.read(cx).selected().is_none());
        finder.read(cx).focus.clone().focus(window, cx);
        window.press("right", cx);
        assert!(finder.read(cx).selected().is_some());
    });
}

#[isonomic_ui::test]
fn a_click_selects_the_item_and_only_empty_space_clears_it(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::test::TestWindowExt as _;
    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (finder, cx) = cx.add_window_view(|_, cx| AgentFinder::new("Run", run(), cx));
    cx.update(|window, cx| {
        let planner = FinderItem::Agent("planner".into());
        for (view, id) in [
            (FinderView::Icons, "finder-icon-planner"),
            (FinderView::List, "finder-row-planner"),
        ] {
            finder.update(cx, |finder, cx| finder.set_view(view, cx));
            window.click(id, cx);
            assert_eq!(finder.read(cx).selected(), Some(&planner));
            assert!(finder.read(cx).focus.is_focused(window));

            // Below the items and above the path bar.
            let height = window.find("agent-finder").bounds().size.height;
            window.click_at(
                "agent-finder",
                isonomic_ui::point(px(32.), height - px(40.)),
                cx,
            );
            assert!(finder.read(cx).selected().is_none());
        }

        window.double_click("finder-row-planner", cx);
        assert_eq!(finder.read(cx).path, [SharedString::from("planner")]);
        assert!(finder.read(cx).selected().is_some());
    });
}
