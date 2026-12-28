use super::*;

#[gpui::test]
fn empty_auto_grow_textarea_fits_its_line_at_fractional_scale(cx: &mut TestAppContext) {
    let (height, scroll, line) = textarea_layout(cx, 5. / 3., "", 1, 8);
    assert!(
        height >= line && height < line * 2.,
        "{height:?} for {line:?}"
    );
    assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
}

#[gpui::test]
fn focused_input_asks_its_scroll_container_to_reveal_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let list_state = ListState::new(2, ListAlignment::Top, px(0.));
    let mut input = None;
    let window = cx.open_window(size(px(240.), px(200.)), |window, cx| {
        let state = cx.new(|cx| crate::input::InputState::new(window, cx));
        input = Some(state.clone());
        RevealHarness {
            input: state,
            list: list_state.clone(),
            show_input: true,
        }
    });
    let input = input.unwrap();
    let view = window.root(cx).unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
    };
    let revealed = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let bounds = input.read(cx).input_bounds();
            bounds.top() >= px(0.) && bounds.bottom() <= window.viewport_size().height
        })
    };
    let at_top = || {
        list_state.logical_scroll_top().item_ix == 0
            && list_state.logical_scroll_top().offset_in_item == px(0.)
    };

    draw(&mut cx);
    assert!(at_top());
    assert!(!revealed(&mut cx));

    // Gaining focus reveals the input.
    cx.update(|window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
    draw(&mut cx);
    draw(&mut cx);
    assert!(!at_top());
    assert!(revealed(&mut cx));

    // Scrolling away while focused is left alone.
    list_state.scroll_to(ListOffset::default());
    draw(&mut cx);
    draw(&mut cx);
    assert!(at_top());

    // A temporarily unmounted input does not prepaint while unfocused.
    // Its blur event must still reset the reveal cache before remounting.
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.show_input = false;
            window.blur(cx);
            cx.notify();
        });
    });
    draw(&mut cx);
    input.read_with(&cx, |state, _| assert!(state.revealed_viewport.is_none()));
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.show_input = true;
            input.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
        });
    });
    draw(&mut cx);
    draw(&mut cx);
    assert!(!at_top());
    assert!(revealed(&mut cx));

    list_state.scroll_to(ListOffset::default());
    draw(&mut cx);
    draw(&mut cx);
    assert!(at_top());

    // A smaller visible area (an on-screen keyboard) reveals it again.
    cx.simulate_resize(size(px(240.), px(195.)));
    draw(&mut cx);
    draw(&mut cx);
    assert!(!at_top());
    assert!(revealed(&mut cx));
}

#[gpui::test]
fn selection_paths_follow_the_input_and_its_menu_focus(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, "alpha beta", false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let menu_focus = cx.focus_handle();
        let other_focus = cx.focus_handle();
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..5, cx);
            state.focus(window, cx);
        });

        let selection_paths = |window: &mut Window, cx: &mut App| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.clone().unwrap();
            let mut bounds = state.input_bounds;
            TextElement::new(editor.clone()).layout_selections(&layout, &mut bounds, window, cx)
        };
        let focused_paths = selection_paths(window, cx).len();
        assert!(focused_paths > 0);

        editor.update(cx, |state, cx| {
            state.set_selection_focus(Some(menu_focus.clone()), cx);
        });
        menu_focus.focus(window, cx);
        assert!(!editor.read(cx).focus_handle.is_focused(window));
        assert_eq!(selection_paths(window, cx).len(), focused_paths);
        // The opening frame can still use the input's old focus. Check
        // another frame with the menu already focused as well.
        assert_eq!(selection_paths(window, cx).len(), focused_paths);

        other_focus.focus(window, cx);
        assert!(selection_paths(window, cx).is_empty());
        assert_eq!(editor.read(cx).selected_range(), 0..5);

        menu_focus.focus(window, cx);
        editor.update(cx, |state, cx| state.set_selection_focus(None, cx));
        assert!(selection_paths(window, cx).is_empty());
        editor.update(cx, |state, cx| state.focus(window, cx));
        assert_eq!(selection_paths(window, cx).len(), focused_paths);

        // Retaining the input must not keep a removed menu alive.
        let weak_menu = menu_focus.downgrade();
        editor.update(cx, |state, cx| {
            state.set_selection_focus(Some(menu_focus.clone()), cx);
        });
        menu_focus.focus(window, cx);
        drop(menu_focus);
        assert!(weak_menu.upgrade().is_none());
        assert!(selection_paths(window, cx).is_empty());
    });
}

