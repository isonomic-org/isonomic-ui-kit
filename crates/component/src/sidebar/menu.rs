// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{
    ActiveTheme as _, Collapsible, Icon, IconName, Placement, Sizable as _, StyledExt,
    TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{ContextMenuExt, PopupMenu},
    sidebar::SidebarItem,
    tooltip::{ManagedTooltipExt as _, Tooltip},
    v_flex,
};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, percentage, prelude::FluentBuilder, px,
};
use isonomic_ui_base::TestSupportExt as _;
use isonomic_ui_base::{LogicalStyledExt as _, PressableExt as _};
use std::rc::Rc;

/// Up and Down walk the Tab order, which in a sidebar is its rows and group
/// labels in the order they are shown.
pub(super) fn arrow_keys_move_focus(event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.modifiers.modified() {
        return;
    }
    match event.keystroke.key.as_str() {
        "down" => window.focus_next(cx),
        "up" => window.focus_prev(cx),
        _ => return,
    }
    cx.stop_propagation();
}

/// Menu for the [`super::Sidebar`]
#[derive(Clone)]
pub struct SidebarMenu {
    style: StyleRefinement,
    collapsed: bool,
    items: Vec<SidebarMenuItem>,
}

impl SidebarMenu {
    /// Create a new SidebarMenu
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            items: Vec::new(),
            collapsed: false,
        }
    }

    /// Add a [`SidebarMenuItem`] child menu item to the sidebar menu.
    ///
    /// See also [`SidebarMenu::children`].
    pub fn child(mut self, child: impl Into<SidebarMenuItem>) -> Self {
        self.items.push(child.into());
        self
    }

    /// Add multiple [`SidebarMenuItem`] child menu items to the sidebar menu.
    pub fn children(
        mut self,
        children: impl IntoIterator<Item = impl Into<SidebarMenuItem>>,
    ) -> Self {
        self.items = children.into_iter().map(Into::into).collect();
        self
    }
}

impl Collapsible for SidebarMenu {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl SidebarItem for SidebarMenu {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();

        // Rows touch: 30 high on a 30 pitch.
        v_flex()
            // Fill the available width without growing vertically in content.
            .when(self.style.size.width.is_none(), |this| {
                this.w_full().min_w_0()
            })
            .refine_style(&self.style)
            .children(self.items.into_iter().enumerate().map(|(ix, item)| {
                let id = SharedString::from(format!("{}-{}", id, ix));
                item.collapsed(self.collapsed)
                    .render(id, window, cx)
                    .into_any_element()
            }))
    }
}

impl Styled for SidebarMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Menu item for the [`SidebarMenu`]
#[derive(Clone)]
pub struct SidebarMenuItem {
    icon: Option<Icon>,
    label: SharedString,
    accessibility_label: Option<SharedString>,
    label_style: StyleRefinement,
    style: StyleRefinement,
    handler: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
    active: bool,
    default_open: bool,
    click_to_open: bool,
    collapsed: bool,
    click_to_toggle: bool,
    children: Vec<Self>,
    suffix: Option<Rc<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>>,
    disabled: bool,
    context_menu: Option<Rc<dyn Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static>>,
    height: Option<Pixels>,
    focusable: bool,
    id: Option<ElementId>,
}

