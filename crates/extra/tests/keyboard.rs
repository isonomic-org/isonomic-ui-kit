// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard reach for extra components, checked in a headless window.

#[path = "keyboard/card_focus.rs"]
mod card_focus;
#[path = "keyboard/composer.rs"]
mod composer;
#[path = "keyboard/page_navigator.rs"]
mod page_navigator;
#[path = "keyboard/task_board.rs"]
mod task_board;
#[path = "keyboard/usage_meter.rs"]
mod usage_meter;
use isonomic_ui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point, Render, Role,
    Styled as _, TestAppContext, Window, WindowBounds, WindowHandle, WindowOptions,
    base::Root,
    div, px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use isonomic_ui_extra::{
    inline_diff_review::InlineDiffReview,
    sortable_table::{SortableTable, TableColumn, TableRow},
};

struct DiffHarness;

impl Render for DiffHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            InlineDiffReview::new("review", "pay in thirty days", "pay in 30 days")
                .title("Edits to the reminder"),
        )
    }
}

fn open(cx: &mut TestAppContext) -> WindowHandle<Root> {
    open_view(cx, |cx| cx.new(|_| DiffHarness))
}

fn open_view<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut isonomic_ui::App) -> Entity<V> + 'static,
) -> WindowHandle<Root> {
    cx.update(isonomic_ui::init);
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(800.), px(400.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| build(cx),
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    })
}

fn open_window_with<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut isonomic_ui::App) -> Entity<V> + 'static,
) -> WindowHandle<Root> {
    cx.update(isonomic_ui::init);
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(1000.), px(700.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            build,
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    })
}

#[isonomic_ui::test]
fn tab_reaches_the_diff_paragraph_and_it_is_named(cx: &mut TestAppContext) {
    let window = open(cx);
    let label = "Edits to the reminder, 1 of 1 changes left";
    // Start inside the window's focus chain, as a click on the window would.
    cx.update_window(window.into(), |_, window, cx| window.focus_next(cx))
        .unwrap();
    let mut reached = false;
    for _ in 0..6 {
        cx.update_window(window.into(), |_, window, cx| window.press("tab", cx))
            .unwrap();
        cx.run_until_parked();
        reached = cx
            .update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.try_find_by_label(label).and_then(|e| e.focused()) == Some(true)
            })
            .unwrap();
        if reached {
            break;
        }
    }
    assert!(reached, "Tab never focused the paragraph");

    cx.update_window(window.into(), |_, window, cx| {
        let paragraph = window.find_by_label(label);
        assert_eq!(paragraph.role(), Some(Role::Group));
        window.press("a", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Edits to the reminder, 0 of 1 changes left")
                .is_some(),
            "A accepts the current change"
        );
    })
    .unwrap();
}

struct TwoChanges;

impl Render for TwoChanges {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            InlineDiffReview::new(
                "two",
                "pay in thirty days by bank transfer please",
                "pay in 30 days by bank card please",
            )
            .title("Two edits"),
        )
    }
}

#[isonomic_ui::test]
fn enter_on_reject_rejects_that_change_and_no_other(cx: &mut TestAppContext) {
    let window = open_view(cx, |cx| cx.new(|_| TwoChanges));
    cx.update_window(window.into(), |_, window, cx| window.focus_next(cx))
        .unwrap();
    let mut reached = false;
    for _ in 0..12 {
        reached = cx
            .update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window
                    .try_find_by_label("Reject change 1 of 2")
                    .and_then(|e| e.focused())
                    == Some(true)
            })
            .unwrap();
        if reached {
            break;
        }
        cx.update_window(window.into(), |_, window, cx| window.press("tab", cx))
            .unwrap();
        cx.run_until_parked();
    }
    assert!(reached, "Tab never focused Reject");
    cx.update_window(window.into(), |_, window, cx| window.press("enter", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Two edits, 1 of 2 changes left")
                .is_some(),
            "one press decides one change"
        );
    })
    .unwrap();
}

/// Owns the sort, as a page would, and flips it when a header asks.
struct TableHarness {
    sort: Option<(usize, bool)>,
}

impl Render for TableHarness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        div().size_full().p_4().child(
            SortableTable::new(
                "bills",
                vec![TableColumn::text("Supplier"), TableColumn::number("Amount")],
                vec![
                    TableRow::new("a", vec!["Paper Co", "40.00"]),
                    TableRow::new("b", vec!["Ink Ltd", "12.50"]),
                ],
            )
            .sort(self.sort)
            .on_sort(move |col, _, cx| {
                this.update(cx, |this, cx| {
                    this.sort = match this.sort {
                        Some((c, asc)) if c == col => Some((col, !asc)),
                        _ => Some((col, true)),
                    };
                    cx.notify();
                })
            }),
        )
    }
}

#[isonomic_ui::test]
fn tab_reaches_a_column_header_and_enter_sorts_it(cx: &mut TestAppContext) {
    let window = open_view(cx, |cx| cx.new(|_| TableHarness { sort: None }));
    cx.update_window(window.into(), |_, window, cx| window.focus_next(cx))
        .unwrap();
    let mut reached = false;
    for _ in 0..6 {
        reached = cx
            .update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window
                    .try_find_by_label("Supplier, not sorted")
                    .and_then(|e| e.focused())
                    == Some(true)
            })
            .unwrap();
        if reached {
            break;
        }
        cx.update_window(window.into(), |_, window, cx| window.press("tab", cx))
            .unwrap();
        cx.run_until_parked();
    }
    assert!(reached, "Tab never focused the Supplier header");

    for (key, expected) in [
        ("enter", "Supplier, sorted up"),
        ("space", "Supplier, sorted down"),
    ] {
        cx.update_window(window.into(), |_, window, cx| window.press(key, cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let header = window.find_by_label(expected);
            assert_eq!(header.role(), Some(Role::ColumnHeader));
            assert_eq!(
                header.focused(),
                Some(true),
                "{key} keeps focus on the header"
            );
        })
        .unwrap();
    }
}

