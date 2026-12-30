// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model picker: choose which model answers, and the settings that go with it.
//!
//! A small trigger for a composer toolbar opens a menu. Each model has a short
//! line and a row of five-step meters under headings the owner names, and the
//! footer carries a note for the model the pointer or the arrows are on, so
//! what a choice costs is on screen before it is made. Under the models sit
//! switches for whatever travels with the model; a switch can unfold a choice
//! of levels while it is on.
//!
//! A long list can carry a search field over it, which keeps the models
//! whose name, tagline or provider hold every word typed. Models that name a
//! provider are grouped under it. Meters can be drawn as five steps or as
//! one bar, and a context column draws each model's context window as a bar
//! against the largest one on offer, with its size in short words.

mod list;

pub use list::context_words;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use isonomic_ui::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Size, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    key_hint::KeyHint,
    look,
    popover::{Popover, PopoverState},
    progress::Progress,
    switch::Switch,
    v_flex,
};
use isonomic_ui::{
    Anchor, AnyElement, App, AppContext as _, Context, Edges, ElementId, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke,
    ParentElement as _, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

/// How many steps a meter has.
const STEPS: usize = 5;
/// The width of one meter column.
const COLUMN: f32 = 46.;
/// The width of the context column.
const CONTEXT_COLUMN: f32 = 64.;

/// How a model's ratings are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MeterStyle {
    /// Five short steps, as many lit as the rating. The default.
    #[default]
    Steps,
    /// One thin bar, filled as far as the rating goes.
    Bar,
}

/// A model on offer.
#[derive(Clone)]
pub struct ModelOption {
    id: SharedString,
    name: SharedString,
    tagline: Option<SharedString>,
    icon: Option<IconName>,
    logo: Option<SharedString>,
    mark: Option<MakerMark>,
    ratings: Vec<u8>,
    note: Option<SharedString>,
    provider: Option<SharedString>,
    context: Option<u64>,
}

/// A switch that travels with the model, with an optional choice of levels.
#[derive(Clone)]
pub struct PickerSetting {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    on: Option<bool>,
    default_on: bool,
    levels: Vec<SharedString>,
    levels_label: SharedString,
    level: Option<usize>,
    default_level: usize,
    switchable: bool,
}

/// What changed about a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingChange {
    /// The switch was set.
    Switched(bool),
    /// A level was picked, by position.
    Level(usize),
}

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SettingHandler = Rc<dyn Fn(&SharedString, SettingChange, &mut Window, &mut App)>;
type SetHandler = Rc<dyn Fn(usize, SettingChange, &mut Window, &mut App)>;
type MoreHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A trigger and menu for choosing a model and its settings.
#[derive(IntoElement)]
pub struct ModelPicker {
    id: ElementId,
    style: StyleRefinement,
    models: Vec<ModelOption>,
    columns: Vec<SharedString>,
    settings: Vec<PickerSetting>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    above: bool,
    align_end: bool,
    look: Look,
    search: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    on_setting_change: Option<SettingHandler>,
    more: Option<(SharedString, MoreHandler)>,
}

/// The corner of the menu that meets the trigger.
fn menu_anchor(above: bool, align_end: bool) -> Anchor {
    match (above, align_end) {
        (false, false) => Anchor::TopLeft,
        (false, true) => Anchor::TopRight,
        (true, false) => Anchor::BottomLeft,
        (true, true) => Anchor::BottomRight,
    }
}

/// The row an arrow key moves to. It stops at the ends.
fn step_active(active: Option<usize>, rows: usize, key: &str) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    match (key, active) {
        ("down", None) | ("home", _) => Some(0),
        ("up", None) | ("end", _) => Some(last),
        ("down", Some(ix)) => Some((ix + 1).min(last)),
        ("up", Some(ix)) => Some(ix.saturating_sub(1)),
        _ => None,
    }
}

/// Whether the footer shows: a more-models row takes its place unless the
/// app asked for the footer itself.
fn footer_shows(look: &Look, has_more: bool) -> bool {
    look.footer && (!has_more || look.footer_asked)
}

/// How many steps of a meter are lit.
fn lit_steps(rating: u8) -> usize {
    (rating as usize).min(STEPS)
}

