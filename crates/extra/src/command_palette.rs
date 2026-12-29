// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command palette: every action in one searchable list, grouped, with recent ones first and each one's shortcut.
//!
//! With nothing typed, recent commands lead, then every group. Typing
//! narrows to the commands whose names hold the typed letters in order,
//! best matches first, across groups. Up and Down move, Enter runs, and
//! Escape asks the owner to close the palette. Commands that can't run right
//! now are shown greyed with the reason.

use isonomic_ui::a11y::A11yDisabledExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, IconNamed, Sizable as _, Size, h_flex,
    input::{Input, InputEvent, InputState},
    key_hint::{KeyHint, spoken_keystroke},
    look, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement as _, Pixels,
    Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use isonomic_ui::TestSupportExt as _;

use crate::common::{
    FieldWellExt as _, KeyStopExt as _, TrackPressExt as _, focus_ring_shadow, press_state,
};

/// One white cap per key, as the original draws them: "Ctrl" and "1" side by
/// side rather than one chip. Read out as a whole, like a single key hint.
fn key_caps(keys: &Keystroke, cx: &App) -> impl IntoElement + use<> {
    let written = KeyHint::format(keys);
    let parts: Vec<String> = if cfg!(target_os = "macos") {
        written.chars().map(String::from).collect()
    } else {
        written.split('+').map(String::from).collect()
    };
    let spoken = spoken_keystroke(keys, cfg!(target_os = "macos"));
    let line = cx.theme().border;
    let fill = cx.theme().background;
    let quiet = cx.theme().muted_foreground;
    let corner = corner::sm(cx);
    h_flex()
        .id(ElementId::Name(format!("key_hint-{spoken}").into()))
        .role(Role::Label)
        .aria_value(spoken)
        .flex_none()
        .gap_1()
        .children(
            parts
                .into_iter()
                .map(move |part| key_cap(part, line, fill, quiet, corner)),
        )
}

/// A single outlined cap.
fn key_cap(
    text: impl Into<SharedString>,
    line: Hsla,
    fill: Hsla,
    quiet: Hsla,
    corner: Pixels,
) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(20.))
        .min_w(px(20.))
        .px(px(5.))
        .rounded(corner)
        .border_1()
        .border_color(line)
        .bg(fill)
        .text_caption()
        .text_color(quiet)
        .child(text.into())
}

/// Whether a word in a footer hint names a key: a named key such as "Enter"
/// or "Esc", a single letter or digit, a function key, arrows written as
/// symbols ("↑↓"), or keys joined with "+" ("Ctrl+K").
fn is_key_name(word: &str) -> bool {
    const NAMED: &[&str] = &[
        "enter",
        "return",
        "esc",
        "escape",
        "tab",
        "space",
        "shift",
        "ctrl",
        "control",
        "alt",
        "option",
        "opt",
        "cmd",
        "command",
        "meta",
        "super",
        "backspace",
        "delete",
        "del",
        "home",
        "end",
        "pageup",
        "pagedown",
        "up",
        "down",
        "left",
        "right",
        "insert",
    ];
    let one = |part: &str| {
        let lower = part.to_lowercase();
        let mut chars = part.chars();
        let single = matches!((chars.next(), chars.next()), (Some(c), None) if c.is_alphanumeric());
        let function = lower
            .strip_prefix('f')
            .is_some_and(|n| matches!(n.parse::<u8>(), Ok(1..=24)));
        let symbols = !part.is_empty() && !part.chars().any(char::is_alphanumeric);
        single || function || symbols || NAMED.contains(&lower.as_str())
    };
    !word.is_empty() && word.split('+').all(|part| !part.is_empty() && one(part))
}

/// A footer hint such as "Enter to run" split into its keys and its words:
/// `(["Enter"], "to run")`. Keys written together as arrows, "↑↓", get a cap
/// each. A hint is all words when it has no " to " in it, or when anything
/// before the " to " is not a key name, as in "Type to search".
fn split_hint(hint: &str) -> (Vec<String>, &str) {
    let Some(at) = hint.find(" to ") else {
        return (Vec::new(), hint);
    };
    let head = &hint[..at];
    if !head.split_whitespace().all(is_key_name) {
        return (Vec::new(), hint);
    }
    let keys = head
        .split_whitespace()
        .flat_map(|key| {
            if key.chars().count() > 1 && !key.chars().any(char::is_alphanumeric) {
                key.chars().map(String::from).collect::<Vec<_>>()
            } else {
                vec![key.to_string()]
            }
        })
        .collect();
    (keys, &hint[at + 1..])
}

