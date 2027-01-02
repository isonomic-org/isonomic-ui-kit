// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filter menu: a few groups of options to filter a list, table or board by.
//!
//! What is picked sits on top as removable chips. Below, each group folds open
//! to its options as checkboxes and says how many of them are picked. The whole
//! list is one stop for the Tab key and is worked with the arrow keys.

use std::{collections::HashSet, rc::Rc};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Button, LogicalStyledExt as _, Presence, PressableExt as _, transition};
use isonomic_ui::component::look::spacing::{CHIP, CONTROL, INLINE, PAIR, PANEL, ROW};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, StyledExt as _, TextRole as _, ThemeStyled as _,
    formatted_value::format_number, h_flex, look, tooltip::Tooltip, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Refineable as _, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TestSupportExt as _, Toggled, Window, accesskit::Live, div,
    percentage, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{
    KeyStopExt as _, ease, ease_out, focus_ring_shadow, hover_wash, over, resting_shadow,
};

/// A group of options that filter by the same thing, such as "Stage".
#[derive(Debug, Clone)]
pub struct FilterGroup {
    id: SharedString,
    label: SharedString,
    options: Vec<(SharedString, SharedString)>,
    chip_prefix: Option<SharedString>,
}

impl FilterGroup {
    /// Create a group with no options.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: Vec::new(),
            chip_prefix: None,
        }
    }

    /// Add an option after the ones already added.
    pub fn option(mut self, id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.options.push((id.into(), label.into()));
        self
    }

    /// Put this in front of an option on its chip, for options that do not
    /// explain themselves: "Score: " turns "80 to 90" into "Score: 80 to 90".
    pub fn chip_prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.chip_prefix = Some(prefix.into());
        self
    }
}

/// The picked options, in the order they were picked. The menu shows them
/// in group and option order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterSelection(Vec<(SharedString, SharedString)>);

impl FilterSelection {
    /// Create an empty selection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an option of a group, by their ids.
    pub fn with(mut self, group: impl Into<SharedString>, option: impl Into<SharedString>) -> Self {
        let (group, option) = (group.into(), option.into());
        if !self.contains(&group, &option) {
            self.0.push((group, option));
        }
        self
    }

    /// Whether an option of a group is picked.
    pub fn contains(&self, group: &str, option: &str) -> bool {
        self.iter().any(|(picked_group, picked)| {
            picked_group.as_ref() == group && picked.as_ref() == option
        })
    }

    /// The picked options of one group.
    pub fn in_group<'a>(&'a self, group: &'a str) -> impl Iterator<Item = &'a SharedString> {
        self.iter()
            .filter(move |(picked_group, _)| picked_group.as_ref() == group)
            .map(|(_, option)| option)
    }

    /// Every picked option with its group, as `(group, option)` ids.
    pub fn iter(&self) -> impl Iterator<Item = &(SharedString, SharedString)> {
        self.0.iter()
    }

    /// How many options are picked.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether nothing is picked.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn toggle(&mut self, group: &SharedString, option: &SharedString) {
        match self
            .0
            .iter()
            .position(|(picked_group, picked)| picked_group == group && picked == option)
        {
            Some(ix) => {
                self.0.remove(ix);
            }
            None => self.0.push((group.clone(), option.clone())),
        }
    }
}

type ChangeHandler = Rc<dyn Fn(&FilterSelection, &mut Window, &mut App)>;
type Dispatch = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// Grouped filters with chips for what is picked.
#[derive(IntoElement)]
pub struct FilterMenu {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    groups: Vec<FilterGroup>,
    value: Option<FilterSelection>,
    default_value: FilterSelection,
    default_open: Option<Vec<SharedString>>,
    hints: bool,
    on_change: Option<ChangeHandler>,
}

impl FilterMenu {
    /// Create a menu titled "Filters" with no groups.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Filters".into(),
            groups: Vec::new(),
            value: None,
            default_value: FilterSelection::new(),
            default_open: None,
            hints: true,
            on_change: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Add a group after the ones already added.
    pub fn group(mut self, group: FilterGroup) -> Self {
        self.groups.push(group);
        self
    }

    /// Control what is picked. Pair it with `on_change`.
    pub fn value(mut self, value: FilterSelection) -> Self {
        self.value = Some(value);
        self
    }

    /// Set what is picked at first, when the menu keeps the selection itself.
    pub fn default_value(mut self, value: FilterSelection) -> Self {
        self.default_value = value;
        self
    }

    /// Set the groups that start open, by id. By default the first one does.
    pub fn default_open(
        mut self,
        groups: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_open = Some(groups.into_iter().map(Into::into).collect());
        self
    }

    /// Whether the keyboard hints show as the last row. On by default.
    pub fn hints(mut self, hints: bool) -> Self {
        self.hints = hints;
        self
    }

