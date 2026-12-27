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

use std::{cell::RefCell, rc::Rc};

use isonomic_ui::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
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
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, Window, div, prelude::FluentBuilder as _, px, relative,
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
    ratings: Vec<u8>,
    note: Option<SharedString>,
    provider: Option<SharedString>,
    context: Option<u64>,
}

impl ModelOption {
    /// Create a model.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tagline: None,
            icon: None,
            logo: None,
            ratings: Vec::new(),
            note: None,
            provider: None,
            context: None,
        }
    }

    /// Name who offers the model. Models with a provider are grouped under
    /// it, in the order each provider first appears, and the search finds
    /// them by it.
    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// How many tokens the model can hold at once. It shows in the context
    /// column, when the picker has one.
    pub fn context_window(mut self, tokens: u64) -> Self {
        self.context = Some(tokens);
        self
    }

    /// Two or three words on what the model is for.
    pub fn tagline(mut self, tagline: impl Into<SharedString>) -> Self {
        self.tagline = Some(tagline.into());
        self
    }

    /// An icon for the model's mark. A model with an icon or a logo shows
    /// it bare, 24 px on its row and 16 px on the trigger; without either
    /// the mark is a small square with the first letter.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The model's logo, as the path of an SVG in the app's assets, such as
    /// `logos/maker.svg`. It is drawn in the text colour, like an icon, and
    /// wins over `icon`.
    pub fn logo(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(path.into());
        self
    }

    /// Rate the model from 0 to 5 under each heading of the picker, in order.
    /// A model with no ratings, such as one that routes to others, shows
    /// "Not fixed" in place of the meters.
    pub fn ratings(mut self, ratings: impl IntoIterator<Item = u8>) -> Self {
        self.ratings = ratings.into_iter().collect();
        self
    }

    /// A line for the footer while this model is pointed at, such as how soon
    /// it starts and what it costs.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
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

impl PickerSetting {
    /// Create a setting that starts switched off.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            on: None,
            default_on: false,
            levels: Vec::new(),
            levels_label: "Level".into(),
            level: None,
            default_level: 0,
            switchable: true,
        }
    }

    /// Draw the setting without a switch: it is always on, and its levels
    /// sit on its own row, as an Effort choice of Low, Medium and High does.
    /// Switchable by default.
    pub fn switchable(mut self, switchable: bool) -> Self {
        self.switchable = switchable;
        self
    }

    /// An icon in front of the label. It also shows on the trigger while the
    /// setting is on.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Control the switch. Pair it with `on_setting_change`.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Set the switch at first, when the picker keeps it itself.
    pub fn default_on(mut self, on: bool) -> Self {
        self.default_on = on;
        self
    }

    /// Offer these levels while the switch is on.
    pub fn levels(mut self, levels: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.levels = levels.into_iter().map(Into::into).collect();
        self
    }

    /// Set the label in front of the levels.
    pub fn levels_label(mut self, label: impl Into<SharedString>) -> Self {
        self.levels_label = label.into();
        self
    }

    /// Control the level, by position. Pair it with `on_setting_change`.
    pub fn level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    /// Set the level at first, when the picker keeps it itself.
    pub fn default_level(mut self, level: usize) -> Self {
        self.default_level = level;
        self
    }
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