/// One command.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteCommand {
    /// Identifies it.
    pub id: SharedString,
    /// What it does.
    pub name: SharedString,
    /// Its group, such as "Invoices".
    pub group: SharedString,
    /// Its shortcut, if it has one.
    pub keys: Option<Keystroke>,
    /// Why it can't run right now, if it can't.
    pub unavailable: Option<SharedString>,
    /// The path of an icon in front of its name, if it has one. Set it with
    /// [`Self::icon`].
    pub icon: Option<SharedString>,
    /// A quiet note at the end of its row, such as a date or a count.
    pub meta: Option<SharedString>,
    /// Where it happens or what it covers, quiet beside its name.
    pub detail: Option<SharedString>,
}

impl PaletteCommand {
    /// Create a command.
    pub fn new(
        id: impl Into<SharedString>,
        group: impl Into<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            group: group.into(),
            keys: None,
            unavailable: None,
            icon: None,
            meta: None,
            detail: None,
        }
    }

    /// Say where it happens or what it covers, quietly beside its name.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Put an icon in front of its name: any icon in the catalog
    /// (`isonomic_ui::assets::IconName`) or in the component icon set.
    pub fn icon(mut self, icon: impl IconNamed) -> Self {
        self.icon = Some(icon.path());
        self
    }

    /// Add a quiet note at the end of its row, such as a date or a count.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Give it a shortcut, such as "cmd-shift-p".
    pub fn keys(mut self, keys: &'static str) -> Self {
        self.keys = Keystroke::parse(keys).ok();
        self
    }

    /// Say why it can't run right now.
    pub fn unavailable(mut self, why: impl Into<SharedString>) -> Self {
        self.unavailable = Some(why.into());
        self
    }
}

/// Whether the typed letters appear in order in `name`, and how well: lower is better.
pub fn match_rank(name: &str, typed: &str) -> Option<usize> {
    let name = name.to_lowercase();
    let typed: String = typed
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if typed.is_empty() {
        return Some(0);
    }
    if let Some(at) = name.find(&typed) {
        return Some(at);
    }
    let mut first = None;
    let mut last = 0;
    let mut letters = typed.chars().peekable();
    for (at, c) in name.char_indices() {
        if letters.peek() == Some(&c) {
            first.get_or_insert(at);
            last = at;
            letters.next();
        }
    }
    (letters.peek().is_none()).then(|| 100 + first.unwrap_or(0) + last)
}

/// What the palette reports.
#[derive(Debug, Clone, PartialEq)]
pub enum PaletteEvent {
    /// Run this command.
    Run(SharedString),
    /// Close the palette.
    Dismiss,
}

/// How the palette is drawn and behaves, apart from what it holds. Every
/// field starts at the palette's long-standing look.
struct PaletteOptions {
    width: Pixels,
    input_size: Size,
    escape_hint: bool,
    row_height: Pixels,
    keep_groups: bool,
    footer_hints: Option<Vec<SharedString>>,
    open_keys: Option<Keystroke>,
    select_first: bool,
    empty_text: SharedString,
    hold_focus: bool,
}

impl Default for PaletteOptions {
    fn default() -> Self {
        Self {
            width: px(520.),
            input_size: Size::Medium,
            escape_hint: false,
            row_height: px(40.),
            keep_groups: false,
            footer_hints: None,
            open_keys: None,
            select_first: true,
            empty_text: "No commands match.".into(),
            hold_focus: false,
        }
    }
}

/// A searchable list of commands.
pub struct CommandPalette {
    commands: Vec<PaletteCommand>,
    recent: Vec<SharedString>,
    field: Entity<InputState>,
    cursor: usize,
    /// Whether the person has typed or pressed an arrow since the palette
    /// was made or last reset. Until then no row is selected when
    /// `select_first` is off.
    touched: bool,
    options: PaletteOptions,
    scroll: ScrollHandle,
    _events: Subscription,
}