    /// Run after every change, with the new selection.
    pub fn on_change(
        mut self,
        handler: impl Fn(&FilterSelection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for FilterMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A line of the list: a group's header, or one option of an open group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Group(usize),
    Option(usize, usize),
}

/// The lines the arrow keys move through: every header, and the options of the
/// groups that are open.
fn visible_rows(groups: &[FilterGroup], open: &[SharedString]) -> Vec<Row> {
    let mut rows = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        rows.push(Row::Group(g));
        if open.contains(&group.id) {
            rows.extend((0..group.options.len()).map(|o| Row::Option(g, o)));
        }
    }
    rows
}

/// Where a key moves the cursor to among `count` rows. It stops at the ends.
fn move_cursor(cursor: usize, count: usize, key: &str) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        "down" => Some((cursor + 1).min(last)),
        "up" => Some(cursor.saturating_sub(1)),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

/// Where each picked option's chip goes: in group and option order, whatever
/// order they were picked in, as `(group, option)` positions.
fn chip_order(groups: &[FilterGroup], value: &FilterSelection) -> Vec<(usize, usize)> {
    let mut remaining: HashSet<_> = value.iter().map(|(g, o)| (g, o)).collect();
    let mut picked = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        for (o, (id, _)) in group.options.iter().enumerate() {
            if remaining.remove(&(&group.id, id)) {
                picked.push((g, o));
            }
        }
    }
    picked
}

fn picked_count(group: &FilterGroup, value: &FilterSelection) -> usize {
    value
        .in_group(&group.id)
        .filter(|picked| group.options.iter().any(|(id, _)| id == *picked))
        .count()
}

/// How many filters a group has picked, in words. Nothing for none.
fn picked_label(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 filter".into()),
        n => Some(format!("{n} filters")),
    }
}

impl Row {
    fn group(self) -> usize {
        match self {
            Row::Group(g) | Row::Option(g, _) => g,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Cursor(Row),
    Activate(Row),
    SetOpen(usize, bool),
    Remove(usize, usize),
    Clear,
}

fn key_action(rows: &[Row], cursor: Row, key: &str) -> Option<Action> {
    let index = rows.iter().position(|row| *row == cursor)?;
    Some(match key {
        "enter" | "space" => Action::Activate(cursor),
        "left" => Action::SetOpen(cursor.group(), false),
        "right" => match cursor {
            Row::Group(g) => Action::SetOpen(g, true),
            Row::Option(..) => Action::Cursor(cursor),
        },
        _ => Action::Cursor(rows[move_cursor(index, rows.len(), key)?]),
    })
}

struct MenuState {
    value: FilterSelection,
    open: Vec<SharedString>,
    // A position in the group survives changes to the length of an earlier panel.
    cursor: Row,
}

impl MenuState {
    fn new(menu: &FilterMenu) -> Self {
        Self {
            value: menu.default_value.clone(),
            open: menu.default_open.clone().unwrap_or_else(|| {
                menu.groups
                    .first()
                    .map(|group| group.id.clone())
                    .into_iter()
                    .collect()
            }),
            cursor: Row::Group(0),
        }
    }

    fn apply(
        &mut self,
        action: Action,
        groups: &[FilterGroup],
        controlled: Option<&FilterSelection>,
    ) -> Option<FilterSelection> {
        let next = match action {
            Action::Cursor(row) => {
                self.cursor = row;
                return None;
            }
            Action::Activate(Row::Group(g)) | Action::SetOpen(g, _) => {
                let id = &groups.get(g)?.id;
                let open = self.open.contains(id);
                let expand = match action {
                    Action::SetOpen(_, expand) => expand,
                    _ => !open,
                };
                if expand && !open {
                    self.open.push(id.clone());
                } else if !expand {
                    self.open.retain(|other| other != id);
                }
                self.cursor = Row::Group(g);
                return None;
            }
            Action::Activate(Row::Option(g, o)) | Action::Remove(g, o) => {
                let mut next = controlled.unwrap_or(&self.value).clone();
                let group = groups.get(g)?;
                let (id, _) = group.options.get(o)?;
                if matches!(action, Action::Remove(..)) {
                    if !next.contains(&group.id, id) {
                        return None;
                    }
                } else {
                    if !self.open.contains(&group.id) {
                        return None;
                    }
                    self.cursor = Row::Option(g, o);
                }
                next.toggle(&group.id, id);
                next
            }
            Action::Clear => {
                if chip_order(groups, controlled.unwrap_or(&self.value)).is_empty() {
                    return None;
                }
                FilterSelection::new()
            }
        };
        if controlled.is_none() {
            self.value = next.clone();
        }
        Some(next)
    }
}

const MAX_PANEL_WIDTH: Pixels = px(420.);
const CHIP_HEIGHT: Pixels = px(30.);
const REMOVE_SIZE: Pixels = px(22.);
const CHIP_END: Pixels = px(5.);
const OPTION_HEIGHT: f32 = 34.;
const OPTION_GAP: f32 = 1.;
const MAX_OPTION_HEIGHT: f32 = 340.;

fn panel_height(count: usize) -> f32 {
    let padding = f32::from(PAIR + INLINE);
    (padding + OPTION_HEIGHT * count as f32 + OPTION_GAP * count.saturating_sub(1) as f32)
        .min(MAX_OPTION_HEIGHT)
}

// Keep the glyph at its normal size throughout the reveal.
fn checkmark(progress: f32, color: isonomic_ui::Hsla) -> impl IntoElement {
    div().flex_none().size(PANEL).child(
        div()
            .h_full()
            .w(PANEL * progress.clamp(0., 1.))
            .overflow_hidden()
            .child(
                Icon::new(IconName::Check)
                    .flex_none()
                    .size(PANEL)
                    .text_color(color),
            ),
    )
}

// Measure the unshrunk row inside the clip. A new line of chips and removal
// of the last line both change the target, even when the strip stays nonempty.
fn chip_strip(
    id: ElementId,
    chips: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let measured = window.use_keyed_state((id.clone(), "measure"), cx, |_, _| None::<f32>);
    let target = *measured.read(cx);
    let height = target.map(|height| {
        transition(
            (id.clone(), "height"),
            height,
            over(320, ease_out()),
            window,
            cx,
        )
    });
    v_flex()
        .on_children_prepainted(move |bounds, window, cx| {
            let height = bounds.first().map(|b| f32::from(b.size.height));
            if height != *measured.read(cx) {
                measured.update(cx, |value, _| *value = height);
                window.request_animation_frame();
            }
        })
        .id(id)
        .role(Role::Group)
        .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite))
        .overflow_hidden()
        .when_some(height, |this, h| this.h(px(h)))
        .child(
            h_flex()
                .flex_none()
                .flex_wrap()
                .gap(INLINE)
                .when(!chips.is_empty(), |this| this.pt(ROW))
                .children(chips),
        )
}

