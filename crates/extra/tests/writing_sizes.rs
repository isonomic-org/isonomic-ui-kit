// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A component drawn while its input is still arriving already has the size
//! it will have once the text lands: the same component with every text
//! filled in, one line each, takes exactly the same room, in a headless
//! window.

use std::{cell::RefCell, rc::Rc};

use isonomic_ui::{
    AnyElement, AppContext as _, Bounds, Context, ElementId, Entity, IntoElement,
    ParentElement as _, Pixels, Point, Render, SharedString, Styled as _, TestAppContext, Window,
    WindowBounds, WindowOptions, base::Root, div, px, size, test::TestWindowExt as _,
};
use isonomic_ui_extra::{
    chart_card::{ChartCard, ChartSeries},
    form_card::{FieldKind, FormCard, FormField},
    question_card::{Question, QuestionCard, QuestionOption},
    quick_decision_list::{QuickDecision, QuickDecisionList},
    recommendation_card::{RecommendationCard, RecommendationOption},
    result_carousel::{ResultCarousel, ResultItem},
    sortable_table::{SortableTable, TableColumn, TableRow},
    stat_grid::{Stat, StatGrid},
    step_trail::{StepTrail, TrailStep, TrailSubstep},
};

type Build = Rc<dyn Fn(bool) -> AnyElement>;

/// Draws the component twice, filled in and while writing, one under the other.
struct Pair(Build);

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = |id: &'static str, element: AnyElement| {
            isonomic_ui::InteractiveElement::id(div(), id)
                .w(px(640.))
                .flex()
                .flex_col()
                .child(element)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .child(isonomic_ui::base::TestSupportExt::test_support(frame(
                "filled",
                (self.0)(false),
            )))
            .child(isonomic_ui::base::TestSupportExt::test_support(frame(
                "writing",
                (self.0)(true),
            )))
    }
}

/// Draws two entity cards, filled in and while writing, one under the other.
struct EntityPair<T: 'static>(Entity<T>, Entity<T>);

impl<T: Render> Render for EntityPair<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = |id: &'static str, element: AnyElement| {
            isonomic_ui::InteractiveElement::id(div(), id)
                .w(px(640.))
                .flex()
                .flex_col()
                .child(element)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .child(isonomic_ui::base::TestSupportExt::test_support(frame(
                "filled",
                self.0.clone().into_any_element(),
            )))
            .child(isonomic_ui::base::TestSupportExt::test_support(frame(
                "writing",
                self.1.clone().into_any_element(),
            )))
    }
}

/// The bounds of the filled-in and the writing component.
fn measure(cx: &mut TestAppContext, build: Build) -> (Bounds<Pixels>, Bounds<Pixels>) {
    measure_view(cx, move |_, _| Pair(build))
}