impl ModelPicker {
    /// Create a picker with no models.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            models: Vec::new(),
            columns: Vec::new(),
            settings: Vec::new(),
            value: None,
            default_value: None,
            above: false,
            align_end: false,
            look: Look::default(),
            search: None,
            on_change: None,
            on_setting_change: None,
            more: None,
        }
    }

    /// End the menu with a row that leads to more models, with this label,
    /// such as "Get more models". It takes the footer's place, so the note
    /// and key hints give way to it, unless [`footer`](Self::footer) was
    /// asked for. The arrows reach it after the last model; picking it, by
    /// pointer or with Enter or Space, closes the menu and runs `handler`.
    pub fn more_models(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.more = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Show a header row above the models with this text, such as "Model".
    ///
    /// Without it there is a header only when there are meter columns, and
    /// it reads "Model".
    pub fn header(mut self, header: impl Into<SharedString>) -> Self {
        self.look.header = Some(header.into());
        self
    }

    /// Show or hide the small square in front of a model's name, on the
    /// trigger and on each row. Shown by default.
    pub fn tile(mut self, tile: bool) -> Self {
        self.look.tile = tile;
        self
    }

    /// Show or hide the chevron at the end of the trigger. Shown by default.
    pub fn caret(mut self, caret: bool) -> Self {
        self.look.caret = caret;
        self
    }

    /// Put the chosen model's check at the end of its row, in a slot every
    /// row keeps, instead of beside its name. Off by default.
    pub fn trailing_check(mut self, trailing: bool) -> Self {
        self.look.trailing_check = trailing;
        self
    }

    /// Fill the chosen model's row. Off by default, where only the row
    /// under the pointer or the keyboard is filled.
    pub fn chosen_fill(mut self, fill: bool) -> Self {
        self.look.chosen_fill = fill;
        self
    }

    /// Set the padding inside each model row. The default is 8 px at the sides.
    pub fn row_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.look.row_padding = Some(padding);
        self
    }

    /// Set the space between model rows. The default is none.
    pub fn row_gap(mut self, gap: Pixels) -> Self {
        self.look.row_gap = Some(gap);
        self
    }

    /// Show or hide the footer with the chosen model's note and the key
    /// hints. Shown by default.
    pub fn footer(mut self, footer: bool) -> Self {
        self.look.footer = footer;
        self.look.footer_asked = true;
        self
    }

    /// Put a search field over the models, with this placeholder, such as
    /// "Search models". It takes the keyboard when the menu opens: typing
    /// narrows the list, Up and Down move through what is left and Enter
    /// picks. Off by default.
    pub fn searchable(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search = Some(placeholder.into());
        self
    }

    /// Draw the ratings as five steps (the default) or as one bar.
    pub fn meter_style(mut self, style: MeterStyle) -> Self {
        self.look.meter_style = style;
        self
    }

    /// Add a column after the meters that draws each model's context window
    /// as a bar, against the largest on offer, with its size in short words,
    /// under this heading, such as "Context".
    pub fn context_column(mut self, heading: impl Into<SharedString>) -> Self {
        self.look.context_column = Some(heading.into());
        self
    }

    /// Add a model after the ones already added.
    pub fn model(mut self, model: ModelOption) -> Self {
        self.models.push(model);
        self
    }

    /// Name what the meters measure, such as speed and price. Each model's
    /// ratings follow this order.
    pub fn columns(mut self, columns: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.columns = columns.into_iter().map(Into::into).collect();
        self
    }

    /// Add a setting under the models.
    pub fn setting(mut self, setting: PickerSetting) -> Self {
        self.settings.push(setting);
        self
    }

    /// Control the chosen model, by id. Pair it with `on_change`.
    pub fn value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    /// Set the chosen model at first, when the picker keeps it itself. The
    /// first model is chosen otherwise.
    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.default_value = Some(id.into());
        self
    }

    /// Open the menu above the trigger, for a composer at the bottom.
    pub fn above(mut self, above: bool) -> Self {
        self.above = above;
        self
    }

    /// Line the menu up with the end of the trigger, for a trigger on the far
    /// side of its toolbar.
    pub fn align_end(mut self, align_end: bool) -> Self {
        self.align_end = align_end;
        self
    }

    /// Run with the id of a newly chosen model.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Run with the id of a setting and what changed about it.
    pub fn on_setting_change(
        mut self,
        handler: impl Fn(&SharedString, SettingChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_setting_change = Some(Rc::new(handler));
        self
    }
}

/// Styles the menu surface.
impl Styled for ModelPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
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

/// The letter that stands for a model without an icon.
fn initial(name: &str) -> String {
    name.chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().collect())
        .unwrap_or_default()
}

/// The side of a model's mark on its row.
const ROW_MARK: f32 = 24.;
/// The side of a model's mark on the trigger.
const TRIGGER_MARK: f32 = 16.;

/// The model's own mark, when it has a logo or an icon.
fn logo_mark(model: &ModelOption) -> Option<Icon> {
    match (&model.logo, &model.icon) {
        (Some(path), _) => Some(Icon::empty().path(path.clone())),
        (None, Some(icon)) => Some(Icon::new(icon.clone())),
        (None, None) => None,
    }
}

