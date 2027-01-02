// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Path breadcrumb: where you are as a trail of places, folding the middle into a menu when it's long.
//!
//! The first place and the last few always show; the ones between fold into
//! a "…" button whose menu lists them. Every place but the current one is a
//! link, a Tab stop with its own hover and pressed look; the current place
//! answers the same way and moves to itself. Places are split by the
//! separator, a slash by default, and the first can lead with an icon. A copy button,
//! off by default, puts the whole path on the clipboard as text.

use std::rc::Rc;

use crate::common::KeyStopExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    menu::{DropdownMenu as _, PopupMenuItem},
    press_fills,
};
use isonomic_ui::{
    App, ClipboardItem, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

/// Which places show and which fold: indexes shown, with `None` where the fold goes.
pub fn trail_layout(count: usize, keep_last: usize) -> Vec<Option<usize>> {
    let keep_last = keep_last.max(1);
    if count <= keep_last + 2 {
        return (0..count).map(Some).collect();
    }
    let mut out = vec![Some(0), None];
    out.extend((count - keep_last..count).map(Some));
    out
}

type GoHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A trail of places.
#[derive(IntoElement)]
pub struct PathBreadcrumb {
    id: ElementId,
    style: StyleRefinement,
    places: Vec<SharedString>,
    keep_last: usize,
    separator: SharedString,
    icon: Option<IconName>,
    copyable: bool,
    on_go: Option<GoHandler>,
}

impl PathBreadcrumb {
    /// Create a trail from the first place to the current one.
    pub fn new(id: impl Into<ElementId>, places: Vec<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            places,
            keep_last: 2,
            separator: "/".into(),
            icon: None,
            copyable: false,
            on_go: None,
        }
    }

    /// Add a button at the end that copies the whole path. Off by default.
    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    /// Keep this many places at the end before folding. Two by default.
    pub fn keep_last(mut self, count: usize) -> Self {
        self.keep_last = count.max(1);
        self
    }

    /// Lead the first place with this icon, such as the workspace's.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set the text drawn between places, which the copy button also joins
    /// them with. A slash by default.
    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.separator = separator.into();
        self
    }

    /// Run with the index of the place clicked.
    pub fn on_go(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_go = Some(Rc::new(handler));
        self
    }
}

impl Styled for PathBreadcrumb {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PathBreadcrumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let chip = theme.muted;
        let count = self.places.len();
        let layout = trail_layout(count, self.keep_last);
        let folded: Vec<usize> = if layout.contains(&None) {
            (1..count - self.keep_last).collect()
        } else {
            Vec::new()
        };
        let joined = self
            .places
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(&format!(" {} ", self.separator));

