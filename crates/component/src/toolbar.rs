// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

mod fit;

use gpui::{
    Anchor, AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;
use std::sync::Arc;

use isonomic_ui_base::{
    LogicalStyledExt as _, Toolbar as BaseToolbar, ToolbarGroup as BaseToolbarGroup,
};

use rust_i18n::t;

use crate::{
    IconName, Sizable, Size, StyleSized as _, StyledExt as _, button::Button, popover::Popover,
    separator::Separator,
};

use self::fit::{Fit, FitState, MORE};

enum ToolbarItem {
    Sized(Box<dyn FnOnce(Size) -> AnyElement>),
    Content(AnyElement),
    Separator,
}

impl ToolbarItem {
    fn sized(item: impl Sizable + IntoElement + 'static) -> Self {
        Self::Sized(Box::new(move |size| {
            item.prepare_for_toolbar()
                .with_size(size)
                .into_any_element()
        }))
    }

    fn content(content: impl IntoElement) -> Self {
        Self::Content(content.into_any_element())
    }

    fn into_element(self, size: Size) -> AnyElement {
        match self {
            Self::Sized(item) => div()
                .flex()
                .items_center()
                .input_h(size)
                .child(item(size))
                .into_any_element(),
            Self::Content(content) => content,
            Self::Separator => div()
                .px_1()
                .child(Separator::vertical().h(px(16.)))
                .into_any_element(),
        }
    }
}

/// A semantic subgroup of toolbar controls that shares one accessible label
/// and propagates its size to every control added with `child` or `children`.
#[derive(IntoElement)]
pub struct ToolbarGroup {
    id: ElementId,
    style: StyleRefinement,
    size: Size,
    label: Option<SharedString>,
    children: SmallVec<[ToolbarItem; 4]>,
}

impl ToolbarGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            size: Size::Small,
            label: None,
            children: SmallVec::new(),
        }
    }

    /// Sets the accessible name announced for the group.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Append a control that inherits the group's final size.
    pub fn child(mut self, child: impl Sizable + IntoElement + 'static) -> Self {
        self.children.push(ToolbarItem::sized(child));
        self
    }

    /// Append controls that inherit the group's final size.
    pub fn children<T>(mut self, children: impl IntoIterator<Item = T>) -> Self
    where
        T: Sizable + IntoElement + 'static,
    {
        self.children
            .extend(children.into_iter().map(ToolbarItem::sized));
        self
    }

    /// Append non-sized content to the group.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.children.push(ToolbarItem::content(content));
        self
    }
}

impl ParentElement for ToolbarGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children
            .extend(elements.into_iter().map(ToolbarItem::Content));
    }
}

impl Styled for ToolbarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for ToolbarGroup {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = match size.into() {
            Size::Large => Size::Medium,
            size => size,
        };
        self
    }
}

impl RenderOnce for ToolbarGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = self.size;
        BaseToolbarGroup::new(self.id)
            .when_some(self.label, |this, label| this.label(label))
            .children(
                self.children
                    .into_iter()
                    .map(|item| item.into_element(size)),
            )
            .refine_style(&self.style)
    }
}

/// A transparent horizontal container for commands in a window, pane, or
/// section.
///
/// The toolbar owns layout and keyboard behavior while the surrounding header,
/// tab strip, or custom surface owns its background and border.
///
/// The bar exposes `Toolbar` semantics to assistive technology and owns
/// roving keyboard focus: when focus is on one of its controls, the arrow
/// keys move focus along the bar, wrapping around at the ends. Hosted inputs
/// keep their own arrow-key caret behavior; place them at the trailing end of
/// the bar.
///
/// `child` accepts [`Sizable`] controls and automatically applies the toolbar's
/// final size, regardless of builder order. Use `content` for separators,
/// labels, flexible spacers, and custom layout. Items render in source order,
/// matching Base UI's toolbar composition model. An icon-only button must
/// carry a tooltip and an accessible name.
///
/// The id keeps the toolbar's keyboard-focus state stable across frames;
/// give each toolbar in a window a distinct id.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use isonomic_ui::component::toolbar::Toolbar;
///
/// let _ = Toolbar::new("document-toolbar").content("Document");
/// ```
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    style: StyleRefinement,
    size: Size,
    disabled: bool,
    overflow: bool,
    items: SmallVec<[ToolbarItem; 4]>,
}