impl EventEmitter<PaletteEvent> for CommandPalette {}

impl Focusable for CommandPalette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl CommandPalette {
    /// Create a palette.
    pub fn new(commands: Vec<PaletteCommand>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Type a command"));
        let events = cx.subscribe_in(&field, window, |this, _, event, _, cx| match event {
            InputEvent::Change => {
                this.cursor = 0;
                this.touched = true;
                this.scroll.scroll_to_top_of_item(0);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.run(cx),
            _ => {}
        });
        Self {
            commands,
            recent: Vec::new(),
            field,
            cursor: 0,
            touched: false,
            options: PaletteOptions::default(),
            scroll: ScrollHandle::new(),
            _events: events,
        }
    }

    /// Set the palette's greatest width. The default is 520 px.
    pub fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.options.width = width;
        cx.notify();
    }

    /// Set the words shown in the empty field. The default is "Type a command".
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.update(cx, |field, cx| {
            field.set_placeholder(placeholder, window, cx)
        });
    }

    /// Set the size of the field. The default is medium.
    pub fn set_input_size(&mut self, size: Size, cx: &mut Context<Self>) {
        self.options.input_size = size;
        cx.notify();
    }

    /// Show an Esc key at the end of the field. Off by default.
    pub fn set_escape_hint(&mut self, show: bool, cx: &mut Context<Self>) {
        self.options.escape_hint = show;
        cx.notify();
    }

    /// Set the height of each row. The default is 40 px.
    pub fn set_row_height(&mut self, height: Pixels, cx: &mut Context<Self>) {
        self.options.row_height = height;
        cx.notify();
    }

    /// Keep commands under their group headings while the person types,
    /// instead of one list of best matches. Off by default.
    pub fn set_keep_groups(&mut self, keep: bool, cx: &mut Context<Self>) {
        self.options.keep_groups = keep;
        cx.notify();
    }

    /// Set the hints in the footer, such as "Enter to open"; the keys before
    /// "to" show as key caps. An empty list hides the footer. The default is
    /// the three hints for moving, running and closing.
    pub fn set_footer_hints(
        &mut self,
        hints: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        self.options.footer_hints = Some(hints.into_iter().map(Into::into).collect());
        cx.notify();
    }

    /// Name the keys that open the palette, such as "ctrl-k", at the
    /// footer's end. None by default.
    pub fn set_open_keys(&mut self, keys: &'static str, cx: &mut Context<Self>) {
        let parsed = Keystroke::parse(keys);
        debug_assert!(parsed.is_ok(), "set_open_keys: {keys:?} is not a keystroke");
        self.options.open_keys = parsed.ok();
        cx.notify();
    }

    /// Whether the first row is selected as soon as the palette shows. On by
    /// default. Off, no row is selected, and Enter does nothing, until the
    /// person types or presses an arrow.
    pub fn set_select_first(&mut self, select: bool, cx: &mut Context<Self>) {
        self.options.select_first = select;
        cx.notify();
    }

    /// Set the words shown when nothing matches. The default is "No commands match."
    pub fn set_empty_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.options.empty_text = text.into();
        cx.notify();
    }

    /// Keep the keyboard inside the palette: Tab and Shift+Tab stay on the
    /// field instead of moving to whatever is behind it. Off by default; turn
    /// it on where the palette is shown over other content.
    pub fn set_hold_focus(&mut self, hold: bool, cx: &mut Context<Self>) {
        self.options.hold_focus = hold;
        cx.notify();
    }

    /// Forget that the person typed or pressed an arrow, so the next showing
    /// starts with no row selected when selecting the first row is off.
    pub fn reset_selection(&mut self, cx: &mut Context<Self>) {
        self.cursor = 0;
        self.touched = false;
        self.scroll.scroll_to_top_of_item(0);
        cx.notify();
    }

    /// The selected row, if one is.
    fn selected(&self, count: usize) -> Option<usize> {
        if count == 0 || (!self.options.select_first && !self.touched) {
            return None;
        }
        Some(self.cursor.min(count - 1))
    }

    /// Set the recent commands, newest first, by id.
    pub fn set_recent(&mut self, recent: Vec<SharedString>, cx: &mut Context<Self>) {
        self.recent = recent;
        cx.notify();
    }

    /// The rows showing, each with its heading if it starts a group.
    fn rows(&self, cx: &App) -> Vec<(Option<SharedString>, PaletteCommand)> {
        let typed = self.field.read(cx).value().to_string();
        if !typed.trim().is_empty() {
            let mut found: Vec<_> = self
                .commands
                .iter()
                .filter_map(|c| match_rank(&c.name, &typed).map(|r| (r, c.clone())))
                .collect();
            found.sort_by_key(|(r, _)| *r);
            if self.options.keep_groups {
                // Groups keep the order they first appear in; inside a
                // group the best match leads.
                let mut groups: Vec<SharedString> = Vec::new();
                for c in &self.commands {
                    if !groups.contains(&c.group) {
                        groups.push(c.group.clone());
                    }
                }
                let mut rows = Vec::new();
                for group in groups {
                    for (ix, (_, c)) in found.iter().filter(|(_, c)| c.group == group).enumerate() {
                        rows.push((if ix == 0 { Some(group.clone()) } else { None }, c.clone()));
                    }
                }
                return rows;
            }
            return found
                .into_iter()
                .enumerate()
                .map(|(ix, (_, c))| {
                    (
                        if ix == 0 {
                            Some("Best matches".into())
                        } else {
                            None
                        },
                        c,
                    )
                })
                .collect();
        }
        let mut rows = Vec::new();
        for (ix, id) in self.recent.iter().enumerate() {
            if let Some(c) = self.commands.iter().find(|c| &c.id == id) {
                rows.push((
                    if ix == 0 { Some("Recent".into()) } else { None },
                    c.clone(),
                ));
            }
        }
        let mut groups: Vec<SharedString> = Vec::new();
        for c in &self.commands {
            if !groups.contains(&c.group) {
                groups.push(c.group.clone());
            }
        }
        for group in groups {
            for (ix, c) in self
                .commands
                .iter()
                .filter(|c| c.group == group)
                .enumerate()
            {
                rows.push((if ix == 0 { Some(group.clone()) } else { None }, c.clone()));
            }
        }
        rows
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let Some(selected) = self.selected(rows.len()) else {
            return;
        };
        if let Some((_, command)) = rows.get(selected) {
            if command.unavailable.is_none() {
                cx.emit(PaletteEvent::Run(command.id.clone()));
            }
        }
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx);
        let count = rows.len();
        let hold_focus = self.options.hold_focus;
        let field_press = press_state("palette-field-held".into(), window, cx);
        let field_held = *field_press.read(cx);
        // Each row's stored Tab stop, so the arrows carry focus along with
        // the highlight when a row, not the field, holds the keyboard.
        let row_stops: Vec<FocusHandle> = if hold_focus {
            Vec::new()
        } else {
            (0..count)
                .map(|ix| {
                    window
                        .use_keyed_state(
                            ElementId::Name(format!("palette-row-focus-{ix}").into()),
                            cx,
                            |_, cx| cx.focus_handle().tab_stop(true),
                        )
                        .read(cx)
                        .clone()
                })
                .collect()
        };
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let chip = fill.blend(look::ink::wash_strong(cx));
        let selected = self.selected(count);
        let row_height = self.options.row_height;
        let field_focus = self.field.focus_handle(cx);
        let field_ring = field_focus.is_focused(window) && window.last_input_was_keyboard();
        let footer_hints: Vec<SharedString> =
            self.options.footer_hints.clone().unwrap_or_else(|| {
                vec![
                    "\u{2191}\u{2193} to move".into(),
                    "Enter to run".into(),
                    "Esc to close".into(),
                ]
            });

        // A command's first row has an id made from the command's id alone, so
        // a test can find it without knowing its place. A command shown a
        // second time, such as under Recent and under its group, keeps its
        // index in the later row's id so the two stay apart.
        let mut seen: Vec<SharedString> = Vec::new();
        let list: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(ix, (heading, command))| {
                let id = command.id.clone();
                let row_id: SharedString = if seen.contains(&command.id) {
                    format!("command-{}-{ix}", command.id).into()
                } else {
                    seen.push(command.id.clone());
                    format!("command-{}", command.id).into()
                };
                let meta_id: SharedString = format!("{row_id}-meta").into();
                let off = command.unavailable.is_some();
                v_flex()
                    .children(heading.clone().map(|h| {
                        div()
                            .px_2()
                            .pt_3()
                            .pb_1p5()
                            .text_eyebrow()
                            .text_color(quiet)
                            .child(h.to_uppercase())
                    }))
                    .child(
                        h_flex()
                            .id(ElementId::Name(row_id))
                            .test_support()
                            .gap_2p5()
                            .px_2()
                            .h(row_height)
                            .rounded(corner::lg(cx))
                            .when(selected == Some(ix), |this| this.bg(chip))
                            .when(!off, |this| this.cursor_pointer())
                            .when(!off && selected != Some(ix), |this| this.press_tint(cx))
                            .when(!off && selected == Some(ix), |this| {
                                this.press_tint_on(chip, cx)
                            })
                            // Tab moves from row to row, unless the palette
                            // holds the keyboard in its field.
                            // An unavailable row still takes the arrows' focus
                            // but is no Tab stop.
                            .when_some(row_stops.get(ix), |this, stop| {
                                let stop = stop.clone().tab_stop(!off);
                                this.track_focus(&stop)
                                    .when(!off, |this| this.key_stop_inside(cx))
                            })
                            .aria_selected(selected == Some(ix))
                            .role(Role::ListBoxOption)
                            .aria_label(match &command.unavailable {
                                Some(why) => format!("{}, unavailable: {why}", command.name),
                                None => command.name.to_string(),
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.cursor = ix;
                                this.touched = true;
                                if !off {
                                    cx.emit(PaletteEvent::Run(id.clone()));
                                }
                            }))
                            .children(command.icon.clone().map(|path| {
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.))
                                    .child(
                                        Icon::default()
                                            .path(path)
                                            .size(px(16.))
                                            .text_color(if off { quiet } else { ink }),
                                    )
                            }))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .when(off, |this| this.text_color(quiet))
                                                    .child(command.name.clone()),
                                            )
                                            .children(command.detail.clone().map(|detail| {
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_color(quiet)
                                                    .child(detail)
                                            })),
                                    )
                                    .children(command.unavailable.clone().map(|why| {
                                        div().text_caption().text_color(quiet).truncate().child(why)
                                    })),
                            )
                            .children(command.meta.clone().map(|meta| {
                                div()
                                    .id(ElementId::Name(meta_id))
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label(meta.clone())
                                    .flex_none()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(meta)
                            }))
                            .children(command.keys.as_ref().map(|keys| key_caps(keys, cx)))
                            // An unavailable command is read out as disabled.
                            .a11y_disabled(off),
                    )
            })
            .collect();

        v_flex()
            .w_full()
            .max_w(self.options.width)
            .rounded(theme.radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(look::surface::floating(cx))
            .when(hold_focus, |this| {
                // Tab would move to whatever is behind the palette; keep it
                // on the field, where typing and the arrows work.
                this.capture_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        field_focus.focus(window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                // A focused row moves from where it is, and focus goes with it.
                let focused_row = row_stops.iter().position(|stop| stop.is_focused(window));
                let from = focused_row.or(selected);
                let land = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    if focused_row.is_some()
                        && let Some(stop) = row_stops.get(this.cursor)
                    {
                        stop.focus(window, cx);
                    }
                    this.scroll.scroll_to_item(this.cursor);
                    this.touched = true;
                    cx.notify();
                    cx.stop_propagation();
                };
                match event.keystroke.key.as_str() {
                    "down" if count > 0 => {
                        // The first arrow lands on the first row when none was selected.
                        this.cursor = match from {
                            Some(at) => (at + 1) % count,
                            None => 0,
                        };
                        land(this, window, cx);
                    }
                    "up" if count > 0 => {
                        this.cursor = match from {
                            Some(at) => (at + count - 1) % count,
                            None => count - 1,
                        };
                        land(this, window, cx);
                    }
                    "escape" => cx.emit(PaletteEvent::Dismiss),
                    _ => {}
                }
            }))
            .child(
                div()
                    .id("palette-field")
                    .p_2()
                    .rounded_t(theme.radius_lg)
                    .border_b_1()
                    .border_color(line)
                    // The field already has the caret, so a press shows as
                    // the held fill for as long as it lasts.
                    .field_well(cx.theme().transparent, field_held, cx)
                    .track_press(field_press)
                    .cursor_text()
                    .when(field_ring, |this| {
                        this.shadow(vec![focus_ring_shadow(true, cx)])
                    })
                    .child(
                        Input::new(&self.field)
                            .appearance(false)
                            .with_size(self.options.input_size)
                            .prefix(Icon::new(IconName::Search).small().text_color(quiet))
                            .when(self.options.escape_hint, |this| {
                                // The word, on every platform: a key chip would
                                // draw the escape symbol on some.
                                this.suffix(
                                    div()
                                        .id("palette-escape-hint")
                                        .role(Role::Label)
                                        .aria_label("Escape")
                                        .flex_none()
                                        .px_1()
                                        .py_0p5()
                                        .rounded(corner::xs(cx))
                                        .border_1()
                                        .border_color(line)
                                        .bg(fill)
                                        .text_caption()
                                        .text_color(quiet)
                                        .child("Esc"),
                                )
                            })
                            .when(!self.options.escape_hint, |this| {
                                // An Enter cap at the end of the field, as the
                                // original has: Enter runs the selected row.
                                this.suffix(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(20.))
                                        .rounded(corner::sm(cx))
                                        .border_1()
                                        .border_color(line)
                                        .bg(fill)
                                        .child(
                                            Icon::new(isonomic_ui::assets::IconName::Return)
                                                .xsmall()
                                                .text_color(quiet),
                                        ),
                                )
                            }),
                    ),
            )
            .child(
                v_flex()
                    .id("palette-list")
                    .test_support()
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p_1()
                    .children(list)
                    .when(count == 0, |this| {
                        this.child(
                            div()
                                .px_3()
                                .py_4()
                                .text_color(quiet)
                                .child(self.options.empty_text.clone()),
                        )
                    }),
            )
            .when(
                !footer_hints.is_empty() || self.options.open_keys.is_some(),
                |this| {
                    let corner = corner::sm(cx);
                    let cap_line = theme.border;
                    this.child(
                        h_flex()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(line)
                            .text_caption()
                            .text_color(quiet)
                            .children(footer_hints.iter().map(|hint| {
                                let (keys, words) = split_hint(hint);
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        h_flex().gap_1().children(keys.into_iter().map(|key| {
                                            key_cap(key, cap_line, fill, quiet, corner)
                                        })),
                                    )
                                    .child(SharedString::from(words.to_string()))
                            }))
                            .child(div().flex_1())
                            .children(self.options.open_keys.as_ref().map(|keys| {
                                h_flex()
                                    .gap_1p5()
                                    .child(key_caps(keys, cx))
                                    .child("to open")
                            })),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_hints_split_into_keys_and_words() {
        assert_eq!(split_hint("Enter to run"), (vec!["Enter".into()], "to run"));
        assert_eq!(
            split_hint("\u{2191}\u{2193} to move"),
            (vec!["\u{2191}".into(), "\u{2193}".into()], "to move")
        );
        assert_eq!(
            split_hint("Tab to jump between sections").1,
            "to jump between sections"
        );
        assert_eq!(
            split_hint("Type to search"),
            (Vec::<String>::new(), "Type to search")
        );
        assert_eq!(split_hint("Ctrl+K to open").0, vec!["Ctrl+K".to_string()]);
        assert_eq!(
            split_hint("Nothing here"),
            (Vec::<String>::new(), "Nothing here")
        );
    }

    #[test]
    fn whole_words_beat_scattered_letters() {
        assert_eq!(match_rank("Send reminders", "remind"), Some(5));
        assert!(match_rank("Send reminders", "sdr").unwrap() >= 100);
        assert_eq!(match_rank("Void invoice", "zz"), None);
        assert_eq!(match_rank("Anything", ""), Some(0));
    }
}