/// The mark in front of a model's name: its logo or icon drawn bare, or a
/// small square with its first letter.
fn tile(model: &ModelOption, side: f32, cx: &App) -> isonomic_ui::Div {
    let theme = cx.theme();
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side));
    match logo_mark(model) {
        Some(mark) => frame
            .text_color(theme.foreground)
            .child(mark.with_size(Size::Size(px(side)))),
        None => frame
            .rounded(px(5.))
            .border_1()
            .border_color(theme.border)
            .text_caption()
            .text_color(theme.foreground)
            .child(initial(&model.name)),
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

impl Default for Look {
    fn default() -> Self {
        Self {
            header: None,
            tile: true,
            caret: true,
            trailing_check: false,
            chosen_fill: false,
            row_padding: None,
            row_gap: None,
            footer: true,
            footer_asked: false,
            meter_style: MeterStyle::Steps,
            context_column: None,
        }
    }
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

impl Menu {
    /// The models the search leaves, by position, in the order drawn.
    fn visible(&self, cx: &App) -> Vec<usize> {
        let query = self
            .search
            .as_ref()
            .map(|search| search.read(cx).value().to_string())
            .unwrap_or_default();
        list::visible_models(&self.models, &query)
    }

    /// The more-models row's place in the arrow-key order: just after the
    /// models, as one past the last of them.
    fn more_at(&self) -> Option<usize> {
        self.more.as_ref().map(|_| self.models.len())
    }

    /// What the arrows move through: the models the search leaves, then the
    /// more-models row.
    fn steps(&self, cx: &App) -> Vec<usize> {
        let mut steps = self.visible(cx);
        steps.extend(self.more_at());
        steps
    }

    /// Close the menu and run the more-models handler.
    fn open_more(
        &self,
        popover: &mut PopoverState,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) {
        popover.dismiss(window, cx);
        if let Some((_, handler)) = &self.more {
            handler(window, cx);
        }
    }

    fn search_focused(&self, window: &Window, cx: &App) -> bool {
        self.search
            .as_ref()
            .is_some_and(|search| search.focus_handle(cx).is_focused(window))
    }

    fn key_down(
        self: &Rc<Self>,
        popover: &mut PopoverState,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) {
        // Keys pressed on a switch or a level belong to that control; in the
        // search only Up and Down move the list, the rest is typing.
        let in_search = self.search_focused(window, cx);
        if !(self.focus.is_focused(window) || in_search) || event.keystroke.modifiers.modified() {
            return;
        }
        let visible = self.steps(cx);
        let at = self
            .active
            .or(self.chosen)
            .filter(|ix| visible.contains(ix));
        match event.keystroke.key.as_str() {
            "enter" | "space" if !in_search && at.is_some() && at == self.more_at() => {
                self.open_more(popover, window, cx);
            }
            "enter" | "space" if !in_search => {
                if let Some(model) = at.and_then(|ix| self.models.get(ix)) {
                    (self.pick)(&model.id, window, cx);
                }
                popover.dismiss(window, cx);
            }
            "home" | "end" if in_search => return,
            key => match list::step_visible(at, &visible, key) {
                Some(next) => self.state.update(cx, |state, cx| {
                    state.active = Some(next);
                    cx.notify();
                }),
                None => return,
            },
        }
        cx.stop_propagation();
    }

    fn meter(&self, id: ElementId, column: &str, rating: u8, is_lit: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let accent = theme.info;
        let quiet = theme.muted_foreground;
        let line = theme.border;
        match self.look.meter_style {
            MeterStyle::Steps => h_flex()
                .flex_none()
                .w(px(COLUMN))
                .justify_center()
                .gap(px(2.))
                .children((0..STEPS).map(|step| {
                    div().w(px(6.)).h(px(3.)).rounded(px(1.)).bg(
                        match (step < lit_steps(rating), is_lit) {
                            (true, true) => accent,
                            (true, false) => quiet.opacity(0.6),
                            (false, _) => line,
                        },
                    )
                }))
                .into_any_element(),
            MeterStyle::Bar => h_flex()
                .flex_none()
                .w(px(COLUMN))
                .justify_center()
                .child(
                    Progress::new(id)
                        .small()
                        .w(px(34.))
                        .value(lit_steps(rating) as f32 * 100. / STEPS as f32)
                        .color(if is_lit { accent } else { quiet.opacity(0.6) })
                        .accessibility_label(format!("{column}, {} of {STEPS}", lit_steps(rating))),
                )
                .into_any_element(),
        }
    }

    fn render(self: &Rc<Self>, window: &mut Window, cx: &mut Context<PopoverState>) -> AnyElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.info;
        let radius = theme.radius;

        let visible = self.visible(cx);
        let lit_row = self.active.or(self.chosen);
        let columns_width = px(COLUMN * self.columns.len() as f32);
        let largest = self
            .models
            .iter()
            .filter_map(|model| model.context)
            .max()
            .unwrap_or(0);
        let context_heading = self.look.context_column.clone();

        // Enter in the search picks the model the arrows are on, or the first
        // one left, and closes the menu.
        if self.search.is_some() {
            let menu = self.clone();
            let popover = cx.entity();
            let steps = self.steps(cx);
            let target = lit_row
                .filter(|ix| steps.contains(ix))
                .or(visible.first().copied());
            let enter: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
                if target.is_some() && target == menu.more_at() {
                    let menu = menu.clone();
                    popover.update(cx, |popover, cx| menu.open_more(popover, window, cx));
                    return;
                }
                if let Some(model) = target.and_then(|ix| menu.models.get(ix)) {
                    (menu.pick)(&model.id, window, cx);
                }
                popover.update(cx, |popover, cx| popover.dismiss(window, cx));
            });
            *self.state.read(cx).enter.borrow_mut() = Some(enter);
        }

        let mut rows = Vec::new();
        for (at, &ix) in visible.iter().enumerate() {
            let model = &self.models[ix];
            if list::starts_group(&self.models, &visible, at) {
                rows.push(
                    div()
                        .h(px(24.))
                        .px_2()
                        .pt_1()
                        .text_eyebrow()
                        .text_color(quiet)
                        .children(model.provider.clone())
                        .into_any_element(),
                );
            }
            let is_lit = lit_row == Some(ix);
            let is_chosen = self.chosen == Some(ix);
            let row_id = row_id(self.id.clone(), &model.id);
            let wash = look::hover_fade(row_id.clone(), self.active == Some(ix), window, cx);
            let rest = if self.look.chosen_fill && is_chosen {
                chip
            } else {
                chip.opacity(0.)
            };
            rows.push(
                h_flex()
                    .id(row_id.clone())
                    .test_support()
                    .role(Role::ListBoxOption)
                    .aria_label(list::row_words(model, &self.columns))
                    .aria_selected(is_chosen)
                    .gap_2p5()
                    .min_h(px(row_height(model.tagline.is_some())))
                    .px_2()
                    .when_some(self.look.row_padding, |this, edges| {
                        this.pt(edges.top)
                            .pr(edges.right)
                            .pb(edges.bottom)
                            .pl(edges.left)
                    })
                    .rounded(radius)
                    .cursor_pointer()
                    .bg(look::mix(rest, chip, wash))
                    .on_hover({
                        let state = self.state.clone();
                        move |hovered, _, cx| {
                            if !*hovered {
                                return;
                            }
                            state.update(cx, |state, cx| {
                                if state.active != Some(ix) {
                                    state.active = Some(ix);
                                    cx.notify();
                                }
                            })
                        }
                    })
                    .on_click(cx.listener({
                        let menu = self.clone();
                        move |popover, _, window, cx| {
                            if let Some(model) = menu.models.get(ix) {
                                (menu.pick)(&model.id, window, cx);
                            }
                            popover.dismiss(window, cx);
                        }
                    }))
                    .when(self.look.tile, |this| this.child(tile(model, ROW_MARK, cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(div().truncate().font_medium().child(model.name.clone()))
                                    .when(is_chosen && !self.look.trailing_check, |this| {
                                        this.child(
                                            Icon::new(IconName::Check).xsmall().text_color(accent),
                                        )
                                    }),
                            )
                            .children(model.tagline.clone().map(|tagline| {
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(tagline)
                            })),
                    )
                    .when(!self.columns.is_empty(), |this| {
                        if model.ratings.is_empty() {
                            this.child(
                                div()
                                    .flex_none()
                                    .w(columns_width)
                                    .text_center()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child("Not fixed"),
                            )
                        } else {
                            this.child(h_flex().flex_none().children(
                                self.columns.iter().enumerate().map(|(column, name)| {
                                    self.meter(
                                        ElementId::NamedChild(
                                            row_id.clone().into(),
                                            format!("meter-{column}").into(),
                                        ),
                                        name,
                                        model.ratings.get(column).copied().unwrap_or(0),
                                        is_lit,
                                        cx,
                                    )
                                }),
                            ))
                        }
                    })
                    .when(context_heading.is_some(), |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .w(px(CONTEXT_COLUMN))
                                .gap_1p5()
                                .justify_end()
                                .when_some(model.context, |this, tokens| {
                                    this.child(
                                        Progress::new(ElementId::NamedChild(
                                            row_id.clone().into(),
                                            "context".into(),
                                        ))
                                        .small()
                                        .w(px(26.))
                                        .value(list::context_fraction(tokens, largest) * 100.)
                                        .color(if is_lit { accent } else { quiet.opacity(0.6) })
                                        .accessibility_label(format!(
                                            "Context, {} tokens",
                                            context_words(tokens)
                                        )),
                                    )
                                    .child(
                                        div()
                                            .w(px(30.))
                                            .text_right()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(context_words(tokens)),
                                    )
                                }),
                        )
                    })
                    .when(self.look.trailing_check, |this| {
                        // Every row keeps the slot, so names line up whether or
                        // not the row is the chosen one.
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size_4()
                                .when(is_chosen, |this| {
                                    this.child(
                                        Icon::new(IconName::Check).xsmall().text_color(accent),
                                    )
                                }),
                        )
                    })
                    .into_any_element(),
            );
        }
        if visible.is_empty() {
            let query = self
                .search
                .as_ref()
                .map(|search| search.read(cx).value().to_string())
                .unwrap_or_default();
            rows.push(
                div()
                    .px_2()
                    .py_3()
                    .text_center()
                    .text_caption()
                    .text_color(quiet)
                    .child(format!("No models match \u{201c}{query}\u{201d}"))
                    .into_any_element(),
            );
        }

        // A setting's levels, as a row of segments.
        let segments = |ix: usize, setting: &PickerSetting, level: usize| {
            h_flex()
                .flex_none()
                .gap_0p5()
                .p_0p5()
                .rounded(radius)
                .bg(chip)
                .id(SharedString::from(format!("levels-{ix}")))
                .role(Role::RadioGroup)
                .aria_label(setting.label.clone())
                .children(setting.levels.iter().enumerate().map(|(n, name)| {
                    let set = self.set.clone();
                    div()
                        .id(SharedString::from(format!("level-{ix}-{n}")))
                        .role(Role::RadioButton)
                        .aria_label(name.clone())
                        .aria_selected(n == level)
                        .flex()
                        .items_center()
                        .h(px(24.))
                        .px_2()
                        .rounded(radius)
                        .cursor_pointer()
                        .text_caption()
                        .map(|this| {
                            if n == level {
                                this.bg(fill).font_medium()
                            } else {
                                this.text_color(quiet)
                            }
                        })
                        .on_click(move |_, window, cx| set(ix, SettingChange::Level(n), window, cx))
                        .child(name.clone())
                }))
        };
        let settings = self.settings.iter().enumerate().map(|(ix, setting)| {
            let (on, level) = self.switched[ix];
            let set = self.set.clone();
            let icon_slot = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(18.))
                .children(
                    setting
                        .icon
                        .clone()
                        .map(|icon| Icon::new(icon).small().text_color(quiet)),
                );
            let label = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(setting.label.clone());
            if !setting.switchable {
                // Always on: the label and its levels share one row.
                return v_flex().child(
                    h_flex()
                        .gap_2p5()
                        .h(px(32.))
                        .px_2()
                        .when(setting.icon.is_some(), |this| this.child(icon_slot))
                        .child(label)
                        .when(!setting.levels.is_empty(), |this| {
                            this.child(segments(ix, setting, level))
                        }),
                );
            }
            v_flex()
                .child(
                    h_flex()
                        .gap_2p5()
                        .h(px(32.))
                        .px_2()
                        .child(icon_slot)
                        .child(label)
                        .child(
                            Switch::new(("switch", ix))
                                .small()
                                .checked(on)
                                .accessibility_label(setting.label.clone())
                                .on_change(move |on, window, cx| {
                                    set(ix, SettingChange::Switched(*on), window, cx)
                                }),
                        ),
                )
                .when(on && !setting.levels.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .gap_2p5()
                            .h(px(32.))
                            .pl(px(36.))
                            .pr_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(quiet)
                                    .child(setting.levels_label.clone()),
                            )
                            .child(segments(ix, setting, level)),
                    )
                })
        });
        let settings: Vec<_> = settings.collect();

        let note = lit_row.and_then(|ix| self.models.get(ix)?.note.clone());
        let hint = |keys: &'static str| Keystroke::parse(keys).ok().map(KeyHint::new);

        v_flex()
            .track_focus(&self.focus)
            .on_key_down(cx.listener({
                let menu = self.clone();
                move |popover, event, window, cx| menu.key_down(popover, event, window, cx)
            }))
            .w_full()
            .text_body()
            .line_height(relative(1.4))
            .text_color(ink)
            .children(self.search.as_ref().map(|search| {
                div().p_1().pb_0().child(
                    Input::new(search)
                        .small()
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(quiet))
                        .cleanable(true),
                )
            }))
            .child(
                v_flex()
                    .id(list_id(self.id.clone()))
                    .test_support()
                    .role(Role::ListBox)
                    .aria_label("Models")
                    .p_1()
                    .when_some(self.look.row_gap, |this, gap| this.gap(gap))
                    .when(
                        !self.columns.is_empty()
                            || self.look.header.is_some()
                            || context_heading.is_some(),
                        |this| {
                            this.child(
                                h_flex()
                                    .h(px(24.))
                                    .px_2()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(div().flex_1().child(
                                        self.look.header.clone().unwrap_or_else(|| "Model".into()),
                                    ))
                                    .children(self.columns.iter().map(|column| {
                                        div()
                                            .flex_none()
                                            .w(px(COLUMN))
                                            .truncate()
                                            .text_center()
                                            .child(column.clone())
                                    }))
                                    .children(context_heading.clone().map(|heading| {
                                        div()
                                            .flex_none()
                                            .w(px(CONTEXT_COLUMN))
                                            .truncate()
                                            .text_right()
                                            .child(heading)
                                    })),
                            )
                        },
                    )
                    .children(rows),
            )
            .when(!settings.is_empty(), |this| {
                this.child(
                    v_flex()
                        .p_1()
                        .border_t_1()
                        .border_color(line)
                        .children(settings),
                )
            })
            .when_some(self.more.clone(), |this, (label, _)| {
                let more_at = self.models.len();
                let is_active = self.active == Some(more_at);
                // The ring is for the keyboard; the pointer gets the wash.
                let ring = is_active && window.last_input_was_keyboard();
                this.child(
                    div().p_1().border_t_1().border_color(line).child(
                        h_flex()
                            .id(ElementId::NamedChild(self.id.clone().into(), "more".into()))
                            .test_support()
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .gap_2p5()
                            .h(px(32.))
                            .px_2()
                            .rounded(radius)
                            .cursor_pointer()
                            .when(is_active, |this| this.bg(chip))
                            .when(ring, |this| this.focus_ring_style(window, cx))
                            .on_hover({
                                let state = self.state.clone();
                                move |hovered, _, cx| {
                                    if !*hovered {
                                        return;
                                    }
                                    state.update(cx, |state, cx| {
                                        if state.active != Some(more_at) {
                                            state.active = Some(more_at);
                                            cx.notify();
                                        }
                                    })
                                }
                            })
                            .on_click(cx.listener({
                                let menu = self.clone();
                                move |popover, _, window, cx| menu.open_more(popover, window, cx)
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(ROW_MARK))
                                    .child(Icon::new(IconName::Plus).small().text_color(quiet)),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(label)),
                    ),
                )
            })
            .when(footer_shows(&self.look, self.more.is_some()), |this| {
                this.child(
                    h_flex()
                        .gap_1()
                        .h(px(34.))
                        .px_3()
                        .border_t_1()
                        .border_color(line)
                        .text_caption()
                        .text_color(quiet)
                        .child(div().flex_1().min_w_0().truncate().children(note))
                        .children(hint("up"))
                        .children(hint("down"))
                        .children(hint("enter")),
                )
            })
            .into_any_element()
    }
}