struct FinderHarness {
    finder: Entity<isonomic_ui_extra::agent_finder::AgentFinder>,
}

impl Render for FinderHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.finder.clone())
    }
}

#[isonomic_ui::test]
fn the_finder_opens_folders_and_quick_looks_documents_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::agent_finder::{AgentFinder, FinderAgent, FinderFile};

    let finder_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = finder_slot.clone();
    let window = open_view(cx, move |cx| {
        let finder = cx.new(|cx| {
            AgentFinder::new(
                "Q3 close",
                vec![
                    FinderAgent::new("planner", "Planner")
                        .child(FinderAgent::new("researcher", "Researcher"))
                        .file(
                            FinderFile::new("checklist", "Close checklist.pdf")
                                .exchange("{}", "Created"),
                        ),
                    FinderAgent::new("ledger", "Ledger"),
                ],
                cx,
            )
        });
        *slot.borrow_mut() = Some(finder.clone());
        cx.new(|_| FinderHarness { finder })
    });
    let finder = finder_slot.borrow().clone().expect("finder built");
    let press = |cx: &mut TestAppContext, key: &str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        finder.read(cx).focus_handle(cx).focus(window, cx);
    })
    .unwrap();

    // The first arrow picks the first folder; Enter steps into it.
    press(cx, "right");
    press(cx, "enter");
    let found = |cx: &mut TestAppContext, label: &str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.try_find_by_label(label).is_some()
        })
        .unwrap()
    };
    assert!(found(cx, "Close checklist.pdf, PDF document"));
    assert!(!found(cx, "Ledger"));

    // The next item is the document; Space shows it, Escape hides it again.
    press(cx, "right");
    press(cx, "space");
    assert!(found(cx, "Quick look: Close checklist.pdf"));
    press(cx, "escape");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    press(cx, "escape");
    assert!(!found(cx, "Quick look: Close checklist.pdf"));

    // Backspace goes back up to the top.
    press(cx, "backspace");
    assert!(found(cx, "Ledger"));
}

struct FleetHarness {
    fleet: Entity<isonomic_ui_extra::agent_fleet::AgentFleet>,
}

impl Render for FleetHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.fleet.clone())
    }
}

#[isonomic_ui::test]
fn the_fleet_moves_between_leads_and_opens_one_with_enter(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::agent_fleet::{AgentFleet, FleetAgent};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let fleet = cx.new(|cx| {
            AgentFleet::new(
                vec![
                    FleetAgent::new("books", "Books lead", "Close the books")
                        .child(FleetAgent::new("matcher", "Matcher", "Match lines")),
                    FleetAgent::new("support", "Support lead", "Answer tickets")
                        .child(FleetAgent::new("triage", "Triage", "Sort tickets")),
                ],
                cx,
            )
        });
        *keep.borrow_mut() = Some(fleet.clone());
        cx.new(|_| FleetHarness { fleet })
    });
    let fleet = slot.borrow().clone().expect("fleet built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        fleet.read(cx).focus_handle(cx).focus(window, cx);
    })
    .unwrap();
    let opened = |cx: &mut TestAppContext| cx.update(|cx| fleet.read(cx).opened().cloned());
    assert_eq!(opened(cx).as_deref(), Some("books"));
    for key in ["down", "enter"] {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(opened(cx).as_deref(), Some("support"));
    cx.update_window(window.into(), |_, window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(opened(cx), None);
}

struct IssueStackHarness {
    stack: Entity<isonomic_ui_extra::agent_issue_stack::AgentIssueStack>,
}

impl Render for IssueStackHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.stack.clone())
    }
}

#[isonomic_ui::test]
fn the_issue_stack_moves_with_arrows_and_wraps_round(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::agent_issue_stack::{AgentIssueStack, StackIssue};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let stack = cx.new(|cx| {
            AgentIssueStack::new(
                vec![
                    StackIssue::new("a", "First"),
                    StackIssue::new("b", "Second"),
                    StackIssue::new("c", "Third"),
                ],
                cx,
            )
            .autoplay(None)
        });
        *keep.borrow_mut() = Some(stack.clone());
        cx.new(|_| IssueStackHarness { stack })
    });
    let stack = slot.borrow().clone().expect("stack built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        stack.read(cx).focus_handle(cx).focus(window, cx);
    })
    .unwrap();
    let front = |cx: &mut TestAppContext| {
        cx.update(|cx| stack.read(cx).current().map(|issue| issue.id().clone()))
    };
    assert_eq!(front(cx).as_deref(), Some("a"));
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    press("right", cx);
    assert_eq!(front(cx).as_deref(), Some("b"));
    press("left", cx);
    press("left", cx);
    assert_eq!(front(cx).as_deref(), Some("c"));
    press("down", cx);
    assert_eq!(front(cx).as_deref(), Some("a"));
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find_by_label("Next issue").is_some());
    })
    .unwrap();
}

struct OrgChartHarness {
    chart: Entity<isonomic_ui_extra::agent_org_chart::AgentOrgChart>,
}

impl Render for OrgChartHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.chart.clone())
    }
}

/// Holds a question card and keeps the answers it gives.
struct QuestionHarness {
    card: Entity<isonomic_ui_extra::question_card::QuestionCard>,
    answers: Vec<isonomic_ui_extra::question_card::QuestionAnswer>,
    _events: isonomic_ui::Subscription,
}

impl Render for QuestionHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.card.clone())
    }
}

