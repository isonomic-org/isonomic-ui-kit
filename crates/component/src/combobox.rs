// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ClickEvent, Context, DismissEvent, Edges, ElementId,
    Entity, EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, Length,
    MouseDownEvent, ParentElement, Pixels, Render, RenderOnce, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, deferred, div,
    prelude::FluentBuilder, px, rems,
};

use isonomic_ui_base::LogicalStyledExt as _;
use rust_i18n::t;

pub use crate::select::Caret;

use crate::ThemeStyled as _;
use crate::{
    ActiveTheme, Disableable, ElementExt as _, Icon, IconName, IndexPath, Sizable, Size,
    StyleSized, StyledExt, h_flex,
    input::{clear_button, input_style},
    list::{List, ListState},
    searchable_list::{
        SearchableListAdapter, SearchableListChange, SearchableListDelegate, SearchableListItem,
        SearchableListState,
        state::{MenuSide, menu_popup},
    },
    sizing::DROPDOWN_LIST_PADDING,
    v_flex,
};
use isonomic_ui_base::{Combobox as BaseCombobox, GlobalState, PressableExt as _};

// MARK: ComboboxTriggerContext

/// Context passed to the `render_trigger` closure on [`Combobox`].
///
/// The fields are private and reached through the methods below, so that a new
/// one can be added without breaking the trigger renderers.
pub struct ComboboxTriggerContext<'a, D: SearchableListDelegate + 'static> {
    selection: &'a [(IndexPath, D::Item)],
    placeholder: Option<&'a SharedString>,
    open: bool,
    disabled: bool,
    size: Size,
}

// MARK: ComboboxChange

/// Back-compat alias — new code should use [`SearchableListChange`] directly.
pub type ComboboxChange = SearchableListChange;

// MARK: ComboboxOptions

struct ComboboxOptions {
    style: StyleRefinement,
    size: Size,
    cleanable: bool,
    placeholder: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    search_placeholder: Option<SharedString>,
    highlight_matches: bool,
    menu_width: Length,
    menu_max_h: Length,
    disabled: bool,
    appearance: bool,
    focus_ring_enabled: bool,
    trigger_icon: Option<Icon>,
    check_icon: Option<Icon>,
}

// MARK: ComboboxState

/// State of the [`Combobox`] component.
pub struct ComboboxState<D: SearchableListDelegate + 'static>
where
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    pub(crate) state: SearchableListState<D>,

    // Combobox-specific fields
    multiple: bool,
    searchable: bool,
    trigger_icon: Option<Icon>,
    check_icon: Option<Icon>,
    render_trigger: Option<
        Box<dyn Fn(&ComboboxTriggerContext<D>, &mut Window, &mut App) -> AnyElement + 'static>,
    >,
    footer: Option<Box<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>>,
    focus_ring_enabled: bool,
}

/// Events emitted by [`ComboboxState`].
pub enum ComboboxEvent<D: SearchableListDelegate + 'static>
where
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    /// Emitted on every toggle (item added or removed).
    Change(Vec<<D::Item as SearchableListItem>::Value>),
    /// Emitted when the popover closes.
    Confirm(Vec<<D::Item as SearchableListItem>::Value>),
}

// MARK: Combobox element

/// A combo box with support for single and multi-select.
///
/// Clicking an item toggles it in the selection; the dropdown stays open until the user
/// presses Escape or clicks outside.
#[derive(IntoElement)]
pub struct Combobox<D: SearchableListDelegate + 'static>
where
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    id: ElementId,
    state: Entity<ComboboxState<D>>,
    options: ComboboxOptions,
    render_trigger: Option<
        Box<dyn Fn(&ComboboxTriggerContext<D>, &mut Window, &mut App) -> AnyElement + 'static>,
    >,
    footer: Option<Box<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>>,
    empty: Option<Box<dyn Fn(&mut Window, &App) -> AnyElement + 'static>>,
}

// MARK: Rendering helpers

/// Renders the styled trigger container.
#[allow(clippy::too_many_arguments)]
fn render_trigger_container(
    appearance: bool,
    focus_ring_enabled: bool,
    size: Size,
    style: &StyleRefinement,
    bg: Hsla,
    fg: Hsla,
    focus_visible: bool,
    allow_open: bool,
    shadow: Vec<BoxShadow>,
    on_hover: Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>,
    trigger_body: AnyElement,
    trailing: AnyElement,
    toggle_handler: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
    window: &Window,
    cx: &mut App,
) -> impl IntoElement {
    div()
        .id("input")
        .relative()
        .flex()
        .items_center()
        .justify_between()
        .when(appearance, |this| {
            this.bg(bg)
                .text_color(fg)
                .rounded(size.field_radius(cx.theme().radius))
                .shadow(shadow)
        })
        .input_size(size)
        // The caret sits 2px nearer its edge than the text.
        .pr(px(match size {
            Size::XSmall | Size::Small => 6.,
            Size::Large => 10.,
            _ => 8.,
        }))
        .input_text_size(size)
        .pressable(allow_open)
        .refine_style(style)
        .when(focus_visible && appearance && focus_ring_enabled, |this| {
            this.focus_ring_style(window, cx)
        })
        .on_hover(on_hover)
        .when(allow_open, |this| {
            this.when_some(toggle_handler, |this, handler| this.on_click(handler))
        })
        .child(
            h_flex()
                .flex_row_dir(cx)
                .id("inner")
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(trigger_body),
                )
                .child(trailing),
        )
}

/// Renders the deferred anchored popup shell containing the searchable list and optional footer.
#[allow(clippy::too_many_arguments)]
fn render_popup_shell<D: SearchableListDelegate + 'static>(
    id: impl Into<ElementId>,
    list: &Entity<ListState<SearchableListAdapter<D>>>,
    menu_width: Length,
    search_placeholder: Option<SharedString>,
    size: Size,
    menu_max_h: Length,
    menu_side: &MenuSide,
    bounds: Bounds<Pixels>,
    footer_el: Option<AnyElement>,
    dismiss_handler: Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>,
    still: bool,
    cx: &mut App,
) -> AnyElement {
    let has_footer = footer_el.is_some();

    menu_popup(
        menu_side,
        id,
        bounds,
        v_flex()
            .occlude()
            .map(|this| match menu_width {
                Length::Auto => this.w(bounds.size.width),
                Length::Definite(w) => this.w(w),
            })
            .popover_style(cx)
            .child(
                List::new(list)
                    .when_some(search_placeholder, |this, placeholder| {
                        this.search_placeholder(placeholder)
                    })
                    .with_size(size)
                    .max_h(menu_max_h)
                    .hold_items_height(menu_side.is_above())
                    .paddings(Edges::all(DROPDOWN_LIST_PADDING)),
            )
            .when(has_footer, |this| {
                this.child(
                    div()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .p_1()
                        .when_some(footer_el, |this, el| this.child(el)),
                )
            })
            .on_mouse_down_out(dismiss_handler),
        still,
        cx,
    )
    .into_any_element()
}

mod accessors;
mod events;
mod render;

// MARK: Tests

#[cfg(test)]
mod tests;