// Reserve a normal chip space for each word boundary, keeping the label
// in a single shaped run for clipping, selection and bidirectional text.
fn chip_text_width(advance: f32, space: f32, gaps: usize) -> f32 {
    let extra = (f32::from(CHIP) - space).max(0.) * gaps as f32;
    (advance + extra).round().max(advance.ceil())
}

// Measure with the same cascading styles that apply when the label paints.
// The host may have a different typeface or weight from this menu.
fn chip_text_style(
    mut inherited: isonomic_ui::TextStyle,
    menu: &StyleRefinement,
    chip: &StyleRefinement,
) -> isonomic_ui::TextStyle {
    inherited.refine(&menu.text);
    inherited.refine(&chip.text);
    inherited
}

fn chip_label_widths(
    window: &Window,
    label: &SharedString,
    menu: &StyleRefinement,
    chip: &StyleRefinement,
) -> Option<(Pixels, Pixels)> {
    let gaps = label
        .split(' ')
        .filter(|part| !part.is_empty())
        .count()
        .saturating_sub(1);
    if gaps == 0 || label.contains('\n') {
        return None;
    }
    let style = chip_text_style(window.text_style(), menu, chip);
    let size = style.font_size.to_pixels(window.rem_size());
    let text = window.text_system();
    let run = style.to_run(label.len());
    let space = text
        .advance(text.resolve_font(&run.font), size, ' ')
        .ok()?
        .width;
    let advance = text.shape_line(label.clone(), size, &[run], None).width;
    let preferred = chip_text_width(advance.into(), space.into(), gaps);
    Some((advance.ceil(), px(preferred)))
}

fn clear_color(
    card: isonomic_ui::Hsla,
    active: isonomic_ui::Hsla,
    enabled: f32,
    hover: f32,
    cx: &App,
) -> isonomic_ui::Hsla {
    // Fade between readable inks. Dimming the whole button also dims
    // the text and makes the disabled label hard to read.
    let disabled = crate::common::readable(cx.theme().muted_foreground, card, cx);
    let rest = look::mix(disabled, active, enabled);
    look::mix(rest, look::ink::strong(cx), hover)
}