#[isonomic_ui::test]
fn the_org_chart_walks_the_tree_and_opens_a_card(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::agent_org_chart::{AgentOrgChart, OrgEscalation, OrgNode};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let chart = cx.new(|cx| {
            AgentOrgChart::new(
                vec![
                    OrgNode::person("lead", "Lead"),
                    OrgNode::person("left", "Left").parent("lead"),
                    OrgNode::person("right", "Right").parent("lead"),
                    OrgNode::agent("helper", "Helper").parent("right"),
                ],
                cx,
            )
            .escalations(vec![OrgEscalation::new("ask", "helper", "May I?")])
        });
        *keep.borrow_mut() = Some(chart.clone());
        cx.new(|_| OrgChartHarness { chart })
    });
    let chart = slot.borrow().clone().expect("chart built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        chart.read(cx).focus_handle(cx).focus(window, cx);
    })
    .unwrap();
    let cursor = |cx: &mut TestAppContext| cx.update(|cx| chart.read(cx).cursor().cloned());
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    assert_eq!(cursor(cx).as_deref(), Some("lead"));
    press("down", cx);
    assert_eq!(cursor(cx).as_deref(), Some("left"));
    press("right", cx);
    assert_eq!(cursor(cx).as_deref(), Some("right"));
    // The helper's question goes to Right, so Right's details hold it.
    press("enter", cx);
    assert_eq!(
        cx.update(|cx| chart.read(cx).opened().cloned()).as_deref(),
        Some("right")
    );
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find_by_label("Approve").is_some());
    })
    .unwrap();
    press("escape", cx);
    assert!(cx.update(|cx| chart.read(cx).opened().cloned()).is_none());
    press("down", cx);
    assert_eq!(cursor(cx).as_deref(), Some("helper"));
    press("up", cx);
    press("up", cx);
    assert_eq!(cursor(cx).as_deref(), Some("lead"));
}

struct WorkbenchHarness {
    bench: Entity<isonomic_ui_extra::agent_workbench::AgentWorkbench>,
}

impl Render for WorkbenchHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.bench.clone())
    }
}

#[isonomic_ui::test]
fn the_workbench_opens_and_closes_an_info_card_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui_extra::agent_workbench::{
        AgentWorkbench, WorkbenchAgent, WorkbenchStep, WorkbenchTarget, WorkbenchTool,
        WorkbenchUser,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let bench = cx.new(|cx| {
            AgentWorkbench::new(
                WorkbenchUser::new("Ada", "Book a room"),
                WorkbenchAgent::new("helper", "Helper").detail("Model", "Fast"),
                cx,
            )
            .tools(vec![WorkbenchTool::new(
                "calendar",
                "Calendar",
                isonomic_ui::assets::IconName::Calendar,
            )])
            .steps(vec![
                WorkbenchStep::new("a", "Finding a room")
                    .tool("calendar")
                    .running(true),
            ])
        });
        *keep.borrow_mut() = Some(bench.clone());
        cx.new(|_| WorkbenchHarness { bench })
    });
    let bench = slot.borrow().clone().expect("workbench built");
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let opened = |cx: &mut TestAppContext| cx.update(|cx| bench.read(cx).opened().cloned());
    press("enter", cx);
    assert_eq!(opened(cx), Some(WorkbenchTarget::Agent));
    press("escape", cx);
    assert_eq!(opened(cx), None);
    press("tab", cx);
    press("space", cx);
    assert_eq!(opened(cx), Some(WorkbenchTarget::Tool("calendar".into())));
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find_by_label("Calendar details").is_some());
    })
    .unwrap();
}

struct ResearchHarness {
    view: Entity<isonomic_ui_extra::deep_research_progress::DeepResearchProgress>,
}

impl Render for ResearchHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn the_research_sources_walk_with_arrows_and_show_their_card(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::deep_research_progress::{
        DeepResearchProgress, ResearchSection, ResearchSource,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let view = cx.new(|cx| {
            DeepResearchProgress::new("Why?", "scout", "Scout", cx)
                .sources(vec![
                    ResearchSource::new("a", "First", "a.test").feeds(&["s"]),
                    ResearchSource::new("b", "Second", "b.test"),
                    ResearchSource::new("c", "Third", "c.test"),
                ])
                .sections(vec![ResearchSection::new("s", "Only section")])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| ResearchHarness { view })
    });
    let view = slot.borrow().clone().expect("view built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
    })
    .unwrap();
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    let card = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).card().cloned());
    press("down", cx);
    assert_eq!(card(cx).as_deref(), Some("b"));
    press("end", cx);
    assert_eq!(card(cx).as_deref(), Some("c"));
    press("home", cx);
    press("enter", cx);
    assert_eq!(card(cx).as_deref(), Some("a"));
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find_by_label("First card").is_some());
    })
    .unwrap();
    press("escape", cx);
    assert_eq!(card(cx), None);
}

#[isonomic_ui::test]
fn number_keys_tick_several_answers_and_enter_sends_them(cx: &mut TestAppContext) {
    use isonomic_ui_extra::question_card::{
        Question, QuestionAnswer, QuestionCard, QuestionCardEvent, QuestionOption,
    };
    cx.update(isonomic_ui::init);
    let harness: std::rc::Rc<std::cell::RefCell<Option<Entity<QuestionHarness>>>> =
        Default::default();
    let kept = harness.clone();
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(800.), px(400.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let view = cx.new(|cx| {
                    let card = cx.new(|cx| {
                        QuestionCard::new(window, cx).questions([Question::new(
                            "checks",
                            "Which checks?",
                        )
                        .multiple(true)
                        .option(QuestionOption::new("bank", "Bank"))
                        .option(QuestionOption::new("payroll", "Payroll"))
                        .option(QuestionOption::new("fx", "Currencies"))])
                    });
                    let events = cx.subscribe(&card, |this: &mut QuestionHarness, _, event, _| {
                        if let QuestionCardEvent::Answered { answer, .. } = event {
                            this.answers.push(answer.clone());
                        }
                    });
                    QuestionHarness {
                        card,
                        answers: Vec::new(),
                        _events: events,
                    }
                });
                *kept.borrow_mut() = Some(view.clone());
                view
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    let view = harness.borrow().clone().expect("harness view");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        view.read(cx)
            .card
            .clone()
            .update(cx, |card, cx| card.reveal(window, cx));
    })
    .unwrap();
    for key in ["1", "3", "enter"] {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.press(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).answers,
            [QuestionAnswer::Options(vec!["bank".into(), "fx".into()])],
            "1 and 3 tick two options and Enter sends both"
        );
    });
}