impl SidebarMenuItem {
    /// Create a new [`SidebarMenuItem`] with a label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            label: label.into(),
            accessibility_label: None,
            label_style: StyleRefinement::default(),
            style: StyleRefinement::default(),
            handler: Rc::new(|_, _, _| {}),
            active: false,
            collapsed: false,
            default_open: false,
            click_to_open: false,
            click_to_toggle: false,
            children: Vec::new(),
            suffix: None,
            disabled: false,
            context_menu: None,
            height: None,
            focusable: true,
            id: None,
        }
    }

    /// Give the row an id of its own, so a test can find it whatever its
    /// place in the menu: `window.find(id)` in a UI test. Without one the
    /// row's id is "item". The id must be unique among the rows of its menu.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Set the row's height while the sidebar is expanded. The default is 30 px.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Let the keyboard reach the row. Enabled by default.
    ///
    /// A focusable row is a Tab stop that shows a focus ring. Enter and
    /// Space press it, and Up and Down move to the row before and after it.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Set the icon for the menu item
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set the style for the label
    pub fn label_style(mut self, style: StyleRefinement) -> Self {
        self.label_style = style;
        self
    }

    /// Set the accessibility label of the item row.
    ///
    /// Defaults to the visible label text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set the active state of the menu item
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Add a click handler to the menu item
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handler = Rc::new(handler);
        self
    }

    /// Set the collapsed state of the menu item
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Set the default open state of the Submenu, default is `false`.
    ///
    /// This only used on initial render, the internal state will be used afterwards.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Set whether clicking the menu item open the submenu.
    ///
    /// Default is `false`.
    ///
    /// If `false` we only handle open/close via the caret button.
    pub fn click_to_open(mut self, click_to_open: bool) -> Self {
        self.click_to_open = click_to_open;
        self
    }

    /// Set whether clicking the menu item toggles the submenu.
    ///
    /// If click_to_open is `true`, this has no effect.
    ///
    /// Default is `false`.
    pub fn click_to_toggle(mut self, click_to_toggle: bool) -> Self {
        self.click_to_toggle = click_to_toggle;
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = impl Into<Self>>) -> Self {
        self.children = children.into_iter().map(Into::into).collect();
        self
    }

    /// Set the suffix for the menu item.
    pub fn suffix<F, E>(mut self, builder: F) -> Self
    where
        F: Fn(&mut Window, &mut App) -> E + 'static,
        E: IntoElement,
    {
        self.suffix = Some(Rc::new(move |window, cx| {
            builder(window, cx).into_any_element()
        }));
        self
    }

    /// Disable the row and skip it in keyboard navigation.
    pub fn disable(mut self, disable: bool) -> Self {
        self.disabled = disable;
        self
    }

    fn is_submenu(&self) -> bool {
        self.children.len() > 0
    }

    fn collapsed_tooltip(&self) -> Option<SharedString> {
        (self.collapsed && self.icon.is_some()).then(|| self.label.clone())
    }

    /// The hover tooltip: the label when the item is collapsed to its icon,
    /// or when the label is long enough that it may end in an ellipsis.
    fn hover_tooltip(&self) -> Option<SharedString> {
        const MAY_TRUNCATE: usize = 24;
        self.collapsed_tooltip().or_else(|| {
            (!self.collapsed && self.label.chars().count() > MAY_TRUNCATE)
                .then(|| self.label.clone())
        })
    }

    /// Accessible name for the submenu caret: the toggle is icon-only,
    /// so assistive tech needs the item it acts on.
    fn caret_accessibility_label(&self) -> SharedString {
        format!("Toggle {} submenu", self.label).into()
    }

    /// Set the context menu for the menu item.
    pub fn context_menu(
        mut self,
        f: impl Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(f));
        self
    }
}

impl FluentBuilder for SidebarMenuItem {}

impl Collapsible for SidebarMenuItem {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl SidebarItem for SidebarMenuItem {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let click_to_open = self.click_to_open;
        let click_to_toggle = self.click_to_toggle;
        let default_open = self.default_open;
        let collapsed_tooltip = self.hover_tooltip();
        let id = id.into();
        let label_text = self.label.clone();
        let accessibility_label = self.accessibility_label.clone();
        let is_submenu = self.is_submenu();
        let open_state = if is_submenu {
            Some(window.use_keyed_state(id.clone(), cx, |_, _| default_open))
        } else {
            None
        };
        let handler = self.handler.clone();
        let is_collapsed = self.collapsed;
        let is_active = self.active;
        let is_hoverable = !is_active && !self.disabled;
        let is_disabled = self.disabled;
        let is_focusable = self.focusable && !self.disabled;
        let row_height = self.height;
        let ring = cx.theme().ring;
        let is_open = open_state
            .as_ref()
            .map_or(false, |s| !is_collapsed && *s.read(cx));
        let rtl = isonomic_ui_base::LayoutDirection::global(cx).is_rtl();