/// The side of a model's mark on its row.
const ROW_MARK: f32 = 24.;
/// The side of a model's mark on the trigger.
const TRIGGER_MARK: f32 = 16.;

/// The maker's mark for a model, when it is drawn as one: its own mark, its
/// logo in a mark, or the monogram. `None` for a model with a bare icon.
fn maker_mark(model: &ModelOption) -> Option<MakerMark> {
    match (&model.mark, &model.logo, &model.icon) {
        (Some(mark), _, _) => Some(mark.clone()),
        (None, Some(path), _) => Some(
            MakerMark::new(model.id.clone())
                .name(model.name.clone())
                .mono_logo(path.clone()),
        ),
        (None, None, Some(_)) => None,
        (None, None, None) => Some(MakerMark::new(model.id.clone()).name(model.name.clone())),
    }
}

/// The mark in front of a model's name: the maker's mark, or a bare icon.
fn tile(model: &ModelOption, side: f32, cx: &App) -> AnyElement {
    match maker_mark(model) {
        Some(mark) => mark.with_size(Size::Size(px(side))).into_any_element(),
        // No mark only when the model has an icon of its own.
        None => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .text_color(cx.theme().foreground)
            .children(
                model
                    .icon
                    .clone()
                    .map(|icon| Icon::new(icon).with_size(Size::Size(px(side)))),
            )
            .into_any_element(),
    }
}

/// Whether a setting is on: a setting without a switch always is; else
/// the owner's word, or what the picker kept.
fn setting_on(setting: &PickerSetting, kept: bool) -> bool {
    !setting.switchable || setting.on.unwrap_or(kept)
}

/// A model row's least height: two lines for a model with a tagline, one
/// menu row otherwise.
fn row_height(has_tagline: bool) -> f32 {
    if has_tagline { 48. } else { 32. }
}

struct PickerState {
    value: Option<SharedString>,
    /// The row the pointer or the arrows are on.
    active: Option<usize>,
    scroll: ScrollHandle,
    panel_scroll: ScrollHandle,
    // Reveal once after opening, filtering or navigating. Hover and wheel
    // scrolling must leave the viewport under the pointer's control.
    reveal: Cell<bool>,
    /// Each setting's switch and level, in order.
    settings: Vec<(bool, usize)>,
    /// Whether the menu is open.
    open: bool,
    focus: FocusHandle,
    search: Entity<InputState>,
    /// What Enter in the search does, set by the open menu on each draw:
    /// the field takes Enter itself, so the menu cannot hear the key.
    enter: Rc<RefCell<Option<Rc<dyn Fn(&mut Window, &mut App)>>>>,
    _search_events: Subscription,
}

/// How the picker is drawn, apart from what it holds.
#[derive(Clone)]
struct Look {
    header: Option<SharedString>,
    tile: bool,
    caret: bool,
    trailing_check: bool,
    chosen_fill: bool,
    row_padding: Option<Edges<Pixels>>,
    row_gap: Option<Pixels>,
    footer: bool,
    /// Whether the app set the footer itself, so a more-models row keeps it.
    footer_asked: bool,
    meter_style: MeterStyle,
    context_column: Option<SharedString>,
}

/// The id of the picker's list of models: the picker's own id with "models".
pub fn list_id(picker: impl Into<ElementId>) -> ElementId {
    ElementId::NamedChild(picker.into().into(), "models".into())
}

/// The id of one model's row: the picker's own id with "model-" and the
/// model's id, so a test can find a row whatever its place in the list.
pub fn row_id(picker: impl Into<ElementId>, model: &str) -> ElementId {
    ElementId::NamedChild(picker.into().into(), format!("model-{model}").into())
}

/// Everything the open menu draws from.
struct Menu {
    id: ElementId,
    look: Look,
    models: Vec<ModelOption>,
    columns: Vec<SharedString>,
    settings: Vec<PickerSetting>,
    switched: Vec<(bool, usize)>,
    chosen: Option<usize>,
    active: Option<usize>,
    state: Entity<PickerState>,
    focus: FocusHandle,
    /// The search field, when the picker has one, and its placeholder.
    search: Option<Entity<InputState>>,
    pick: ChangeHandler,
    set: SetHandler,
    more: Option<(SharedString, MoreHandler)>,
}

mod events;
mod render;
mod render_view;
mod state;

#[cfg(test)]
mod tests;