struct VoiceHarness {
    view: Entity<isonomic_ui_extra::voice_call_monitor::VoiceCallMonitor>,
}

impl Render for VoiceHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn the_voice_transcript_exposes_only_the_visible_exchange_once(cx: &mut TestAppContext) {
    use isonomic_ui_extra::voice_call_monitor::{VoiceCallMonitor, VoiceStatus, VoiceTurn};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let view = cx.new(|cx| {
            VoiceCallMonitor::new("voice", "Ava", cx)
                .person("Jonah")
                .turns(vec![
                    VoiceTurn::agent("old", "Earlier reply"),
                    VoiceTurn::person("p", "Is there a fee?"),
                    VoiceTurn::agent("a", "No fee for this fare.").spoken(2),
                ])
                .status(VoiceStatus::Speaking)
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| VoiceHarness { view })
    });
    let view = slot.borrow().clone().expect("view built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find_by_label("Ava: Earlier reply").is_none());
        let question = window.find_by_label("Jonah: Is there a fee?");
        let reply = window.find_by_label("Ava: No fee for this fare.");
        assert_eq!(question.role(), Some(Role::Status));
        assert_eq!(reply.role(), Some(Role::Label));
        for line in [question, reply] {
            assert_eq!(line.focused(), None);
            assert!(line.bounds().size.height > px(1.));
        }

        view.update(cx, |monitor, cx| {
            monitor.set_turns(
                vec![
                    VoiceTurn::person("p", "Is there a fee?"),
                    VoiceTurn::agent("a", "No fee for this fare.").interrupted(true),
                    VoiceTurn::person("next", "Thanks!").spoken(0),
                ],
                cx,
            );
        });
        window.render_frame(cx);
        assert!(window.try_find_by_label("Jonah: Is there a fee?").is_none());
        let cut = window.find_by_label("Ava: No fee for this fare. (Interrupted)");
        assert_eq!(cut.role(), Some(Role::Status));
        assert_eq!(
            window.find_by_label("Jonah: Thanks!").role(),
            Some(Role::Label)
        );
    })
    .unwrap();
}

fn assert_voice_reply_announces(
    cx: &mut TestAppContext,
    reply: isonomic_ui_extra::voice_call_monitor::VoiceTurn,
    label: &str,
) {
    use isonomic_ui_extra::voice_call_monitor::{VoiceCallMonitor, VoiceStatus, VoiceTurn};

    let window = open_view(cx, move |cx| {
        let view = cx.new(|cx| {
            VoiceCallMonitor::new("voice", "Ava", cx)
                .person("Jonah")
                .status(VoiceStatus::Listening)
                .turns(vec![reply, VoiceTurn::person("next", "I see.").spoken(1)])
        });
        cx.new(|_| VoiceHarness { view })
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label(label).role(), Some(Role::Status));
        assert_eq!(
            window.find_by_label("Jonah: I see.").role(),
            Some(Role::Label)
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn interrupted_voice_reply_announces_with_a_partial_word_count(cx: &mut TestAppContext) {
    use isonomic_ui_extra::voice_call_monitor::VoiceTurn;

    assert_voice_reply_announces(
        cx,
        VoiceTurn::agent("a", "Your order number starts with four and then")
            .spoken(7)
            .interrupted(true),
        "Ava: Your order number starts with four and then (Interrupted)",
    );
}

#[isonomic_ui::test]
fn fully_spoken_voice_reply_announces_with_a_word_count(cx: &mut TestAppContext) {
    use isonomic_ui_extra::voice_call_monitor::VoiceTurn;

    assert_voice_reply_announces(
        cx,
        VoiceTurn::agent("a", "No fee for this fare.").spoken(usize::MAX),
        "Ava: No fee for this fare.",
    );
}

#[isonomic_ui::test]
fn completed_voice_pauses_toggle_while_the_live_timer_stays_passive(cx: &mut TestAppContext) {
    use isonomic_ui_extra::voice_call_monitor::{
        VoiceCallMonitor, VoiceLatency, VoiceStatus, VoiceTurn,
    };

    let window = open_view(cx, |cx| {
        let view = cx.new(|cx| {
            let mut monitor = VoiceCallMonitor::new("voice", "Agent", cx).turns(vec![
                VoiceTurn::agent("a", "Hello").response(VoiceLatency {
                    model: 300,
                    ..Default::default()
                }),
            ]);
            monitor.set_status(VoiceStatus::Speaking, cx);
            // Move the completed pause away from the next live timer.
            monitor = monitor.history(vec![(0.5, 0.); 60]);
            monitor.set_status(VoiceStatus::Thinking, cx);
            monitor
        });
        cx.new(|_| VoiceHarness { view })
    });
    cx.update_window(window.into(), |_, window, cx| {
        let label = "voice-voice-pause-0";
        let timer =
            isonomic_ui::ElementId::Name(format!("voice-voice-pause-{}", usize::MAX).into());
        window.render_frame(cx);
        window.render_frame(cx);
        let live = window.find(timer.clone());
        assert_ne!(live.role(), Some(Role::Button));
        assert!(!live.shows_pointer());
        assert_eq!(live.focused(), None);
        let pause = window.find(label);
        assert_eq!(pause.role(), Some(Role::Button));
        assert!(pause.shows_pointer());
        assert_eq!(pause.expanded(), Some(false));

        window.focus_next(cx);
        for _ in 0..4 {
            window.render_frame(cx);
            if window.find(label).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find(label).focused(), Some(true));
        window.press("enter", cx);
        assert_eq!(window.find(label).expanded(), Some(true));
        window.press("space", cx);
        assert_eq!(window.find(label).expanded(), Some(false));

        window.hover(label, cx);
        window.render_frame(cx);
        assert_eq!(window.find(label).expanded(), Some(true));
        window.click(label, cx);
        window.render_frame(cx);
        assert_eq!(window.find(label).expanded(), Some(false));
        window.click(label, cx);
        window.render_frame(cx);
        assert_eq!(window.find(label).expanded(), Some(true));
        window.hover(timer, cx);
        window.render_frame(cx);
        assert_eq!(window.find(label).expanded(), Some(false));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn the_voice_answer_parts_light_up_as_tab_reaches_them(cx: &mut TestAppContext) {
    use isonomic_ui_extra::voice_call_monitor::{
        VoiceCallMonitor, VoiceLatency, VoiceStatus, VoiceTurn,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_view(cx, move |cx| {
        let view = cx.new(|cx| {
            VoiceCallMonitor::new("voice", "Agent", cx)
                .turns(vec![
                    VoiceTurn::person("p", "Hello there"),
                    VoiceTurn::agent("a", "Hi, how can I help?").response(VoiceLatency {
                        endpoint: 100,
                        transcribe: 80,
                        model: 200,
                        voice: 90,
                        network: 30,
                    }),
                ])
                .status(VoiceStatus::Speaking)
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| VoiceHarness { view })
    });
    let view = slot.borrow().clone().expect("view built");
    let hot = |cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            view.read(cx).hot_part(window)
        })
        .unwrap()
    };
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let mut presses = 0;
    while hot(cx).is_none() {
        presses += 1;
        assert!(presses < 12, "Tab never reached the answer parts");
        cx.update_window(window.into(), |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
        })
        .unwrap();
    }
    assert_eq!(hot(cx), Some(0));
    cx.update_window(window.into(), |_, window, cx| {
        assert!(window.try_find_by_label("Transcribe, 80 ms").is_some());
        window.press("tab", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(hot(cx), Some(1));
}

struct BoardHarness {
    board: Entity<isonomic_ui_extra::task_board::TaskBoard>,
}

impl Render for BoardHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.board.clone())
    }
}

#[isonomic_ui::test]
fn task_cards_move_between_columns_and_open_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui::assets::IconName as AssetIcon;
    use isonomic_ui_extra::task_board::{BoardStatus, BoardTask, TaskBoard};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let board = cx.new(|cx| {
            TaskBoard::new("kb", window, cx)
                .statuses(vec![
                    BoardStatus::new("todo", "Todo", AssetIcon::Checkbox),
                    BoardStatus::new("done", "Done", AssetIcon::CheckboxChecked),
                ])
                .tasks(vec![BoardTask::new("a", "T-1", "Write it", "todo")])
        });
        *keep.borrow_mut() = Some(board.clone());
        cx.new(|_| BoardHarness { board })
    });
    let board = slot.borrow().clone().expect("board built");
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    let status = |cx: &mut TestAppContext| {
        cx.update(|cx| board.read(cx).all_tasks()[0].status().to_string())
    };
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let mut presses = 0;
    while status(cx) != "done" {
        presses += 1;
        assert!(presses < 12, "Tab never reached the card");
        press("tab", cx);
        press("alt-right", cx);
    }
    press("alt-right", cx);
    assert_eq!(status(cx), "done", "there is no column after Done");
    press("alt-left", cx);
    assert_eq!(status(cx), "todo");
    press("enter", cx);
    assert_eq!(
        cx.update(|cx| board.read(cx).opened().cloned()).as_deref(),
        Some("a")
    );
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find_by_label("T-1 details").is_some());
    })
    .unwrap();
    press("escape", cx);
    assert_eq!(cx.update(|cx| board.read(cx).opened().cloned()), None);
}

