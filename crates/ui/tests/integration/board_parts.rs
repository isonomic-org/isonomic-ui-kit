// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of a drawing tool's bars and panels.

use isonomic_ui::component::{
    Disableable as _,
    button::Button,
    color_swatches::{ColorSwatches, Swatch},
    toolbar::{Toolbar, ToolbarGroup},
};
use isonomic_ui::test::{TestSupportExt as _, TestWindowExt};
use isonomic_ui::{
    AnyElement, Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Role, Styled as _, TestAppContext, VisualTestContext, Window, div, hsla, px, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

struct Page(Box<dyn Fn() -> AnyElement>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.0)())
    }
}

fn open(
    cx: &mut TestAppContext,
    page: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Page(Box::new(page)));
    cx.simulate_resize(size(px(600.), px(400.)));
    settle(cx);
    cx
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.refresh();
            window.render_frame(cx);
        });
        cx.run_until_parked();
    }
}

fn swatches(chosen: &Rc<Cell<Option<usize>>>, disabled: bool) -> AnyElement {
    let choose = chosen.clone();
    ColorSwatches::new("fill")
        .accessibility_label("Fill")
        .child(Swatch::none("None"))
        .child(Swatch::new("Blue", hsla(0.6, 0.8, 0.5, 1.)))
        .child(Swatch::new("Red", hsla(0., 0.8, 0.5, 1.)).outline())
        .selected_index(chosen.get())
        .disabled(disabled)
        .on_click(move |index, window, _| {
            choose.set(Some(*index));
            window.refresh();
        })
        .into_any_element()
}

#[isonomic_ui::test]
fn a_color_is_chosen_with_the_pointer_and_the_arrow_keys(cx: &mut TestAppContext) {
    let chosen = Rc::new(Cell::new(None));
    let shown = chosen.clone();
    let cx = open(cx, move || swatches(&shown, false));
    cx.update(|window, cx| {
        let row = window.find("fill");
        assert_eq!(
            (row.role(), row.label()),
            (Some(Role::RadioGroup), Some("Fill"))
        );
        let blue = window.find(1usize);
        assert_eq!(
            (blue.role(), blue.label(), blue.selected()),
            (Some(Role::RadioButton), Some("Blue"), Some(false))
        );
        window.click(1usize, cx);
    });
    assert_eq!(chosen.get(), Some(1));
    settle(cx);
    cx.update(|window, cx| {
        assert_eq!(window.find(1usize).selected(), Some(true));
        window.press("right", cx);
    });
    assert_eq!(chosen.get(), Some(2));
    settle(cx);
    // It goes round at the end, and Tab leaves the row.
    cx.update(|window, cx| window.press("right", cx));
    assert_eq!(chosen.get(), Some(0));
    settle(cx);
    cx.update(|window, cx| window.press("end", cx));
    assert_eq!(chosen.get(), Some(2));
}

#[isonomic_ui::test]
fn disabled_colors_take_no_press(cx: &mut TestAppContext) {
    let chosen = Rc::new(Cell::new(Some(1)));
    let shown = chosen.clone();
    let cx = open(cx, move || swatches(&shown, true));
    cx.update(|window, cx| {
        assert_eq!(window.find(1usize).disabled(), Some(true));
        window.click(2usize, cx);
        window.focus_next(cx);
        assert!(window.focused(cx).is_none());
    });
    assert_eq!(chosen.get(), Some(1));
}

type Log = Rc<RefCell<Vec<&'static str>>>;

const TOOLS: [&str; 6] = ["a", "b", "c", "d", "e", "f"];