/// Paints an input moved by its parent, then counts the views a draw with
/// nothing else to do builds: a notify during a draw only marks a view
/// dirty, for the next draw. Only GPUI Fast reuses a clean view.
#[cfg(feature = "gpui-fast")]
#[gpui::test]
fn an_input_moved_by_its_parent_is_dirty_only_while_focused(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    struct Moved {
        input: Entity<crate::input::InputState>,
        top: Rc<Cell<f32>>,
        width: Rc<Cell<f32>>,
    }

    impl Render for Moved {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().pt(px(self.top.get())).child(
                div()
                    .w(px(self.width.get()))
                    .child(crate::input::Input::new(&self.input)),
            )
        }
    }

    cx.update(crate::init);
    let (top, width) = (Rc::new(Cell::new(0.)), Rc::new(Cell::new(200.)));
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
        let state = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
        input = Some(state.clone());
        Moved {
            input: state,
            top: top.clone(),
            width: width.clone(),
        }
    });
    let input = input.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    let dirty_after_painting_at = |y: f32, cx: &mut VisualTestContext| {
        top.set(y);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            let built = window.layout_stats().views_built;
            window.draw(cx).clear(cx);
            window.layout_stats().views_built - built
        })
    };

    for y in [10., 20., 30., 10.] {
        assert_eq!(
            dirty_after_painting_at(y, &mut cx),
            0,
            "moved to {y}, not focused"
        );
    }

    width.set(240.);
    assert_ne!(dirty_after_painting_at(30., &mut cx), 0, "a new size");

    cx.update(|window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
    dirty_after_painting_at(30., &mut cx);
    assert_ne!(dirty_after_painting_at(40., &mut cx), 0, "moved, focused");
}

#[gpui::test]
fn a_focused_input_reports_a_moved_caret_to_the_platform(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, "alpha beta", false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        // `invalidate_character_coordinates` asks for the caret on the
        // next frame, which is what tells the platform where it is.
        let frame = |window: &mut Window, cx: &mut App| {
            window.draw(cx).clear(cx);
            window.simulate_next_frame(cx)
        };
        frame(window, cx);
        assert_eq!(frame(window, cx), 0, "not focused");
        editor.update(cx, |state, cx| state.focus(window, cx));
        assert_eq!(frame(window, cx), 1, "focused");
        assert_eq!(frame(window, cx), 0, "the caret stands still");
        editor.update(cx, |state, cx| state.set_selected_range(5..5, cx));
        assert_eq!(frame(window, cx), 1, "the caret moved");
        assert_eq!(frame(window, cx), 0, "the caret stands still");

        cx.focus_handle().focus(window, cx);
        assert_eq!(frame(window, cx), 0, "not focused");
        editor.update(cx, |state, cx| state.focus(window, cx));
        assert_eq!(frame(window, cx), 1, "focused again");
    });
}

#[gpui::test]
fn a_folded_line_shows_its_placeholder_right_after_the_text_and_unfolds_on_click(
    cx: &mut TestAppContext,
) {
    let text = "top {\nhidden\n}\nlast";
    let (editor, window) = decoration_editor(cx, text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let drawn = Rc::new(std::cell::RefCell::new(Vec::new()));
    let at = cx.update(|window, cx| {
        editor.update(cx, |state, cx| {
            let drawn = drawn.clone();
            let renderer: FoldPlaceholderRenderer = Rc::new(move |line| {
                drawn.borrow_mut().push(line);
                div().w(px(20.)).h(px(10.)).into_any_element()
            });
            state.set_fold_placeholder_renderer(Some(renderer), cx);
            state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
        });
        window.draw(cx).clear(cx);
        assert!(drawn.borrow().is_empty(), "no placeholder for an open fold");

        editor.update(cx, |state, _| state.display_map.set_folded(0, true));
        window.draw(cx).clear(cx);
        assert_eq!(*drawn.borrow(), vec![0]);

        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        let line = layout.line(0).unwrap();
        let end =
            state.input_bounds.origin.x + layout.line_number_width + line.wrapped_lines[0].width;
        point(
            end + px(10.),
            state.input_bounds.origin.y + layout.line_height.half(),
        )
    });

    // The 10 px placeholder sits in the middle of the row; the row's top
    // edge above it is still text.
    let above = point(at.x, at.y - px(6.));
    cx.simulate_mouse_down(above, MouseButton::Left, gpui::Modifiers::default());
    cx.update(|_, cx| assert!(editor.read(cx).display_map.is_folded_at(0)));
    cx.simulate_mouse_down(at, MouseButton::Left, gpui::Modifiers::default());
    cx.update(|_, cx| assert!(!editor.read(cx).display_map.is_folded_at(0)));
}