#[isonomic_ui::test]
fn close_details_returns_keyboard_focus_to_the_opening_task(cx: &mut TestAppContext) {
    use isonomic_ui::assets::IconName as AssetIcon;
    use isonomic_ui_extra::task_board::{BoardStatus, BoardTask, TaskBoard};

    let window = open_window_with(cx, |window, cx| {
        let board = cx.new(|cx| {
            TaskBoard::new("restore", window, cx)
                .statuses(vec![BoardStatus::new("todo", "Todo", AssetIcon::Checkbox)])
                .tasks(vec![
                    BoardTask::new("a", "T-1", "Write", "todo"),
                    BoardTask::new("b", "T-2", "Review", "todo"),
                ])
        });
        cx.new(|_| BoardHarness { board })
    });
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    let tab_to = |name: &str, cx: &mut TestAppContext| {
        for _ in 0..12 {
            let reached = cx
                .update_window(window.into(), |_, window, cx| {
                    window.render_frame(cx);
                    window.find_by_label(name).focused() == Some(true)
                })
                .unwrap();
            if reached {
                return;
            }
            press("tab", cx);
        }
        panic!("Tab never reached {name}");
    };

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    // Use the second task so focusing the first card cannot satisfy the check.
    let opener = "T-2 Review, Todo";
    tab_to(opener, cx);
    for dismissal in ["enter", "escape"] {
        press("enter", cx);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find_by_label("T-2 details").role(),
                Some(Role::Dialog)
            );
        })
        .unwrap();
        tab_to("Close details", cx);
        press(dismissal, cx);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find_by_label("T-2 details").is_none());
            assert!(window.try_find_by_label("Close details").is_none());
            assert_eq!(window.find_by_label(opener).focused(), Some(true));
        })
        .unwrap();
    }
}

struct DirectoryHarness {
    directory: Entity<isonomic_ui_extra::app_directory::AppDirectory>,
}

impl Render for DirectoryHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.directory.clone())
    }
}

#[isonomic_ui::test]
fn an_app_connects_from_the_keyboard_and_offers_to_disconnect(cx: &mut TestAppContext) {
    use isonomic_ui_extra::app_directory::{AppDirectory, ConnectState, DirectoryApp};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let directory = cx.new(|cx| {
            AppDirectory::new("kb", window, cx).apps(vec![
                DirectoryApp::new("relay", "Relay", "Relay Labs", "Alerts", "chat").essential(true),
            ])
        });
        *keep.borrow_mut() = Some(directory.clone());
        cx.new(|_| DirectoryHarness { directory })
    });
    let directory = slot.borrow().clone().expect("directory built");
    let state =
        |cx: &mut TestAppContext| cx.update(|cx| directory.read(cx).all_apps()[0].connection());
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let mut presses = 0;
    while state(cx) == ConnectState::Off {
        presses += 1;
        assert!(presses < 20, "Tab never reached Connect");
        cx.update_window(window.into(), |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(state(cx), ConnectState::Busy);
    cx.update(|cx| {
        directory.update(cx, |d, cx| d.set_state("relay", ConnectState::On, cx));
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Relay connected, disconnect")
                .is_some()
        );
        assert!(window.try_find_by_label("1 connected").is_some());
    })
    .unwrap();
}