/// Three groups of two buttons in a box `width` wide, or as wide as they need
/// up to that.
fn bar(width: f32, hug: bool, log: &Log) -> AnyElement {
    let mut bar = Toolbar::new("tools").overflow_menu();
    for (ix, pair) in TOOLS.chunks(2).enumerate() {
        if ix > 0 {
            bar = bar.separator();
        }
        bar = bar.child(
            ToolbarGroup::new(("group", ix)).children(pair.iter().map(|name| {
                let log = log.clone();
                Button::new(*name)
                    .label(*name)
                    .w(px(40.))
                    .on_click(move |_, _, _| log.borrow_mut().push(name))
            })),
        );
    }
    let surface = div().id("surface").test_support().child(bar);
    match hug {
        true => surface.absolute().max_w(px(width)),
        false => surface.w(px(width)),
    }
    .into_any_element()
}

fn shown(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| {
        TOOLS
            .iter()
            .filter(|name| window.try_find(**name).is_some())
            .count()
    })
}

#[isonomic_ui::test]
fn a_narrow_toolbar_keeps_the_rest_behind_a_button(cx: &mut TestAppContext) {
    let log = Log::default();
    let width = Rc::new(Cell::new(500.));
    let (page_log, page_width) = (log.clone(), width.clone());
    let cx = open(cx, move || bar(page_width.get(), false, &page_log));
    assert_eq!(shown(cx), 6);
    cx.update(|window, _| assert!(window.try_find("toolbar-more").is_none()));

    width.set(170.);
    settle(cx);
    assert_eq!(shown(cx), 2);
    cx.update(|window, cx| {
        let more = window.find("toolbar-more").bounds();
        assert!(more.right() <= window.find("surface").bounds().right());
        assert!(more.left() >= window.find("b").bounds().right());
        window.click("toolbar-more", cx);
    });
    settle(cx);
    assert_eq!(shown(cx), 6);
    cx.update(|window, cx| {
        window.click("f", cx);
        window.press("escape", cx);
    });
    assert_eq!(*log.borrow(), ["f"]);

    // They come back with the room.
    width.set(500.);
    settle(cx);
    assert_eq!(shown(cx), 6);
    cx.update(|window, _| {
        assert!(window.try_find("toolbar-more").is_none());
        let tops = TOOLS.map(|name| window.find(name).bounds().top());
        assert!(tops.iter().all(|top| *top == tops[0]));
    });
}

#[isonomic_ui::test]
fn a_toolbar_on_a_surface_of_its_own_grows_back(cx: &mut TestAppContext) {
    let log = Log::default();
    let width = Rc::new(Cell::new(170.));
    let page_width = width.clone();
    let cx = open(cx, move || bar(page_width.get(), true, &log));
    assert_eq!(shown(cx), 2);
    cx.update(|window, _| assert!(window.find("surface").bounds().size.width <= px(170.)));
    width.set(500.);
    settle(cx);
    assert_eq!(shown(cx), 6);
    // And is no wider than its items.
    cx.update(|window, _| assert!(window.find("surface").bounds().size.width < px(320.)));
}

/// Groups of `count` buttons, each `button` wide, in a box `width` wide.
fn groups(width: f32, button: f32, counts: &[usize]) -> AnyElement {
    let mut names = 0usize;
    let mut bar = Toolbar::new("tools").overflow_menu();
    for (ix, count) in counts.iter().enumerate() {
        bar = bar.child(
            ToolbarGroup::new(("group", ix)).children((0..*count).map(|_| {
                names += 1;
                Button::new(("tool", names)).label("a").w(px(button))
            })),
        );
    }
    div().w(px(width)).child(bar).into_any_element()
}

fn tools(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| {
        (1..=20usize)
            .filter(|ix| window.try_find(("tool", *ix)).is_some())
            .count()
    })
}

#[isonomic_ui::test]
fn tools_that_get_narrower_come_back(cx: &mut TestAppContext) {
    let button = Rc::new(Cell::new(90.));
    let shown = button.clone();
    let cx = open(cx, move || groups(300., shown.get(), &[2, 2, 2]));
    assert_eq!(tools(cx), 2);
    button.set(40.);
    settle(cx);
    assert_eq!(tools(cx), 6);
}