impl Toolbar {
    /// Create a new, empty [`Toolbar`] at [`Size::Small`].
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            size: Size::Small,
            disabled: false,
            overflow: false,
            items: SmallVec::new(),
        }
    }

    /// Disable the toolbar's roving keyboard navigation.
    /// Hosted controls must be disabled by their owner.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Move what does not fit into a popover behind a "More actions" button at
    /// the end of the bar, instead of running past its edge.
    ///
    /// Items leave from the end, each group as a whole, and come back when
    /// there is room. Without this, a bar that is too long can wrap onto more
    /// rows with `flex_wrap`.
    ///
    /// Every item keeps its own width, so a spacer that grows does nothing in
    /// such a bar.
    pub fn overflow_menu(mut self) -> Self {
        self.overflow = true;
        self
    }

    /// Append a line between groups. With [`overflow_menu`](Self::overflow_menu)
    /// a line that would end the bar is left out.
    pub fn separator(mut self) -> Self {
        self.items.push(ToolbarItem::Separator);
        self
    }

    /// Append a sized control. The toolbar applies its
    /// final size when it renders, so builder call order does not matter.
    pub fn child(mut self, child: impl Sizable + IntoElement + 'static) -> Self {
        self.items.push(ToolbarItem::sized(child));
        self
    }

    /// Append sized controls.
    pub fn children<T>(mut self, children: impl IntoIterator<Item = T>) -> Self
    where
        T: Sizable + IntoElement + 'static,
    {
        self.items
            .extend(children.into_iter().map(ToolbarItem::sized));
        self
    }

    /// Append non-sized content.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.items.push(ToolbarItem::content(content));
        self
    }

    /// Append non-sized content.
    pub fn contents(mut self, contents: impl IntoIterator<Item = AnyElement>) -> Self {
        self.items
            .extend(contents.into_iter().map(ToolbarItem::Content));
        self
    }
}

/// Generic [`ParentElement`] extension treats elements as non-sized content.
/// Prefer the inherent `child` / `children` methods for controls that should
/// inherit the toolbar size.
impl ParentElement for Toolbar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items
            .extend(elements.into_iter().map(ToolbarItem::Content));
    }
}

impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for Toolbar {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = match size.into() {
            Size::Large => Size::Medium,
            size => size,
        };
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let fit = self.overflow.then(|| {
            let items = std::mem::take(&mut self.items);
            render_fit(&self.id, items, size, self.disabled, window, cx)
        });
        let items = self.items.into_iter().map(|item| item.into_element(size));

        BaseToolbar::new(self.id)
            .disabled(self.disabled)
            .flex_row_dir(cx)
            .items_center()
            .flex_shrink_0()
            .map(|this| match size {
                Size::XSmall => this.min_h_7().p_1().gap_1().text_xs(),
                Size::Small => this.min_h_8().p_1().gap_1().text_sm(),
                _ => this.min_h_12().p_2().gap_2().text_sm(),
            })
            .when(fit.is_some(), |this| this.flex_shrink(1.).min_w_0())
            .refine_style(&self.style)
            .children(items)
            .children(fit)
    }
}