struct ClientHarness {
    view: Entity<isonomic_ui_extra::client_context::ClientContext>,
}

impl Render for ClientHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn a_client_figure_is_picked_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui::component::ActiveTheme as _;
    use isonomic_ui_extra::client_context::{
        ClientContext, ClientFigure, ClientInfo, ContextEntry,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            let color = cx.theme().chart_2;
            ClientContext::new(
                ClientInfo::new("acme", "Acme", "Haulage", color),
                "Me",
                window,
                cx,
            )
            .figures(vec![
                ClientFigure::new("rev", "Revenue", "$10k", "$9k").change(11.),
            ])
            .entries(vec![ContextEntry::note("n1", "Me", "Today", "First goal")])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| ClientHarness { view })
    });
    let view = slot.borrow().clone().expect("workspace built");
    let picked = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).picked().cloned());
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let mut presses = 0;
    while picked(cx).is_none() {
        presses += 1;
        assert!(presses < 20, "Tab never reached the figure");
        cx.update_window(window.into(), |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(picked(cx).as_deref(), Some("rev"));
    cx.update_window(window.into(), |_, window, _| {
        assert!(
            window
                .try_find_by_label("Revenue, $10k, +11.0% against last month, picked")
                .is_some()
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn home_and_end_leave_the_client_toolbar_for_the_figures(cx: &mut TestAppContext) {
    use isonomic_ui::component::ActiveTheme as _;
    use isonomic_ui_extra::client_context::{ClientContext, ClientFigure, ClientInfo};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            let color = cx.theme().chart_2;
            ClientContext::new(
                ClientInfo::new("acme", "Acme", "Haulage", color),
                "Me",
                window,
                cx,
            )
            .clients(vec![ClientInfo::new("bolt", "Bolt", "Couriers", color)])
            .figures(vec![
                ClientFigure::new("rev", "Revenue", "$10k", "$9k").change(11.),
                ClientFigure::new("cash", "Cash", "$2k", "$3k").change(-5.),
            ])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| ClientHarness { view })
    });
    let view = slot.borrow().clone().expect("workspace built");
    let picked = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).picked().cloned());
    let focused = |label: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, _| {
            window.try_find_by_label(label).and_then(|e| e.focused()) == Some(true)
        })
        .unwrap()
    };
    let press = |key: &str, cx: &mut TestAppContext| {
        cx.update_window(window.into(), |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(focused("Synced just now, sync now", cx), "Tab missed Sync");
    // Home on the first button of the toolbar goes on to the first figure,
    // where Enter picks it.
    press("home", cx);
    press("enter", cx);
    assert_eq!(picked(cx).as_deref(), Some("rev"));
    press("enter", cx);
    // End on the last button goes on to the last figure.
    cx.update_window(window.into(), |_, window, cx| {
        window.focus_prev(cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(
        focused("Switch client", cx),
        "Shift-Tab missed Switch client"
    );
    press("end", cx);
    press("enter", cx);
    assert_eq!(picked(cx).as_deref(), Some("cash"));
}

struct InvoiceHarness {
    view: Entity<isonomic_ui_extra::invoice_credit::InvoiceCredit>,
}

impl Render for InvoiceHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn a_credit_line_is_dropped_with_space_and_the_note_issued(cx: &mut TestAppContext) {
    use isonomic_ui_extra::invoice_credit::{InvoiceCredit, InvoiceLine, Sheet};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            let mut view = InvoiceCredit::new("kb", window, cx)
                .numbers("A-1", "C-1")
                .lines(
                    vec![
                        InvoiceLine::new("a", "Plan", 1., 100., 0.),
                        InvoiceLine::new("b", "Seats", 2., 50., 0.),
                    ],
                    window,
                    cx,
                );
            view.set_sheet(Sheet::Credit, cx);
            view
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| InvoiceHarness { view })
    });
    let view = slot.borrow().clone().expect("invoice built");
    let total = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).credit_total(cx));
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(total(cx), 200.);
    let mut presses = 0;
    while total(cx) == 200. {
        presses += 1;
        assert!(presses < 20, "Tab never reached a line's box");
        cx.update_window(window.into(), |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            window.press("space", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(total(cx), 100.);
    cx.update(|cx| {
        cx.update_window(window.into(), |_, window, cx| {
            view.update(cx, |v, cx| v.issue(window, cx));
            window.render_frame(cx);
            assert!(window.try_find_by_label("Issued").is_some());
            assert!(
                window
                    .try_find_by_label("Applied to invoice -$100.00")
                    .is_some()
            );
        })
        .unwrap();
    });
    assert!(cx.update(|cx| view.read(cx).issued()));
}

struct PricingHarness {
    view: Entity<isonomic_ui_extra::pricing_plans::PricingPlans>,
}

impl Render for PricingHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn plan_details_fold_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui_extra::pricing_plans::{PlanFeature, PricingPlan, PricingPlans};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            PricingPlans::new("kb", window, cx).plans(vec![
                PricingPlan::new("solo", "Solo", Some(15.), Some(12.))
                    .features(vec![PlanFeature::new("Webhooks", false)]),
            ])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| PricingHarness { view })
    });
    let view = slot.borrow().clone().expect("plans built");
    let open = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).details_open("solo"));
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Webhooks, not included").is_some());
        assert!(window.try_find_by_label("Solo, $12 per month").is_some());
        window.focus_next(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let mut presses = 0;
    while open(cx) {
        presses += 1;
        assert!(presses < 20, "Tab never reached the details toggle");
        cx.update_window(window.into(), |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Webhooks, not included").is_none());
    })
    .unwrap();
}