#[isonomic_ui::test]
fn a_long_group_stays_inside_the_popover(cx: &mut TestAppContext) {
    let cx = open(cx, || groups(200., 40., &[1, 10]));
    cx.update(|window, cx| window.click("toolbar-more", cx));
    settle(cx);
    assert_eq!(tools(cx), 11);
    cx.update(|window, _| {
        let rest = ElementId::NamedChild(Arc::new("tools".into()), "rest".into());
        let content = window.find(rest).bounds();
        assert!(window.find(("tool", 2usize)).bounds().left() >= content.left());
        assert!(window.find(("tool", 11usize)).bounds().right() <= content.right());
    });
}

#[isonomic_ui::test]
fn the_popover_stays_open_when_a_group_joins_the_bar(cx: &mut TestAppContext) {
    let counts = Rc::new(RefCell::new(vec![2usize, 2, 2]));
    let shown = counts.clone();
    let cx = open(cx, move || groups(150., 40., &shown.borrow()));
    assert_eq!(tools(cx), 2);
    cx.update(|window, cx| window.click("toolbar-more", cx));
    settle(cx);
    assert_eq!(tools(cx), 6);
    counts.borrow_mut().push(2);
    settle(cx);
    assert_eq!(tools(cx), 8);
    cx.update(|window, cx| window.press("escape", cx));
    settle(cx);
    assert_eq!(tools(cx), 2);
}

#[isonomic_ui::test]
fn a_group_that_grows_while_the_popover_is_open_stays_inside_it(cx: &mut TestAppContext) {
    let counts = Rc::new(RefCell::new(vec![1usize, 2]));
    let shown = counts.clone();
    let cx = open(cx, move || groups(100., 40., &shown.borrow()));
    assert_eq!(tools(cx), 1);
    cx.update(|window, cx| window.click("toolbar-more", cx));
    settle(cx);
    assert_eq!(tools(cx), 3);
    // Ten buttons are wider than the popover's narrowest row.
    *counts.borrow_mut() = vec![1, 10];
    settle(cx);
    assert_eq!(tools(cx), 11);
    cx.update(|window, _| {
        let rest = ElementId::NamedChild(Arc::new("tools".into()), "rest".into());
        let content = window.find(rest).bounds();
        assert!(window.find(("tool", 11usize)).bounds().right() <= content.right());
    });
}

/// Opens the popover of a bar 150 wide and moves focus to a tool in it.
fn focus_in_popover(cx: &mut VisualTestContext) -> usize {
    assert_eq!(tools(cx), 2);
    cx.update(|window, cx| window.click("toolbar-more", cx));
    settle(cx);
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.press("right", cx);
    });
    settle(cx);
    let focused = cx.update(|window, _| {
        (3..=6usize).find(|ix| window.find(("tool", *ix)).focused() == Some(true))
    });
    focused.expect("a tool in the popover holds focus")
}

#[isonomic_ui::test]
fn focus_comes_back_to_the_bar_with_its_item(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(150.));
    let shown = width.clone();
    let cx = open(cx, move || groups(shown.get(), 40., &[2, 2, 2]));
    let focused = focus_in_popover(cx);

    width.set(500.);
    settle(cx);
    assert_eq!(tools(cx), 6);
    cx.update(|window, _| {
        assert!(window.try_find("toolbar-more").is_none());
        assert_eq!(window.find(("tool", focused)).focused(), Some(true));
    });
}

#[isonomic_ui::test]
fn focus_stays_with_an_item_that_joins_the_bar_while_the_popover_is_open(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(150.));
    let shown = width.clone();
    let cx = open(cx, move || groups(shown.get(), 40., &[2, 2, 2]));
    let focused = focus_in_popover(cx);
    assert!(focused <= 4, "the second group holds focus");

    // Room for two groups and the button.
    width.set(230.);
    settle(cx);
    cx.update(|window, _| {
        assert!(window.try_find("toolbar-more").is_some());
        assert_eq!(window.find(("tool", focused)).focused(), Some(true));
    });
}