        div()
            .id(id.clone())
            .test_support()
            .w_full()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .size_full()
                    .id(self.id.clone().unwrap_or_else(|| "item".into()))
                    .test_support()
                    .role(Role::TreeItem)
                    .aria_label(accessibility_label.unwrap_or_else(|| label_text.clone()))
                    .aria_selected(is_active)
                    .overflow_x_hidden()
                    .flex_shrink_0()
                    // A clear 2 px border at rest that the focus ring tints, so
                    // focusing a row moves nothing; the padding makes up the rest
                    // of the 6 px inset (8 px when collapsed).
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .map(|this| {
                        if is_collapsed {
                            this.p(px(6.))
                        } else {
                            this.px(px(4.))
                        }
                    })
                    .gap_x_2()
                    .rounded(cx.theme().radius * (4. / 3.))
                    // 13/20 rows in muted ink, full ink on the light wash
                    // under the pointer or when current.
                    .text_body()
                    .line_height(px(20.))
                    .text_color(crate::look::ink::muted(cx))
                    .refine_style(&self.style)
                    .when(is_focusable, |this| {
                        // Enter and Space press the row through its click.
                        // The arrows walk the Tab order, which in a sidebar
                        // is the rows in the order they are shown.
                        this.tab_index(0)
                            .focus_visible(move |style| style.border_color(ring))
                            .on_key_down(arrow_keys_move_focus)
                    })
                    .when(is_hoverable, |this| {
                        // Held, the wash deepens until the press lands.
                        let held = crate::press_fills(gpui::transparent_black(), cx).1;
                        let (wash, strong) =
                            (crate::look::ink::wash(cx), crate::look::ink::strong(cx));
                        this.hover(move |this| this.bg(wash).text_color(strong))
                            .active(move |this| this.bg(held).text_color(strong))
                    })
                    .when(is_active, |this| {
                        this.bg(crate::look::ink::wash(cx))
                            .text_color(crate::look::ink::strong(cx))
                    })
                    .when_some(self.icon.clone(), |this, icon| this.child(icon))
                    .when(is_collapsed, |this| {
                        this.justify_center().when(is_active, |this| {
                            this.bg(crate::look::ink::wash(cx))
                                .text_color(crate::look::ink::strong(cx))
                        })
                    })
                    .when(!is_collapsed, |this| {
                        this.h(row_height.unwrap_or(px(30.)))
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .flex_1()
                                    .min_w_0()
                                    .gap_x_2()
                                    .justify_between()
                                    .overflow_x_hidden()
                                    .child(
                                        // A block, not a flex row, so the text takes the
                                        // width that's left and ends in an ellipsis before
                                        // the suffix instead of being clipped mid-glyph.
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .refine_style(&self.label_style)
                                            .child(self.label.clone()),
                                    )
                                    .when_some(self.suffix.clone(), |this, suffix| {
                                        this.child(suffix(window, cx).into_any_element())
                                    }),
                            )
                            .when_some(open_state.clone(), |this, open_state| {
                                this.child(
                                    Button::new("caret")
                                        .xsmall()
                                        .ghost()
                                        .accessibility_label(self.caret_accessibility_label())
                                        .icon(
                                            // Points toward the end edge while
                                            // closed and turns down when open.
                                            Icon::new(if rtl {
                                                IconName::ChevronLeft
                                            } else {
                                                IconName::ChevronRight
                                            })
                                            .size_4()
                                            .when(
                                                is_open,
                                                |this| {
                                                    // A quarter turn toward down: clockwise
                                                    // from right, counter-clockwise from left.
                                                    this.rotate(percentage(
                                                        if rtl { 270. } else { 90. } / 360.,
                                                    ))
                                                },
                                            ),
                                        )
                                        .on_click({
                                            move |_, _, cx| {
                                                // Avoid trigger item click, just expand/collapse submenu
                                                cx.stop_propagation();
                                                open_state.update(cx, |is_open, cx| {
                                                    *is_open = !*is_open;
                                                    cx.notify();
                                                })
                                            }
                                        }),
                                )
                            })
                    })
                    .pressable(!is_disabled)
                    .when(is_disabled, |this| {
                        this.text_color(crate::look::ink::subtle(cx))
                    })
                    .when(!is_disabled, |this| {
                        this.on_click({
                            let open_state = open_state.clone();
                            move |ev, window, cx| {
                                if click_to_open {
                                    if let Some(ref s) = open_state {
                                        s.update(cx, |is_open: &mut bool, cx| {
                                            *is_open = true;
                                            cx.notify();
                                        });
                                    }
                                } else if click_to_toggle {
                                    if let Some(ref s) = open_state {
                                        s.update(cx, |is_open: &mut bool, cx| {
                                            *is_open = !*is_open;
                                            cx.notify();
                                        });
                                    }
                                }
                                handler(ev, window, cx)
                            }
                        })
                    })
                    .map(|this| {
                        if let Some(tooltip) = collapsed_tooltip {
                            this.managed_tooltip_at(Placement::Right, move |window, cx| {
                                Tooltip::new(tooltip.clone()).build(window, cx)
                            })
                        } else {
                            this
                        }
                    })
                    .map(|this| {
                        if let Some(context_menu) = self.context_menu {
                            this.context_menu(move |menu, window, cx| {
                                context_menu(menu, window, cx)
                            })
                            .into_any_element()
                        } else {
                            this.into_any_element()
                        }
                    }),
            )
            .when(is_open, |this| {
                this.child(
                    v_flex()
                        .id("submenu")
                        .border_s(gpui::px(1.), cx)
                        .border_color(crate::look::ink::hairline(cx))
                        .gap_1()
                        .ms(gpui::rems(0.875), cx)
                        .ps(gpui::rems(0.625), cx)
                        .py_0p5()
                        .children(self.children.into_iter().enumerate().map(|(ix, item)| {
                            let id = format!("{}-{}", id, ix);
                            item.render(id, window, cx).into_any_element()
                        })),
                )
            })
    }
}