struct TrailHarness {
    view: Entity<isonomic_ui_extra::commit_trail::CommitTrail>,
}

impl Render for TrailHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn commits_open_and_merges_unfold_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui_extra::commit_trail::{CommitPerson, CommitTrail, TrailCommit};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            CommitTrail::new("kb", "main", window, cx).commits(vec![
                TrailCommit::new("a", "Fix the loader", CommitPerson::new("Lea")).kind("fix"),
                TrailCommit::new("m", "Merge `side` into `main`", CommitPerson::new("Lea"))
                    .commits(vec![TrailCommit::new(
                        "s",
                        "Side work",
                        CommitPerson::new("Bo"),
                    )]),
            ])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| TrailHarness { view })
    });
    let view = slot.borrow().clone().expect("trail built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(
        cx.update(|cx| view.read(cx).opened().cloned()).as_deref(),
        Some("a")
    );
    cx.update_window(window.into(), |_, window, cx| {
        window.press("escape", cx);
        window.press("down", cx);
        window.press("space", cx);
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Merge side into main, by Lea, 1 commits shown")
                .is_some()
        );
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(
        cx.update(|cx| view.read(cx).opened().cloned()).as_deref(),
        Some("s")
    );
    cx.update_window(window.into(), |_, window, cx| {
        window.press("escape", cx);
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert!(!cx.update(|cx| view.read(cx).is_unfolded("m")));
}

struct DecisionHarness {
    view: Entity<isonomic_ui_extra::decision_table::DecisionTable>,
}

impl Render for DecisionHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn a_rule_card_opens_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui_extra::decision_table::{
        DecisionInput, DecisionRequest, DecisionRule, DecisionTable,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            let mut t = DecisionTable::new("kb", "Refunds", window, cx)
                .pace(std::time::Duration::ZERO)
                .inputs(vec![DecisionInput::new("amount", "Amount", "number")])
                .rules(vec![
                    DecisionRule::new("big").when("amount", "> 100"),
                    DecisionRule::new("small").when("amount", "<= 100"),
                ]);
            t.set_request(
                DecisionRequest::new("r1", "Ana").value("amount", 40., "$40"),
                cx,
            );
            t
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| DecisionHarness { view })
    });
    let view = slot.borrow().clone().expect("table built");
    assert_eq!(
        cx.update(|cx| view.read(cx).matched()),
        vec![isonomic_ui::SharedString::from("small")]
    );
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Rule 2 matched").is_some());
        window.focus_next(cx);
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find_by_label("Rule 2 card").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find_by_label("Rule 2 card").is_none());
    })
    .unwrap();
}

struct RouterHarness {
    view: Entity<isonomic_ui_extra::agent_router::AgentRouter>,
}

impl Render for RouterHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn routed_requests_open_and_agents_take_the_spotlight(cx: &mut TestAppContext) {
    use isonomic_ui_extra::agent_router::{AgentRouter, RouteRequest, RouteStatus, RouterAgent};

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            AgentRouter::new("kb", "Desk", RouterAgent::new("r", "Router"), window, cx)
                .agents(vec![
                    RouterAgent::new("a", "Billing"),
                    RouterAgent::new("b", "Sales"),
                ])
                .requests(vec![
                    RouteRequest::new("x", "Refund")
                        .status(RouteStatus::Routed)
                        .to("a", 0.9),
                ])
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| RouterHarness { view })
    });
    let view = slot.borrow().clone().expect("router built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
        // Router, Billing.
        window.press("right", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Billing, 1 in queue, kept clear")
                .is_some()
        );
        window.press("escape", cx);
        window.press("end", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Why Refund went where it went")
                .is_some()
        );
        window.press("space", cx);
        window.render_frame(cx);
        assert!(view.read(cx).opened().is_none());
        window.press("space", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(
        cx.update(|cx| view.read(cx).opened().cloned()).as_deref(),
        Some("x")
    );
}

struct ModelRouterHarness {
    view: Entity<isonomic_ui_extra::model_router::ModelRouter>,
}

impl Render for ModelRouterHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(520.)).p_4().child(self.view.clone())
    }
}

#[isonomic_ui::test]
fn the_strategy_switch_moves_by_arrow_and_deploy_goes_live(cx: &mut TestAppContext) {
    use isonomic_ui_extra::model_router::{
        ModelRouter, RouterFallback, RouterModel, RouterPolicy, RouterStrategy,
    };

    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let keep = slot.clone();
    let window = open_window_with(cx, move |window, cx| {
        let view = cx.new(|cx| {
            ModelRouter::new("kb-mr", "Gateway", window, cx)
                .environment("prod")
                .models(vec![
                    RouterModel::new("a", "Atlas", 2., 0.01),
                    RouterModel::new("b", "Brook", 1., 0.002),
                ])
                .strategies(vec![
                    RouterStrategy::new("cost", "Cost", &[("a", 1.), ("b", 3.)]),
                    RouterStrategy::new("quality", "Quality", &[("a", 3.), ("b", 1.)]),
                ])
                .live(RouterPolicy {
                    strategy: "cost".into(),
                    fallback: RouterFallback {
                        enabled: false,
                        from: "a".into(),
                        to: "b".into(),
                    },
                })
                .version(3)
        });
        *keep.borrow_mut() = Some(view.clone());
        cx.new(|_| ModelRouterHarness { view })
    });
    let view = slot.borrow().clone().expect("router built");
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Atlas, 25% of traffic, p95 2.00 seconds, $0.0100 per 1K tokens")
                .is_some()
        );
        assert!(
            window
                .try_find_by_label("Policy v3  ·  Live on prod")
                .is_some()
        );
        // The strategy switch is the first stop.
        window.focus_next(cx);
        window.press("right", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(
        cx.update(|cx| view.read(cx).policy().strategy.clone())
            .as_ref(),
        "quality"
    );
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Unsaved changes  ·  v3 is live")
                .is_some()
        );
    })
    .unwrap();
    cx.update(|cx| view.update(cx, |router, cx| router.deploy(cx)));
    assert!(cx.update(|cx| view.read(cx).is_deploying()));
    cx.update(|cx| view.update(cx, |router, cx| router.deployed(cx)));
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Policy v4  ·  Live on prod")
                .is_some()
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn tips_grid_reveals_actions_in_both_directions_and_keeps_close_fixed(cx: &mut TestAppContext) {
    use isonomic_ui_extra::tips_grid::{Tip, TipsGrid};

    struct Tips;
    impl Render for Tips {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TipsGrid::new("panel")
                .columns(1)
                .max_height(px(140.))
                .tips(["Export", "Connect", "Import"].map(|name| Tip::new(name, name).action(name)))
                .on_close(|_, _| {})
        }
    }

    let handle = open_view(cx, |cx| cx.new(|_| Tips));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let view = window.find("tips").bounds();
        let footer = window.find_by_label("Close").bounds();
        assert!(window.find_by_label("Import").bounds().top() > view.bottom());

        for (forward, label) in [
            (true, "Export"),
            (true, "Connect"),
            (true, "Import"),
            (false, "Connect"),
            (false, "Export"),
        ] {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
            // Measure the focused button, then paint at the adjusted offset.
            window.render_frame(cx);
            window.render_frame(cx);
            let button = window.find_by_label(label);
            assert_eq!(button.focused(), Some(true), "{label}");
            let bounds = button.bounds();
            assert!(
                bounds.top() - px(3.) >= view.top() && bounds.bottom() + px(3.) <= view.bottom(),
                "{label} focus ring clipped: button {bounds:?}, viewport {view:?}"
            );
            assert_eq!(window.find_by_label("Close").bounds(), footer);
        }
    })
    .unwrap();
}