        let mut items: Vec<isonomic_ui::AnyElement> = Vec::new();
        for (n, slot) in layout.iter().enumerate() {
            if n > 0 {
                items.push(
                    div()
                        .px_0p5()
                        .text_color(quiet)
                        .child(self.separator.clone())
                        .into_any_element(),
                );
            }
            match slot {
                Some(ix) => {
                    let ix = *ix;
                    let current = ix + 1 == count;
                    let go = self.on_go.clone();
                    let (fade, on_hover) = look::tracked_hover(
                        ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("place-hover-{ix}").into(),
                        ),
                        true,
                        window,
                        cx,
                    );
                    let hover_fill = crate::common::faded(chip, fade);
                    let (_, held) = press_fills(chip, cx);
                    let lead = self.icon.clone().filter(|_| ix == 0);
                    items.push(
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("place-{ix}").into(),
                            ))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .min_w_0()
                            .max_w(px(if current { 260. } else { 180. }))
                            .px_1()
                            .rounded(corner::sm(cx))
                            .when(current, |this| this.text_color(ink).font_medium())
                            .when(!current, |this| {
                                this.text_color(look::mix(quiet, ink, fade))
                            })
                            .bg(hover_fill)
                            .active(move |style| style.bg(held))
                            .cursor_pointer()
                            .key_stop_inside(cx)
                            .on_hover(on_hover)
                            .on_click(move |_, window, cx| {
                                if let Some(go) = &go {
                                    go(ix, window, cx);
                                }
                            })
                            .when_some(lead, |this, icon| {
                                this.child(Icon::new(icon).small().text_color(quiet).flex_none())
                            })
                            .role(Role::Link)
                            .aria_label(if current {
                                format!("{}, current", self.places[ix])
                            } else {
                                self.places[ix].to_string()
                            })
                            .child(div().min_w_0().truncate().child(self.places[ix].clone()))
                            .into_any_element(),
                    );
                }
                None => {
                    let go = self.on_go.clone();
                    let entries: Vec<(usize, SharedString)> = folded
                        .iter()
                        .map(|ix| (*ix, self.places[*ix].clone()))
                        .collect();
                    items.push(
                        Button::new(ElementId::NamedChild(self.id.clone().into(), "fold".into()))
                            .xsmall()
                            .ghost()
                            .w(px(26.))
                            .h(px(22.))
                            .icon(IconName::Ellipsis)
                            .accessibility_label(format!("{} more places", entries.len()))
                            .dropdown_menu(move |menu, window, _| {
                                entries
                                    .iter()
                                    .fold(menu, |menu, (ix, name)| {
                                        let go = go.clone();
                                        let ix = *ix;
                                        menu.item(PopupMenuItem::new(name.clone()).on_click(
                                            move |_, window, cx| {
                                                if let Some(go) = &go {
                                                    go(ix, window, cx);
                                                }
                                            },
                                        ))
                                    })
                                    .when(window.last_input_was_keyboard(), |menu| {
                                        menu.focus_first_item()
                                    })
                            })
                            .into_any_element(),
                    );
                }
            }
        }

        h_flex()
            .id(self.id.clone())
            .gap_1()
            .min_w_0()
            .text_body_large()
            .role(Role::Navigation)
            .aria_label(format!("Path: {joined}"))
            .children(items)
            .when(self.copyable, |this| {
                this.child(
                    Button::new(ElementId::NamedChild(self.id.clone().into(), "copy".into()))
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .accessibility_label("Copy the path")
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(joined.clone()))
                        }),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn keyboard_open_starts_at_the_first_folded_place(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            AppContext as _, Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };
        use std::cell::Cell;

        struct Trail(Rc<Cell<Option<usize>>>);
        impl Render for Trail {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let picked = self.0.clone();
                let places = ["Root", "Clients", "Invoices", "March", "Review"]
                    .map(SharedString::from)
                    .to_vec();
                PathBreadcrumb::new("path", places).on_go(move |ix, _, _| picked.set(Some(ix)))
            }
        }
        cx.update(isonomic_ui::init);
        let picked = Rc::new(Cell::new(None));
        let (window, _) = cx.update(|cx| {
            isonomic_ui::open_window(Default::default(), cx, |_, cx| {
                cx.new(|_| Trail(picked.clone()))
            })
            .expect("open breadcrumb test window")
        });
        let press = |key: &str, cx: &mut isonomic_ui::TestAppContext| {
            cx.update_window(window, |_, window, cx| window.press(key, cx))
                .unwrap();
            cx.run_until_parked();
        };
        let inspect = |active: Option<&str>, cx: &mut isonomic_ui::TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                if let Some(active) = active {
                    assert_eq!(window.find("popup-menu").focused(), Some(true));
                    let menu = window.within("popup-menu");
                    assert_eq!(menu.find_by_label(active).selected(), Some(true));
                } else {
                    assert!(window.try_find("popup-menu").is_none());
                    assert_eq!(window.find_by_label("2 more places").focused(), Some(true));
                }
            })
            .unwrap();
        };
        cx.update_window(window, |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.focus_next(cx);
        })
        .unwrap();
        press("tab", cx);
        inspect(None, cx);
        press("enter", cx);
        inspect(Some("Clients"), cx);
        press("down", cx);
        inspect(Some("Invoices"), cx);
        press("escape", cx);
        assert_eq!(picked.get(), None);
        inspect(None, cx);
        press("enter", cx);
        inspect(Some("Clients"), cx);
        press("enter", cx);
        assert_eq!(picked.get(), Some(1));
    }

    #[test]
    fn long_trails_fold_the_middle() {
        assert_eq!(trail_layout(3, 2), [Some(0), Some(1), Some(2)]);
        assert_eq!(trail_layout(4, 2), [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(trail_layout(6, 2), [Some(0), None, Some(4), Some(5)]);
    }
}