/// The items there is room for, and the rest behind a button.
fn render_fit(
    id: &ElementId,
    items: SmallVec<[ToolbarItem; 4]>,
    size: Size,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> Fit {
    let part = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
    let separators = items
        .iter()
        .map(|item| matches!(item, ToolbarItem::Separator))
        .collect();
    let gap = match size {
        Size::XSmall | Size::Small => window.rem_size() * 0.25,
        _ => window.rem_size() * 0.5,
    };
    let state = window.use_keyed_state(part("fit"), cx, |_, _| FitState::default());
    let total = items.len();
    let (held, open, widest, slots) = state.update(cx, |state, cx| {
        let held = state.prepare(separators, gap);
        let slots = state.slots(total, cx);
        (held, state.open, state.widest_rest(), slots)
    });
    let mut items = items.into_iter().zip(slots).enumerate();
    let fitting = items
        .by_ref()
        .take(held)
        .map(|(_, (item, slot))| in_slot(item.into_element(size), &slot))
        .collect();
    let (rest_ix, rest): (Vec<_>, Vec<_>) = items
        .filter(|(_, (item, _))| !matches!(item, ToolbarItem::Separator))
        .map(|(ix, (item, slot))| (ix, in_slot(item.into_element(size), &slot)))
        .unzip();
    state.update(cx, |state, _| state.set_rest(rest_ix));
    let measured = state.clone();
    let opened = state.clone();
    let more = Popover::new(part("more"))
        .anchor(Anchor::TopRight)
        .p_1()
        .open(open)
        .on_open_change(move |open, _, cx| {
            opened.update(cx, |state, cx| {
                state.open = *open;
                cx.notify();
            });
        })
        .trigger(
            Button::new("toolbar-more")
                .icon(IconName::Ellipsis)
                .tooltip(t!("AppBar.more"))
                .prepare_for_toolbar()
                .with_size(size)
                .w(MORE),
        )
        // The arrow keys move between these too.
        .child(
            BaseToolbar::new(part("rest")).disabled(disabled).child(
                div()
                    .flex()
                    .flex_wrap()
                    .flex_row_dir(cx)
                    .items_center()
                    .gap_1()
                    // Groups wrap, but none is wider than its row.
                    .max_w(widest.max(px(260.)))
                    .on_children_prepainted(move |bounds, window, cx| {
                        let changed = measured.update(cx, |state, _| state.measure_rest(&bounds));
                        if changed {
                            // Laid out again at the new widest, next frame.
                            let measured = measured.downgrade();
                            window.defer(cx, move |_, cx| {
                                measured.update(cx, |_, cx| cx.notify()).ok();
                            });
                        }
                    })
                    .children(rest),
            ),
        )
        .into_any_element();
    Fit::new(fitting, more, state)
}

/// An item, with the focus handle that tells whether it holds focus.
fn in_slot(item: AnyElement, slot: &FocusHandle) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .track_focus(slot)
        // Only a control in it takes focus on a press, never the slot.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .child(item)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::{Button, ButtonVariant};
    use gpui::{Context, Render, TestAppContext, div};
    use std::sync::{Arc, Mutex};

    #[derive(IntoElement)]
    struct SizeProbe {
        size: Size,
        observed: Arc<Mutex<Option<Size>>>,
    }

    impl SizeProbe {
        fn new(observed: Arc<Mutex<Option<Size>>>) -> Self {
            Self {
                size: Size::default(),
                observed,
            }
        }
    }

    impl Sizable for SizeProbe {
        fn with_size(mut self, size: impl Into<Size>) -> Self {
            self.size = size.into();
            self
        }
    }

    impl RenderOnce for SizeProbe {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            *self.observed.lock().unwrap() = Some(self.size);
            div()
        }
    }

    struct ToolbarHarness {
        items: [Arc<Mutex<Option<Size>>>; 3],
    }

    struct ToolbarGroupHarness {
        item: Arc<Mutex<Option<Size>>>,
    }

    impl Render for ToolbarGroupHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ToolbarGroup::new("group")
                .child(SizeProbe::new(self.item.clone()))
                .small()
        }
    }

    impl Render for ToolbarHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Toolbar::new("toolbar")
                .children(self.items.iter().cloned().map(SizeProbe::new))
                .small()
        }
    }

    #[test]
    fn test_toolbar_builder() {
        let toolbar = Toolbar::new("toolbar")
            .content("New")
            .content("Open")
            .content("Settings")
            .small();

        assert_eq!(toolbar.items.len(), 3);
        assert_eq!(toolbar.size, Size::Small);
    }

    #[test]
    fn test_toolbar_default() {
        let toolbar = Toolbar::new("toolbar");

        assert_eq!(toolbar.size, Size::Small);
        assert!(!toolbar.disabled);
        assert!(toolbar.items.is_empty());
    }

    #[test]
    fn large_size_falls_back_to_medium() {
        assert_eq!(Toolbar::new("toolbar").large().size, Size::Medium);
        assert_eq!(ToolbarGroup::new("group").large().size, Size::Medium);
    }

    #[test]
    fn toolbar_prepares_buttons_as_compact_ghost_commands() {
        let button = Button::new("command").prepare_for_toolbar();

        assert_eq!(button.variant(), ButtonVariant::Ghost);
        assert!(button.is_compact());
    }

    #[gpui::test]
    fn toolbar_size_propagates_to_items_independent_of_builder_order(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let expected = std::array::from_fn(|_| Arc::new(Mutex::new(None)));
        let items = expected.clone();
        let (_, cx) = cx.add_window_view(move |_, _| ToolbarHarness { items });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        for observed in expected {
            assert_eq!(*observed.lock().unwrap(), Some(Size::Small));
        }
    }

    #[gpui::test]
    fn toolbar_group_propagates_its_size_to_items(cx: &mut TestAppContext) {
        let item = Arc::new(Mutex::new(None));
        let observed = item.clone();
        let (_, cx) = cx.add_window_view(move |_, _| ToolbarGroupHarness { item });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        assert_eq!(*observed.lock().unwrap(), Some(Size::Small));
    }
}