#[isonomic_ui::test]
fn picker_toggles_only_on_plain_enter_in_search_and_on_the_picker(cx: &mut TestAppContext) {
    use isonomic_ui::Focusable as _;
    use isonomic_ui_extra::integration_picker::{
        Integration, IntegrationPicker, IntegrationPickerEvent,
    };
    use std::{cell::RefCell, rc::Rc};

    let slot = Rc::new(RefCell::new(None));
    let mounted = slot.clone();
    let handle = open_window_with(cx, move |window, cx| {
        let picker = cx.new(|cx| {
            IntegrationPicker::new("Workspace", window, cx)
                .service(Integration::new("a", "Bankfeed", "Banking"))
        });
        mounted.replace(Some(picker.clone()));
        picker
    });
    let picker = slot.take().unwrap();
    let toggles = Rc::new(RefCell::new(Vec::new()));
    let received = toggles.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&picker, move |_, event: &IntegrationPickerEvent, _| {
            if let IntegrationPickerEvent::Toggled(_, connected) = event {
                received.borrow_mut().push(*connected);
            }
        })
    });

    for (search, expected_connected) in [(true, true), (false, false)] {
        toggles.borrow_mut().clear();
        cx.update_window(handle.into(), |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            if search {
                picker.update(cx, |picker, cx| picker.focus_search(window, cx));
            } else {
                picker.read(cx).focus_handle(cx).focus(window, cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        for key in [
            "shift-enter",
            "cmd-enter",
            "ctrl-enter",
            "alt-enter",
            "enter",
        ] {
            cx.update_window(handle.into(), |_, window, cx| window.press(key, cx))
                .unwrap();
            cx.run_until_parked();
            if key == "enter" {
                assert_eq!(&*toggles.borrow(), &[expected_connected]);
            } else {
                assert!(toggles.borrow().is_empty(), "{key}, search={search}");
            }
        }
    }
}

#[isonomic_ui::test]
fn integration_time_zone_cancels_then_confirms_from_the_keyboard(cx: &mut TestAppContext) {
    use isonomic_ui_extra::integration_settings_card::{
        IntegrationSettingsCard, IntegrationValues,
    };
    use std::{cell::RefCell, rc::Rc};

    let slot = Rc::new(RefCell::new(None));
    let mounted = slot.clone();
    let handle = open_window_with(cx, move |window, cx| {
        let card = cx.new(|cx| {
            let values = IntegrationValues {
                enabled: true,
                site: "example.com".into(),
                time_zone: Some("Lisbon".into()),
                ..Default::default()
            };
            IntegrationSettingsCard::new("Orders", values, window, cx)
                .time_zones(["Lisbon", "Toronto"])
        });
        mounted.replace(Some(card.clone()));
        card
    });
    let card = slot.take().unwrap();
    let press = |cx: &mut TestAppContext, key: &str| {
        cx.update_window(handle.into(), |_, window, cx| window.press(key, cx))
            .unwrap();
        cx.run_until_parked();
    };

    cx.update_window(handle.into(), |_, window, cx| {
        window.activate_window();
        window.render_frame(cx);
        window.focus_next(cx);
    })
    .unwrap();
    for _ in 0..6 {
        let focused = cx
            .update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                window.find_by_label("Lisbon").focused() == Some(true)
            })
            .unwrap();
        if focused {
            break;
        }
        press(cx, "tab");
    }

    for (key, expected) in [("escape", "Lisbon"), ("enter", "Toronto")] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_by_label("Lisbon").focused(), Some(true));
            assert!(window.try_find("popup-menu").is_none());
        })
        .unwrap();
        press(cx, "enter");
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("popup-menu").focused(), Some(true));
        })
        .unwrap();

        for zone in ["Lisbon", "Toronto"] {
            press(cx, "down");
            cx.update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                let menu = window.within("popup-menu");
                assert_eq!(menu.find_by_label(zone).selected(), Some(true));
                assert_eq!(card.read(cx).values().time_zone.as_deref(), Some("Lisbon"));
            })
            .unwrap();
        }

        press(cx, key);
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("popup-menu").is_none());
            assert_eq!(card.read(cx).values().time_zone.as_deref(), Some(expected));
            assert_eq!(window.find_by_label(expected).focused(), Some(true));
        })
        .unwrap();
    }
}