impl RenderOnce for ModelPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;

        let placeholder = self.search.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let search = cx
                .new(|cx| InputState::new(window, cx).placeholder(placeholder.unwrap_or_default()));
            let enter: Rc<RefCell<Option<Rc<dyn Fn(&mut Window, &mut App)>>>> = Rc::default();
            let search_events = cx.subscribe_in(&search, window, {
                let enter = enter.clone();
                move |state: &mut PickerState, _, event, window, cx| match event {
                    InputEvent::Change => {
                        // A new search starts at the top of what is left.
                        state.active = None;
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {
                        let enter = enter.borrow().clone();
                        if let Some(enter) = enter {
                            enter(window, cx);
                        }
                    }
                    _ => {}
                }
            });
            PickerState {
                value: self
                    .default_value
                    .clone()
                    .or_else(|| self.models.first().map(|model| model.id.clone())),
                active: None,
                settings: Vec::new(),
                open: false,
                focus: cx.focus_handle(),
                search,
                enter,
                _search_events: search_events,
            }
        });
        let (kept_value, active, kept_settings, focus, search) = state.update(cx, |state, _| {
            // Settings added since the last draw start from their defaults.
            for setting in self.settings.iter().skip(state.settings.len()) {
                state
                    .settings
                    .push((setting.default_on, setting.default_level));
            }
            (
                state.value.clone(),
                state.active,
                state.settings.clone(),
                state.focus.clone(),
                state.search.clone(),
            )
        });
        let search = self.search.is_some().then_some(search);
        let value = self.value.clone().or(kept_value);
        let chosen = self
            .models
            .iter()
            .position(|model| Some(&model.id) == value.as_ref());
        let switched: Vec<(bool, usize)> = self
            .settings
            .iter()
            .zip(kept_settings)
            .map(|(setting, (on, level))| {
                (
                    setting_on(setting, on),
                    setting
                        .level
                        .unwrap_or(level)
                        .min(setting.levels.len().saturating_sub(1)),
                )
            })
            .collect();

        let pick: ChangeHandler = {
            let state = state.clone();
            let on_change = self.on_change.clone();
            Rc::new(move |id, window, cx| {
                if value.as_ref() == Some(id) {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.value = Some(id.clone());
                    cx.notify();
                });
                if let Some(handler) = &on_change {
                    handler(id, window, cx);
                }
            })
        };
        let set: SetHandler = {
            let state = state.clone();
            let on_setting_change = self.on_setting_change.clone();
            let ids: Vec<SharedString> = self
                .settings
                .iter()
                .map(|setting| setting.id.clone())
                .collect();
            Rc::new(move |ix, change, window, cx| {
                state.update(cx, |state, cx| {
                    if let Some(kept) = state.settings.get_mut(ix) {
                        match change {
                            SettingChange::Switched(on) => kept.0 = on,
                            SettingChange::Level(level) => kept.1 = level,
                        }
                    }
                    cx.notify();
                });
                if let (Some(handler), Some(id)) = (&on_setting_change, ids.get(ix)) {
                    handler(id, change, window, cx);
                }
            })
        };

        let trigger = Button::new((self.id.clone(), "trigger"))
            .ghost()
            .small()
            .map(|this| match chosen.and_then(|ix| self.models.get(ix)) {
                Some(model) => this
                    .accessibility_label(format!("Model: {}", model.name))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .when(self.look.tile, |this| {
                                this.child(tile(model, TRIGGER_MARK, cx))
                            })
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .child(model.name.clone()),
                            )
                            .children(self.settings.iter().zip(&switched).filter_map(
                                |(setting, (on, _))| {
                                    let icon = setting.icon.clone().filter(|_| *on)?;
                                    Some(Icon::new(icon).xsmall().text_color(quiet))
                                },
                            ))
                            .when(self.look.caret, |this| {
                                this.child(
                                    Icon::new(IconName::ChevronDown).xsmall().text_color(quiet),
                                )
                            }),
                    ),
                None => this.label("Choose a model"),
            });

        // The context column widens the menu rather than squeezing names.
        let width = if self.look.context_column.is_some() {
            320. + CONTEXT_COLUMN
        } else {
            320.
        };
        let menu = Rc::new(Menu {
            id: self.id.clone(),
            look: self.look,
            models: self.models,
            columns: self.columns,
            settings: self.settings,
            switched,
            chosen,
            active,
            state: state.clone(),
            focus: focus.clone(),
            search: search.clone(),
            pick,
            set,
            more: self.more,
        });

        let is_open = state.read(cx).open;
        let search_for_arrow = search.clone();
        let menu_focus = match &search {
            Some(search) => search.focus_handle(cx),
            None => focus.clone(),
        };
        let open_menu: Rc<dyn Fn(&mut Window, &mut App)> = {
            let state = state.clone();
            Rc::new(move |window, cx| {
                // Start on the chosen model, with the keyboard on the list or
                // in the search, which starts empty.
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.active = chosen;
                    cx.notify();
                });
                match &search {
                    Some(search) => {
                        search.update(cx, |search, cx| search.set_value("", window, cx));
                        search.focus_handle(cx).focus(window, cx);
                    }
                    None => focus.focus(window, cx),
                }
            })
        };
        // The arrow path only opens: the popover then keeps the trigger as
        // the place to return to and moves the keyboard to the tracked
        // list or search itself.
        let open_on_arrow = {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.active = chosen;
                    cx.notify();
                });
                if let Some(search) = &search_for_arrow {
                    search.update(cx, |search, cx| search.set_value("", window, cx));
                }
            }
        };
        let close_state = state.clone();
        let popover = Popover::new((self.id.clone(), "menu"))
            .anchor(menu_anchor(self.above, self.align_end))
            .trigger(trigger)
            .open(is_open)
            .track_focus(&menu_focus)
            .on_open_change(move |open, window, cx| {
                if *open {
                    open_menu(window, cx);
                } else {
                    close_state.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    });
                }
            })
            .content(move |_, window, cx| menu.render(window, cx))
            .p_0()
            .w(px(width))
            .refine_style(&self.style);
        // Down or Up on the closed trigger opens the menu, the way a select
        // does. While the menu is open its own list takes the arrows.
        div()
            .id((self.id, "picker"))
            .on_key_down(move |event, window, cx| {
                if is_open || event.keystroke.modifiers.modified() {
                    return;
                }
                if matches!(event.keystroke.key.as_str(), "down" | "up") {
                    open_on_arrow(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(popover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_through_the_models_and_stop_at_the_ends() {
        assert_eq!(step_active(None, 4, "down"), Some(0));
        assert_eq!(step_active(None, 4, "up"), Some(3));
        assert_eq!(step_active(Some(1), 4, "down"), Some(2));
        assert_eq!(step_active(Some(3), 4, "down"), Some(3));
        assert_eq!(step_active(Some(0), 4, "up"), Some(0));
        assert_eq!(step_active(Some(2), 4, "home"), Some(0));
        assert_eq!(step_active(Some(0), 4, "end"), Some(3));
        assert_eq!(step_active(Some(0), 4, "left"), None);
        assert_eq!(step_active(None, 0, "down"), None);
    }

    /// The letter is caption text, so 4.5:1 wherever the tile sits: a plain
    /// row, an active or chosen row, and the trigger while its menu is open.
    #[isonomic_ui::test]
    fn a_tile_letter_reads_at_4_5_to_1(cx: &mut isonomic_ui::TestAppContext) {
        use crate::contrast_color_picker::contrast_ratio;
        use isonomic_ui::component::{Theme, ThemeMode};
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let model = ModelOption::new("a", "Atlas");
                let ink = tile(&model, ROW_MARK, cx)
                    .style()
                    .text
                    .color
                    .expect("letter ink");
                let theme = cx.theme();
                let menu = theme.popover.to_rgb();
                let lit_row = menu.blend(theme.muted.to_rgb());
                let page = theme.background.to_rgb();
                let open_trigger = page.blend(theme.secondary_active.to_rgb());
                for ground in [menu, lit_row, open_trigger] {
                    let painted = ground.blend(ink.to_rgb());
                    let ratio = contrast_ratio(painted.into(), ground.into());
                    assert!(ratio >= 4.5, "{mode:?}: {ratio:.2}:1");
                }
            });
        }
    }

    #[test]
    fn a_more_models_row_takes_the_footer_only_when_it_was_not_asked_for() {
        let look = Look::default();
        assert!(footer_shows(&look, false));
        assert!(!footer_shows(&look, true));
        let asked = ModelPicker::new("p").footer(true).look;
        assert!(footer_shows(&asked, true));
        let off = ModelPicker::new("p").footer(false).look;
        assert!(!footer_shows(&off, false));
    }

    #[test]
    fn the_arrows_reach_the_more_models_row_after_the_models() {
        // The row sits one past the last model.
        let steps = [0, 2, 3];
        assert_eq!(list::step_visible(Some(2), &steps, "down"), Some(3));
        assert_eq!(list::step_visible(Some(3), &steps, "down"), Some(3));
        assert_eq!(list::step_visible(Some(3), &steps, "up"), Some(2));
    }

    #[test]
    fn a_meter_lights_at_most_all_of_its_steps() {
        assert_eq!(lit_steps(0), 0);
        assert_eq!(lit_steps(3), 3);
        assert_eq!(lit_steps(9), STEPS);
    }

    #[test]
    fn the_tile_shows_the_first_letter() {
        assert_eq!(initial("tally"), "T");
        assert_eq!(initial(" 4-way router"), "4");
        assert_eq!(initial(""), "");
    }

    #[test]
    fn a_logo_wins_over_an_icon_and_either_drops_the_letter_tile() {
        let bare = ModelOption::new("a", "Atlas");
        assert!(logo_mark(&bare).is_none());
        let icon = ModelOption::new("a", "Atlas").icon(IconName::Globe);
        assert!(logo_mark(&icon).is_some());
        let logo = icon.logo("logos/atlas.svg");
        assert!(matches!(logo.logo.as_deref(), Some("logos/atlas.svg")));
        assert!(logo_mark(&logo).is_some());
    }

    #[test]
    fn rows_with_a_tagline_take_two_lines() {
        assert_eq!(row_height(true), 48.);
        assert_eq!(row_height(false), 32.);
    }

    #[test]
    fn a_setting_without_a_switch_starts_on() {
        let effort = PickerSetting::new("effort", "Effort")
            .switchable(false)
            .levels(["Low", "Medium", "High"]);
        assert!(setting_on(&effort, false));
        let thinking = PickerSetting::new("think", "Think longer");
        assert!(!setting_on(&thinking, false));
        assert!(setting_on(&thinking, true));
        assert!(!setting_on(&thinking.on(false), true));
    }

    #[test]
    fn the_menu_meets_the_trigger_at_the_asked_corner() {
        assert!(matches!(menu_anchor(false, false), Anchor::TopLeft));
        assert!(matches!(menu_anchor(false, true), Anchor::TopRight));
        assert!(matches!(menu_anchor(true, false), Anchor::BottomLeft));
        assert!(matches!(menu_anchor(true, true), Anchor::BottomRight));
    }
}