// Keep the full name available when a narrow menu clips a label.
fn menu_label(id: ElementId, label: SharedString) -> isonomic_ui::Stateful<isonomic_ui::Div> {
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .child(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
}

fn key_cap(icon: AssetIcon, cx: &App) -> impl IntoElement {
    h_flex()
        .flex_none()
        .justify_center()
        .size(px(22.))
        .rounded(cx.theme().radius)
        .bg(if cx.theme().is_dark() {
            cx.theme().popover
        } else {
            cx.theme().background
        })
        .shadow(resting_shadow(cx))
        .child(Icon::new(icon).size(px(13.)))
}

impl RenderOnce for FilterMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let dark = theme.is_dark();
        let ink = look::ink::strong(cx);
        let paper = theme.background;
        let card = if dark {
            look::mix(theme.popover, ink, 0.02)
        } else {
            paper
        };
        let text = look::mix(ink, card, if dark { 0.18 } else { 0.15 });
        // Counts and Clear all are readable text, even before hover.
        let quiet = theme.muted_foreground;
        let tray = paper.blend(if dark {
            theme.popover.opacity(0.32)
        } else {
            theme.secondary_hover
        });
        let panel_radius = look::corner::outer(look::corner::panel(cx), CHIP);
        let tray_radius = look::corner::outer(panel_radius, CHIP);
        let chip = look::mix(card, ink, if dark { 0.035 } else { 0.05 });
        let box_rest = if dark { chip } else { tray };
        let line_color = look::mix(card, ink, if dark { 0.11 } else { 0.12 });
        let radius = theme.radius;
        let row_radius = theme.radius_lg;
        let (_, held) = isonomic_ui::component::press_fills(look::ink::wash(cx), cx);
        let count_color = crate::common::readable(quiet, card.blend(held), cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| MenuState::new(&self));
        let groups = Rc::new(self.groups);
        let menu = state.read(cx);
        let value = self.value.as_ref().unwrap_or(&menu.value).clone();
        let open = menu.open.clone();
        let rows = visible_rows(&groups, &open);
        let cursor = if rows.contains(&menu.cursor) {
            menu.cursor
        } else {
            Row::Group(menu.cursor.group().min(groups.len().saturating_sub(1)))
        };
        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let act: Dispatch = {
            let groups = groups.clone();
            let controlled = self.value;
            let on_change = self.on_change;
            Rc::new(move |action, window, cx| {
                let changed = state.update(cx, |state, cx| {
                    let changed = state.apply(action, &groups, controlled.as_ref());
                    cx.notify();
                    changed
                });
                if let (Some(value), Some(on_change)) = (changed, &on_change) {
                    on_change(&value, window, cx);
                }
            })
        };

        // Allow 420 pixels of content plus six pixels of tray padding on either side.
        let mut container = v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(MAX_PANEL_WIDTH + INLINE * 2.)
            .p(INLINE)
            .rounded(tray_radius)
            .bg(tray)
            .font_family(cx.theme().font_family.clone())
            .font_normal()
            .text_size(px(12.5))
            .line_height(relative(1.2))
            .text_color(ink)
            .refine_style(&self.style);

        let picked = chip_order(&groups, &value);
        let can_clear = !picked.is_empty();
        let chips = picked
            .into_iter()
            .enumerate()
            .map(|(position, (g, o))| {
                // Keep the focus stop at the same position when a chip goes
                // away. The button and its action still belong to the option.
                let stop = window
                    .use_keyed_state(child_id(format!("chip-stop-{position}")), cx, |_, cx| {
                        cx.focus_handle()
                    })
                    .read(cx)
                    .clone();
                let group = &groups[g];
                let label: SharedString = match &group.chip_prefix {
                    Some(prefix) => format!("{prefix}{}", group.options[o].1).into(),
                    None => group.options[o].1.clone(),
                };
                let enter = Presence::new(child_id(format!("chip-{g}-{o}")), true)
                    .transition(over(260, ease_out()))
                    .sample(window, cx);
                let id = child_id(format!("remove-{g}-{o}"));
                let (hover, listener) = look::tracked_hover(id.clone(), true, window, cx);
                let mut pill = h_flex()
                    .flex_row_dir(cx)
                    .min_w_0()
                    .max_w_full()
                    .gap(PAIR)
                    .h(CHIP_HEIGHT)
                    .ps(ROW, cx)
                    .pe(CHIP_END, cx)
                    .rounded(row_radius)
                    .bg(chip)
                    .text_body_large()
                    .text_color(text)
                    .opacity(enter.progress);
                let widths = chip_label_widths(window, &label, container.style(), pill.style());
                // Wrap at the full shaped width, then allocate spare room to
                // word spacing. The optional space must not force a new row.
                if let Some((required, preferred)) = widths {
                    let fixed = ROW + PAIR + REMOVE_SIZE + CHIP_END;
                    pill = pill
                        .flex_basis(fixed + required)
                        .flex_grow_1()
                        .max_w(fixed + preferred);
                }
                pill.child(
                    menu_label(child_id(format!("chip-label-{g}-{o}")), label.clone())
                        .when_some(widths, |label, (_, preferred)| label.w(preferred)),
                )
                .child(
                    Button::new(id.clone())
                        .track_focus(&stop)
                        .accessibility_id(id.to_string())
                        .accessibility_label(format!("Remove filter {label}"))
                        .flex_none()
                        .justify_center()
                        .size(REMOVE_SIZE)
                        .rounded(radius)
                        .bg(hover_wash(hover, cx))
                        .on_hover(listener)
                        .active(move |s| s.bg(held))
                        .key_stop_inside_on(chip, cx)
                        .child(
                            Icon::new(IconName::Close)
                                .size(px(14.))
                                .text_color(look::mix(quiet, ink, hover)),
                        )
                        .on_click({
                            let act = act.clone();
                            move |_, window, cx| act(Action::Remove(g, o), window, cx)
                        }),
                )
                .into_any_element()
            })
            .collect();
        let chips = chip_strip(child_id("chips".into()), chips, window, cx);
        let clear_id = child_id("clear".into());
        let (hover, listener) = look::tracked_hover(clear_id.clone(), can_clear, window, cx);
        let enabled = transition(
            child_id("clear-enabled".into()),
            if can_clear { 1_f32 } else { 0. },
            over(200, ease()),
            window,
            cx,
        );
        let clear_focus = window
            .use_keyed_state(child_id("clear-focus".into()), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        // Wait for the actual selection to clear. A controlled menu owner
        // can decline a change or move focus in its callback.
        if !can_clear && clear_focus.is_focused(window) {
            let handle = clear_focus.clone();
            window.defer(cx, move |window, cx| {
                if handle.is_focused(window) {
                    window.blur(cx);
                }
            });
        }
        let clear = Button::new(clear_id.clone())
            .track_focus(&clear_focus)
            .accessibility_id(clear_id.to_string())
            .disabled(!can_clear)
            .accessibility_label("Clear all")
            .line_height(relative(1.2))
            .flex_none()
            .px(px(6.))
            .py(px(4.))
            .mr(px(-6.))
            .rounded(look::corner::lg(cx))
            .text_color(clear_color(card, count_color, enabled, hover, cx))
            .bg(hover_wash(hover, cx))
            .when(can_clear, |this| {
                this.key_stop_inside(cx)
                    .on_hover(listener)
                    .active(move |s| s.bg(held))
                    .on_click({
                        let act = act.clone();
                        move |_, window, cx| act(Action::Clear, window, cx)
                    })
            })
            .child("Clear all");

        // Keep one tab stop, with the active button or checkbox reported to
        // assistive technology. Pointer activation moves the same cursor.
        let line = |key: String, row: Row, enabled: bool, window: &mut Window, cx: &mut App| {
            let id = child_id(key);
            let (hover, listener) = look::tracked_hover(id.clone(), enabled, window, cx);
            let current = enabled && is_focused && row == cursor;
            h_flex()
                .id(id.clone())
                .accessibility_id(id.to_string())
                .test_support()
                .flex_none()
                .rounded(row_radius)
                .bg(hover_wash(hover, cx))
                .pressable(enabled)
                .when(enabled, |this| {
                    this.active(move |s| s.bg(held))
                        .on_hover(listener)
                        .on_click({
                            let act = act.clone();
                            let focus = focus.clone();
                            move |_, window, cx| {
                                focus.focus(window, cx);
                                act(Action::Activate(row), window, cx);
                            }
                        })
                })
                .when(current, |this| this.aria_active_descendant())
                .when(
                    current && window.last_input_was_keyboard(),
                    |this| match row {
                        // Group rows are transparent. Paint just the outline so a
                        // filled shadow cannot show through the label and counts.
                        Row::Group(_) => this.focus_ring_style(window, cx),
                        Row::Option(..) => this.shadow(vec![focus_ring_shadow(true, cx)]),
                    },
                )
        };

        let mut list_children: Vec<AnyElement> = Vec::new();
        let mut scrolls = Vec::with_capacity(groups.len());
        for (g, group) in groups.iter().enumerate() {
            let is_open = open.contains(&group.id);
            let scroll = window
                .use_keyed_state(child_id(format!("scroll-{g}")), cx, |_, _| {
                    ScrollHandle::new()
                })
                .read(cx)
                .clone();
            scrolls.push(scroll.clone());
            let turn = transition(
                child_id(format!("chevron-{g}")),
                if is_open { 0.25_f32 } else { 0. },
                over(260, ease_out()),
                window,
                cx,
            );
            let picked = picked_label(picked_count(group, &value));
            let count = format_number(group.options.len() as f64, 0);
            let noun = if group.options.len() == 1 {
                "option"
            } else {
                "options"
            };
            list_children.push(
                line(format!("group-{g}"), Row::Group(g), true, window, cx)
                    .mt(PAIR)
                    .mx(-INLINE)
                    .pl(INLINE)
                    .pr(CONTROL)
                    .h(px(36.))
                    .gap(px(7.))
                    .role(Role::Button)
                    .aria_label(match &picked {
                        Some(picked) => {
                            format!("{}, {count} {noun}, {picked} picked", group.label)
                        }
                        None => format!("{}, {count} {noun}", group.label),
                    })
                    .aria_expanded(is_open)
                    .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite))
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(16.))
                            .flex_none()
                            .text_color(text)
                            .rotate(percentage(turn)),
                    )
                    .child(
                        menu_label(child_id(format!("group-label-{g}")), group.label.clone())
                            .text_body_large()
                            .font_medium(),
                    )
                    .child(div().flex_none().text_color(count_color).child(count))
                    .children(picked.map(|picked| {
                        div()
                            .flex_none()
                            .ml_auto()
                            .text_color(count_color)
                            .child(picked)
                    }))
                    .into_any_element(),
            );

            let full_height = panel_height(group.options.len());
            let height = transition(
                child_id(format!("panel-{g}")),
                if is_open { full_height } else { 0. },
                over(320, ease_out()),
                window,
                cx,
            );
            let shown = transition(
                child_id(format!("panel-fade-{g}")),
                if is_open { 1.0_f32 } else { 0. },
                over(220, ease()),
                window,
                cx,
            );
            if !is_open && height == 0. {
                continue;
            }
            let mut options = Vec::with_capacity(group.options.len());
            for (o, (option_id, label)) in group.options.iter().enumerate() {
                let is_picked = value.contains(&group.id, option_id);
                let filled = transition(
                    child_id(format!("box-{g}-{o}")),
                    if is_picked { 1.0_f32 } else { 0. },
                    over(180, ease()),
                    window,
                    cx,
                );
                let drawn = transition(
                    child_id(format!("tick-{g}-{o}")),
                    if is_picked { 1.0_f32 } else { 0. },
                    over(260, ease_out()),
                    window,
                    cx,
                );
                options.push(
                    line(
                        format!("option-{g}-{o}"),
                        Row::Option(g, o),
                        is_open,
                        window,
                        cx,
                    )
                    .h(px(OPTION_HEIGHT))
                    .px(INLINE)
                    .gap(ROW)
                    .text_color(text)
                    .when(is_open, |this| {
                        this.role(Role::CheckBox)
                            .aria_label(format!("{}: {label}", group.label))
                            .aria_toggled(if is_picked {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                    })
                    .child(
                        h_flex()
                            .justify_center()
                            .flex_none()
                            .size(px(20.))
                            .rounded(radius)
                            .border_1()
                            .border_color(look::mix(line_color, ink, filled))
                            .bg(look::mix(box_rest, ink, filled))
                            .child(checkmark(drawn, paper)),
                    )
                    .child(
                        menu_label(child_id(format!("option-label-{g}-{o}")), label.clone())
                            .flex_1()
                            .text_sheet_title()
                            .font_normal()
                            .line_height(relative(1.2)),
                    )
                    .into_any_element(),
                );
            }
            // Keep the scroll viewport at its full size while revealing it.
            // Collapsing rows can finish fading without accepting clicks.
            let panel = v_flex()
                .id(child_id(format!("options-{g}")))
                .test_support()
                .when(is_open, |this| {
                    this.role(Role::Group).aria_label(group.label.clone())
                })
                .flex_none()
                .h(px(full_height))
                .pt(PAIR)
                .pb(INLINE)
                .gap(px(OPTION_GAP))
                .overflow_x_hidden()
                .when(is_open, |this| {
                    this.overflow_y_scroll().track_scroll(&scroll)
                })
                .opacity(shown)
                .children(options);
            // Extend the scroll viewport as well as the option hit area.
            // Equal inner padding keeps checkboxes aligned with the heading.
            list_children.push(
                v_flex()
                    .flex_none()
                    .mx(-INLINE)
                    .h(px(height))
                    .overflow_hidden()
                    .child(panel)
                    .into_any_element(),
            );
        }

        let list_id = child_id("list".into());
        let list = v_flex()
            .id(list_id.clone())
            .accessibility_id(list_id.to_string())
            .test_support()
            .when(!rows.is_empty(), |this| this.track_focus(&focus))
            .role(Role::Group)
            .aria_label(format!("{} options", self.title))
            .pt(px(6.))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(action) = key_action(&rows, cursor, event.keystroke.key.as_str()) else {
                    return;
                };
                if let Action::Cursor(Row::Option(g, o)) = action {
                    scrolls[g].scroll_to_item(o);
                }
                act(action, window, cx);
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(list_children);

        let hints = self.hints.then(|| {
            h_flex()
                .justify_between()
                .flex_wrap()
                .gap(ROW)
                .px(px(8.))
                .pt(px(10.))
                .pb(px(4.))
                .text_color(text)
                .child(
                    h_flex()
                        .gap(px(5.))
                        .child(key_cap(AssetIcon::ArrowDown, cx))
                        .child(key_cap(AssetIcon::ArrowUp, cx))
                        .child(div().pl(px(4.)).child("To navigate")),
                )
                .child(
                    h_flex()
                        .gap(px(5.))
                        .child(key_cap(AssetIcon::Return, cx))
                        .child(div().pl(px(4.)).child("To select")),
                )
        });

        container
            .child(
                v_flex()
                    .min_w_0()
                    .px(PANEL)
                    .pt(PANEL)
                    .pb(px(10.))
                    .bg(card)
                    .rounded(panel_radius)
                    .border_1()
                    .border_color(if dark {
                        look::ink::hairline(cx)
                    } else {
                        line_color
                    })
                    .shadow(resting_shadow(cx))
                    .child(
                        h_flex()
                            .justify_between()
                            .gap(ROW)
                            .px(px(2.))
                            .text_size(px(16.))
                            .child(
                                menu_label(child_id("title".into()), self.title)
                                    .text_heading_small()
                                    .line_height(relative(1.2)),
                            )
                            .child(clear),
                    )
                    .child(chips)
                    .child(list),
            )
            .children(hints)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Vec<FilterGroup> {
        vec![
            FilterGroup::new("stage", "Stage")
                .option("new", "New")
                .option("won", "Won"),
            FilterGroup::new("region", "Region").option("north", "North"),
        ]
    }

    #[test]
    fn a_selection_keeps_the_order_things_were_picked_in() {
        let mut picked = FilterSelection::new()
            .with("region", "north")
            .with("stage", "won")
            .with("stage", "won");
        assert_eq!(picked.len(), 2);
        assert!(picked.contains("stage", "won"));
        assert!(!picked.contains("stage", "new"));
        assert_eq!(picked.in_group("stage").count(), 1);

        picked.toggle(&"stage".into(), &"new".into());
        picked.toggle(&"region".into(), &"north".into());
        let order: Vec<_> = picked.iter().map(|(_, option)| option.as_ref()).collect();
        assert_eq!(order, ["won", "new"]);
    }

    #[test]
    fn only_open_groups_show_their_options() {
        let open = ["region".into()];
        assert_eq!(
            visible_rows(&groups(), &open),
            [Row::Group(0), Row::Group(1), Row::Option(1, 0)]
        );
        assert_eq!(visible_rows(&groups(), &[]), [Row::Group(0), Row::Group(1)]);
    }

    #[test]
    fn the_cursor_stops_at_the_ends() {
        assert_eq!(move_cursor(0, 3, "down"), Some(1));
        assert_eq!(move_cursor(2, 3, "down"), Some(2));
        assert_eq!(move_cursor(0, 3, "up"), Some(0));
        assert_eq!(move_cursor(1, 3, "end"), Some(2));
        assert_eq!(move_cursor(2, 3, "home"), Some(0));
        assert_eq!(move_cursor(0, 3, "tab"), None);
        assert_eq!(move_cursor(0, 0, "down"), None);
    }

    #[test]
    fn chip_measurement_uses_the_menu_font_and_body_role() {
        use isonomic_ui::{FontWeight, TextStyle};
        let inherited = TextStyle {
            font_family: "Host".into(),
            font_weight: FontWeight::BOLD,
            ..TextStyle::default()
        };
        let mut tray = div().font_family("Menu").font_normal().text_size(px(12.5));
        let mut chip = div().text_body_large();
        let style = chip_text_style(inherited.clone(), tray.style(), chip.style());
        assert_eq!(style.font_family.as_ref(), "Menu");
        assert_eq!(style.font_weight, FontWeight::NORMAL);
        assert_eq!(style.font_size.to_pixels(px(16.)), px(14.));
        let mut custom = tray.font_family("Custom").font_weight(FontWeight::MEDIUM);
        let style = chip_text_style(inherited, custom.style(), chip.style());
        assert_eq!(style.font_family.as_ref(), "Custom");
        assert_eq!(style.font_weight, FontWeight::MEDIUM);
    }

    #[test]
    fn chip_text_keeps_the_full_run_and_allows_for_narrow_spaces() {
        assert_eq!(chip_text_width(52.4, 5., 2), 53.);
        assert_eq!(chip_text_width(52.4, 3., 2), 54.);
        assert_eq!(chip_text_width(52.4, 3., 0), 53.);
        // Space compensation must never cut into the untruncated label.
        for advance in [10., 15.01, 22.5, 33.99] {
            for space in [2.5, 3.75, 4., 5.] {
                for gaps in 0..5 {
                    let width = chip_text_width(advance, space, gaps);
                    assert!(width >= advance);
                    assert!(width <= advance.ceil() + f32::from(CHIP) * gaps as f32);
                }
            }
        }
    }

    #[isonomic_ui::test]
    fn clear_all_stays_legible_as_the_last_filter_changes(cx: &mut isonomic_ui::TestAppContext) {
        use crate::contrast_color_picker::contrast_ratio;
        use isonomic_ui::component::{Theme, ThemeMode};

        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let theme = cx.theme();
                let card = if theme.is_dark() {
                    look::mix(theme.popover, look::ink::strong(cx), 0.02)
                } else {
                    theme.background
                };
                let (_, held) = isonomic_ui::component::press_fills(look::ink::wash(cx), cx);
                let active = crate::common::readable(theme.muted_foreground, card.blend(held), cx);
                for progress in [0., 0.25, 0.5, 0.75, 1.] {
                    let ink = clear_color(card, active, progress, 0., cx);
                    assert!(contrast_ratio(card.blend(ink), card) >= 4.5);
                }
            });
        }
    }

    #[test]
    fn chips_follow_group_and_option_order() {
        let picked = FilterSelection::new()
            .with("region", "north")
            .with("stage", "won")
            .with("stage", "new")
            .with("stage", "gone");
        assert_eq!(chip_order(&groups(), &picked), [(0, 0), (0, 1), (1, 0)]);
    }

    #[test]
    fn a_group_says_how_many_filters_it_has() {
        assert_eq!(picked_label(0), None);
        assert_eq!(picked_label(1).as_deref(), Some("1 filter"));
        assert_eq!(picked_label(3).as_deref(), Some("3 filters"));
    }

    #[test]
    fn repeated_ids_share_selection_but_keep_their_own_rows() {
        let groups = [
            FilterGroup::new("stage", "First")
                .option("won", "Won")
                .option("won", "Won again"),
            FilterGroup::new("stage", "Second")
                .option("won", "Same")
                .option("new", "New"),
        ];
        let value = FilterSelection::new()
            .with("stage", "new")
            .with("stage", "won")
            .with("stage", "missing");
        assert_eq!(chip_order(&groups, &value), [(0, 0), (1, 1)]);
        assert_eq!(picked_count(&groups[0], &value), 1);
        assert_eq!(picked_count(&groups[1], &value), 2);
        let rows = visible_rows(&groups, &["stage".into()]);
        assert_eq!(
            key_action(&rows, Row::Option(0, 0), "down"),
            Some(Action::Cursor(Row::Option(0, 1)))
        );
        assert_eq!(
            key_action(&rows, Row::Option(0, 1), "down"),
            Some(Action::Cursor(Row::Group(1)))
        );
    }

    #[test]
    fn a_controlled_change_is_only_a_proposal_and_hidden_filters_stay_removable() {
        let menu = FilterMenu::new("menu")
            .group(
                FilterGroup::new("stage", "Stage")
                    .option("new", "New")
                    .option("won", "Won"),
            )
            .default_value(FilterSelection::new().with("stage", "new"));
        let mut state = MenuState::new(&menu);
        let value = FilterSelection::new().with("stage", "won");
        let toggle = Action::Activate(Row::Option(0, 1));
        assert_eq!(
            state.apply(toggle, &menu.groups, Some(&value)),
            Some(FilterSelection::new())
        );
        assert_eq!(state.value, menu.default_value);
        assert_eq!(
            state.apply(Action::SetOpen(0, false), &menu.groups, None),
            None
        );
        assert_eq!(state.cursor, Row::Group(0));
        assert_eq!(state.apply(toggle, &menu.groups, None), None);
        assert_eq!(
            state.apply(Action::Remove(0, 0), &menu.groups, None),
            Some(FilterSelection::new())
        );
        assert_eq!(state.apply(Action::Remove(0, 0), &menu.groups, None), None);
        assert_eq!(state.apply(Action::Clear, &menu.groups, None), None);
        let stale = FilterSelection::new().with("stage", "missing");
        assert_eq!(state.apply(Action::Clear, &menu.groups, Some(&stale)), None);
    }

    #[test]
    fn navigation_stops_at_the_last_visible_row_and_folds_from_an_option() {
        let rows = visible_rows(&groups(), &["stage".into()]);
        let option = Row::Option(0, 1);
        assert_eq!(
            key_action(&rows, option, "left"),
            Some(Action::SetOpen(0, false))
        );
        assert_eq!(
            key_action(&rows, option, "right"),
            Some(Action::Cursor(option))
        );
        assert_eq!(
            key_action(&rows, option, "space"),
            Some(Action::Activate(option))
        );
        assert_eq!(
            key_action(&rows, option, "end"),
            Some(Action::Cursor(Row::Group(1)))
        );
        assert_eq!(
            key_action(&rows, Row::Group(1), "right"),
            Some(Action::SetOpen(1, true))
        );
        assert_eq!(key_action(&[], Row::Group(0), "down"), None);
        assert_eq!(panel_height(4), 147.);
        assert_eq!(panel_height(10), 340.);
    }

    #[isonomic_ui::test]
    fn wrapped_chips_keep_removal_targets_and_clear_stays_in_place(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct SmallMenu;
        impl Render for SmallMenu {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                FilterMenu::new("dates")
                    .w(px(190.))
                    .hints(false)
                    .group(
                        FilterGroup::new("date", "Date")
                            .option("today", "Today")
                            .option("tomorrow", "Tomorrow"),
                    )
                    .default_value(
                        FilterSelection::new()
                            .with("date", "tomorrow")
                            .with("date", "today"),
                    )
            }
        }

        cx.update(|cx| {
            isonomic_ui::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|_, _| SmallMenu);
        cx.update(|window, cx| {
            window.render_frame(cx);
            let first = window.find_by_label("Remove filter Today").bounds();
            let next = window.find_by_label("Remove filter Tomorrow").bounds();
            assert_eq!(first.size, isonomic_ui::size(px(22.), px(22.)));
            assert_eq!(first.size, next.size);
            assert_eq!(next.top() - first.top(), px(36.));
            let clear = window.find_by_label("Clear all").bounds();
            window.click((ElementId::from("dates"), "remove-0-0"), cx);
            assert_eq!(window.find_by_label("Date: Today").checked(), Some(false));
            assert_eq!(window.find_by_label("Date: Tomorrow").checked(), Some(true));
            assert!(window.try_find_by_label("Remove filter Today").is_none());
            assert_eq!(
                window.find_by_label("Remove filter Tomorrow").focused(),
                Some(true)
            );
            window.click((ElementId::from("dates"), "clear"), cx);
            assert_eq!(
                window.find_by_label("Date: Tomorrow").checked(),
                Some(false)
            );
            assert!(window.try_find_by_label("Remove filter Tomorrow").is_none());
            let disabled = window.find_by_label("Clear all");
            assert_eq!(disabled.disabled(), Some(true));
            assert_eq!(disabled.bounds(), clear);
            assert!(!disabled.shows_pointer());
        });
    }

    #[isonomic_ui::test]
    fn a_checkbox_uses_the_same_state_for_keys_and_clicks(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct View;
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                FilterMenu::new("menu")
                    .group(FilterGroup::new("status", "Status").option("draft", "Draft"))
            }
        }

        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| View);
        cx.update(|window, cx| {
            window.render_frame(cx);
            let clear = window.find_by_label("Clear all");
            assert_eq!(clear.disabled(), Some(true));
            assert!(!clear.shows_pointer());
            let header = window.find_by_label("Status, 1 option");
            assert_eq!(header.role(), Some(Role::Button));
            assert_eq!(header.expanded(), Some(true));
            assert_eq!(window.find_by_label("Status").role(), Some(Role::Group));
            let row = window.find_by_label("Status: Draft");
            assert_eq!(row.role(), Some(Role::CheckBox));
            assert_eq!(row.checked(), Some(false));
            assert_eq!(row.selected(), None);
            assert_eq!(row.bounds().size.height, px(OPTION_HEIGHT));
            window.focus_next(cx);
            window.render_frame(cx);
            assert_eq!(
                window.find_by_label("Filters options").focused(),
                Some(true)
            );
            window.press("down", cx);
            window.press("enter", cx);
            assert_eq!(window.find_by_label("Status: Draft").checked(), Some(true));
            assert!(window.find_by_label("Clear all").shows_pointer());
            window.click((ElementId::from("menu"), "option-0-0"), cx);
            assert_eq!(window.find_by_label("Status: Draft").checked(), Some(false));
            assert_eq!(window.find_by_label("Clear all").disabled(), Some(true));
            window.press("left", cx);
            assert_eq!(
                window.find_by_label("Status, 1 option").expanded(),
                Some(false)
            );
            assert!(window.try_find_by_label("Status: Draft").is_none());
        });
    }
}