impl Styled for SidebarMenuItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapsed_icon_item_uses_label_as_tooltip() {
        let item = SidebarMenuItem::new("Projects")
            .icon(Icon::default())
            .collapsed(true);

        assert_eq!(item.collapsed_tooltip().as_deref(), Some("Projects"));
    }

    #[test]
    fn expanded_or_iconless_item_has_no_collapsed_tooltip() {
        let expanded = SidebarMenuItem::new("Projects").icon(Icon::default());
        let iconless = SidebarMenuItem::new("Projects").collapsed(true);

        assert!(expanded.collapsed_tooltip().is_none());
        assert!(iconless.collapsed_tooltip().is_none());
    }

    #[test]
    fn long_expanded_labels_get_a_tooltip() {
        let long = SidebarMenuItem::new("Getting started with Isonomic Chat");
        let short = SidebarMenuItem::new("Projects");

        assert_eq!(
            long.hover_tooltip().as_deref(),
            Some("Getting started with Isonomic Chat")
        );
        assert!(short.hover_tooltip().is_none());
        assert!(long.collapsed(true).hover_tooltip().is_none());
    }

    #[test]
    fn submenu_caret_is_named_after_the_item() {
        let item =
            SidebarMenuItem::new("Projects").children(vec![SidebarMenuItem::new("Overview")]);

        assert_eq!(item.caret_accessibility_label(), "Toggle Projects submenu");
    }
}
