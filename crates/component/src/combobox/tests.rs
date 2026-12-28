use std::{cell::Cell, rc::Rc};

use gpui::{
    AppContext as _, Bounds, Context, Entity, Modifiers, MouseButton, MouseDownEvent, Pixels,
    Point, Subscription, TestAppContext, point, px, size,
};

use crate::{
    IndexPath,
    combobox::{Combobox, ComboboxEvent, ComboboxState},
    searchable_list::{
        SearchableListChange, SearchableListDelegate, SearchableListItem, SearchableListState,
        SearchableVec,
    },
};

struct TestComboboxEventCollector {
    event_count: Rc<Cell<usize>>,
    _subscription: Subscription,
}

// Delegate that vetoes all selections via on_will_change by ignoring the changes.
struct VetoDelegate(SearchableVec<&'static str>);

struct RedirectDelegate {
    items: SearchableVec<&'static str>,
    confirmations: Rc<Cell<usize>>,
}

fn left_press(position: Point<Pixels>) -> MouseDownEvent {
    MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    }
}

// Suppress unused import warning for SearchableListState in test module.
#[allow(unused)]
fn _uses_state<D: SearchableListDelegate + 'static>(_: &SearchableListState<D>)
where
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
}
fn assert_filtered_row_replacement(cx: &mut TestAppContext, through_list: bool) {
    use crate::list::ListDelegate as _;

    cx.update(crate::init);
    let cx = cx.add_empty_window();
    let state = cx.update(|window, cx| {
        cx.new(|cx| {
            ComboboxState::new(
                SearchableVec::new(vec!["React", "Vue"]),
                vec![IndexPath::new(0)],
                window,
                cx,
            )
            .searchable(true)
        })
    });
    let collector = cx.update(|_, cx| cx.new(|cx| TestComboboxEventCollector::new(&state, cx)));

    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_open(true, cx);
            state.state.list.update(cx, |list, cx| {
                let _ = list
                    .delegate_mut()
                    .delegate
                    .perform_search("Vue", window, cx);
                list.set_selected_index(Some(IndexPath::new(0)), window, cx);
            });
            assert_eq!(state.selected_values(), vec!["React"]);
            assert_eq!(
                state
                    .state
                    .list
                    .read(cx)
                    .delegate()
                    .delegate
                    .item(IndexPath::new(0)),
                Some(&"Vue"),
            );
            if through_list {
                state.state.list.update(cx, |list, cx| {
                    list.delegate_mut().confirm(false, window, cx);
                });
            } else {
                state.handle_item_select(IndexPath::new(0), window, cx);
            }
        });
    });

    cx.update(|_, cx| {
        assert_eq!(state.read(cx).selected_values(), vec!["Vue"]);
        assert!(
            !state.read(cx).state.open,
            "single selection must close the popover"
        );
        assert_eq!(collector.read(cx).event_count.get(), 2);
    });
}

/// A page holding a combobox under retained views.
#[cfg(feature = "gpui-fast")]
mod retained {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, Window, div, px,
    };

    use crate::{
        combobox::{Combobox, ComboboxState},
        searchable_list::SearchableVec,
    };

    /// A page that shows a combobox and what it selected, counting its
    /// renders.
    struct Page {
        state: Entity<ComboboxState<SearchableVec<&'static str>>>,
        renders: Rc<Cell<usize>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let selected = self.state.read(cx).selected_values();
            div()
                .w(px(240.))
                .child(Combobox::new(&self.state))
                .child(format!("{selected:?}"))
        }
    }

    /// Drawing a combobox again changes nothing in it: the page around
    /// it, which reads its selection, is not built again for it.
    #[gpui::test]
    fn drawing_a_combobox_again_leaves_the_page_around_it_retained(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let renders = renders.clone();
            move |window, cx| {
                let items = SearchableVec::new(vec!["Rust", "Go", "C++"]);
                Page {
                    state: cx.new(|cx| ComboboxState::new(items, vec![], window, cx)),
                    renders,
                }
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let rendered = renders.get();
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        assert_eq!(renders.get(), rendered, "the page was built again");
    }
}

mod cases;
mod selection;
mod traits;