fn measure_view<V: Render>(
    cx: &mut TestAppContext,
    view: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> (Bounds<Pixels>, Bounds<Pixels>) {
    cx.update(isonomic_ui::init);
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(900.), px(1600.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| view(window, cx)),
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    let found = Rc::new(RefCell::new(None));
    let seen = found.clone();
    // A few frames, so anything that measures itself has settled.
    for _ in 0..3 {
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
    }
    cx.update_window(window.into(), move |_, window, _| {
        let id = |name: &str| ElementId::from(SharedString::from(name.to_string()));
        let filled = window.try_find(id("filled")).expect("filled").bounds();
        let writing = window.try_find(id("writing")).expect("writing").bounds();
        *seen.borrow_mut() = Some((filled, writing));
    })
    .unwrap();
    found.borrow().expect("measured")
}

fn same_size(cx: &mut TestAppContext, name: &str, build: Build) {
    check(name, measure(cx, build));
}

fn check(name: &str, (filled, writing): (Bounds<Pixels>, Bounds<Pixels>)) {
    assert!(
        filled.size.height > px(0.),
        "{name}: the filled-in component takes no room"
    );
    assert_eq!(
        filled.size, writing.size,
        "{name}: writing {writing:?} against filled in {filled:?}"
    );
}

/// `text` when filled in, nothing while writing.
fn text(writing: bool, text: &'static str) -> &'static str {
    if writing { "" } else { text }
}

#[isonomic_ui::test]
fn a_stat_grid_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "stat grid",
        Rc::new(|w| {
            let stat = |id: &'static str| {
                Stat::new(id, text(w, "Revenue"), text(w, "48.2k"))
                    .delta(4.2)
                    .trend([1., 3., 2., 4.])
                    .hint(text(w, "vs last week"))
                    .goal(0.4, text(w, "of target"))
            };
            StatGrid::new("stats", vec![stat("a"), stat("b"), stat("c")])
                .title(text(w, "This week"))
                .subtitle(text(w, "All stores"))
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_table_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "table",
        Rc::new(|w| {
            let columns = vec![
                TableColumn::text(text(w, "Client")),
                TableColumn::number(text(w, "Amount")).totalled(),
            ];
            let row = |id: &'static str| TableRow::new(id, vec![text(w, "Acme"), text(w, "$120")]);
            SortableTable::new("table", columns, vec![row("a"), row("b"), row("c")])
                .on_sort(|_, _, _| {})
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_step_trail_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "steps",
        Rc::new(|w| {
            StepTrail::new("steps")
                .title(text(w, "Set up the backend"))
                .step(TrailStep::new("a", text(w, "Create the database")))
                .step(
                    TrailStep::new("b", text(w, "Run the migrations"))
                        .substep(TrailSubstep::new(text(w, "Users table"))),
                )
                .step(TrailStep::new("c", text(w, "Seed the data")))
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_chart_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "chart",
        Rc::new(|w| {
            ChartCard::new("chart", text(w, "Sales"), ["Jan", "Feb", "Mar"])
                .subtitle(text(w, "By month"))
                .series(ChartSeries::new(text(w, "Online"), vec![3., 5., 4.]))
                .series(ChartSeries::new(text(w, "Stores"), vec![2., 1., 4.]))
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_carousel_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "carousel",
        Rc::new(|w| {
            let item = |id: &'static str| {
                ResultItem::new(id, text(w, "Harbour Hotel"))
                    .meta(text(w, "2 km from the centre"))
                    .price(text(w, "$180"))
                    .rating(4.5)
            };
            ResultCarousel::new("cards", text(w, "Hotels"), vec![item("a"), item("b")])
                .subtitle(text(w, "For two nights"))
                .on_action(|_, _, _| {})
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_recommendation_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "recommendation",
        Rc::new(|w| {
            RecommendationCard::new("pick")
                .title(text(w, "Recommendation"))
                .option(
                    RecommendationOption::new("a", text(w, "Refresh"))
                        .reason(text(w, "The data changed a lot since last week")),
                )
                .option(RecommendationOption::new("b", text(w, "Incremental")))
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_decision_list_keeps_its_size(cx: &mut TestAppContext) {
    same_size(
        cx,
        "decisions",
        Rc::new(|w| {
            QuickDecisionList::new("decisions")
                .decision(
                    QuickDecision::new("a", text(w, "Send it?")).detail(text(w, "To the team")),
                )
                .decision(QuickDecision::new("b", text(w, "Archive it?")))
                .writing(w)
                .into_any_element()
        }),
    );
}

#[isonomic_ui::test]
fn a_question_keeps_its_size(cx: &mut TestAppContext) {
    let question = |w: bool| {
        Question::new("db", text(w, "Which database?"))
            .option(QuestionOption::new("a", text(w, "SQLite")).summary(text(w, "One file")))
            .option(QuestionOption::new("b", text(w, "Postgres")).summary(text(w, "A server")))
            .writing(w)
    };
    check(
        "question",
        measure_view(cx, move |window, cx| {
            EntityPair(
                cx.new(|cx| QuestionCard::new(window, cx).questions([question(false)])),
                cx.new(|cx| QuestionCard::new(window, cx).questions([question(true)])),
            )
        }),
    );
}

#[isonomic_ui::test]
fn a_form_keeps_its_size(cx: &mut TestAppContext) {
    let form = |w: bool, window: &mut Window, cx: &mut Context<FormCard>| {
        let fields = vec![
            FormField::new("name", text(w, "Name"), FieldKind::Text).required(),
            FormField::new("note", text(w, "Note"), FieldKind::Note),
        ];
        FormCard::new(text(w, "Book a table"), fields, window, cx)
            .description(text(w, "For tonight"))
            .writing(w)
    };
    check(
        "form",
        measure_view(cx, move |window, cx| {
            EntityPair(
                cx.new(|cx| form(false, window, cx)),
                cx.new(|cx| form(true, window, cx)),
            )
        }),
    );
}
