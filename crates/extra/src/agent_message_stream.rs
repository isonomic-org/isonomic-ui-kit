// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent message stream: a live log of what assistants say to each other, with a composer that can mention them.
//!
//! Each message shows who sent it, who it was for, when, and what it said,
//! with mentions picked out. Status lines from the system sit quietly
//! between them. A filter narrows the log to one participant. The composer
//! at the foot sends a note into the stream; typing @ opens a picker of
//! participants, and Up, Down and Enter choose one.

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, HighlightStyle, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledText, Subscription, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{EscapeLetsGoExt as _, KeyStopExt as _, pixel_mark, resting_shadow};

/// Who a participant is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticipantKind {
    /// An assistant.
    Agent,
    /// A person.
    Person,
}

/// Someone in the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Participant {
    /// Identifies them.
    pub id: SharedString,
    /// Their name as mentioned, without spaces, such as "Reconciler".
    pub handle: SharedString,
    /// What they are.
    pub kind: ParticipantKind,
}

impl Participant {
    /// Create a participant.
    pub fn new(
        id: impl Into<SharedString>,
        handle: impl Into<SharedString>,
        kind: ParticipantKind,
    ) -> Self {
        Self {
            id: id.into(),
            handle: handle.into(),
            kind,
        }
    }
}

/// One line of the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamMessage {
    /// Identifies it.
    pub id: SharedString,
    /// Who sent it; `None` for a system status line.
    pub from: Option<SharedString>,
    /// Who it was for, if anyone in particular.
    pub to: Option<SharedString>,
    /// What it said.
    pub text: SharedString,
    /// When, as written.
    pub when: SharedString,
    /// The message it answers.
    pub reply_to: Option<SharedString>,
    /// Tools it used, as written, such as "web_search x6".
    pub tools: Vec<SharedString>,
    /// Files it made or attached.
    pub files: Vec<SharedString>,
}

impl StreamMessage {
    /// Create a message from a participant.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: Some(from.into()),
            to: None,
            text: text.into(),
            when: SharedString::default(),
            reply_to: None,
            tools: Vec::new(),
            files: Vec::new(),
        }
    }

    /// Create a system status line.
    pub fn status(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            from: None,
            to: None,
            text: text.into(),
            when: SharedString::default(),
            reply_to: None,
            tools: Vec::new(),
            files: Vec::new(),
        }
    }

    /// Quote the message it answers above its text.
    pub fn reply_to(mut self, id: impl Into<SharedString>) -> Self {
        self.reply_to = Some(id.into());
        self
    }

    /// Name a tool it used.
    pub fn tool(mut self, tool: impl Into<SharedString>) -> Self {
        self.tools.push(tool.into());
        self
    }

    /// Name a file it made or attached.
    pub fn file(mut self, file: impl Into<SharedString>) -> Self {
        self.files.push(file.into());
        self
    }

    /// Say who it was for.
    pub fn to(mut self, to: impl Into<SharedString>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// Say when.
    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = when.into();
        self
    }
}

/// What the stream reports.
#[derive(Debug, Clone, PartialEq)]
pub enum MessageStreamEvent {
    /// A note was sent, with the participants it mentions.
    Send {
        /// The text.
        text: SharedString,
        /// Ids of the participants mentioned.
        mentions: Vec<SharedString>,
    },
    /// The filter changed; `None` shows everyone.
    Filter(Option<SharedString>),
}

/// The partial mention being typed at the end of `text`, if any: the
/// letters after the last `@`, with no space since.
pub fn typing_mention(text: &str) -> Option<&str> {
    let at = text.rfind('@')?;
    let before_ok = at == 0 || text[..at].ends_with(char::is_whitespace);
    let after = &text[at + 1..];
    (before_ok && !after.contains(char::is_whitespace)).then_some(after)
}

/// The participants whose handle starts with what's typed, ignoring case.
pub fn mention_matches<'a>(people: &'a [Participant], typed: &str) -> Vec<&'a Participant> {
    let typed = typed.to_lowercase();
    people
        .iter()
        .filter(|p| p.handle.to_lowercase().starts_with(&typed))
        .collect()
}

/// The ids of everyone mentioned in `text`.
pub fn mentions_in(people: &[Participant], text: &str) -> Vec<SharedString> {
    people
        .iter()
        .filter(|p| {
            let tag = format!("@{}", p.handle);
            text.match_indices(&tag).any(|(at, _)| {
                let end = at + tag.len();
                text[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric())
            })
        })
        .map(|p| p.id.clone())
        .collect()
}

/// Byte ranges of mentions in `text`, for highlighting.
pub fn mention_ranges(people: &[Participant], text: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges: Vec<_> = people
        .iter()
        .flat_map(|p| {
            let tag = format!("@{}", p.handle);
            text.match_indices(&tag)
                .map(|(at, _)| at..at + tag.len())
                .collect::<Vec<_>>()
        })
        .collect();
    ranges.sort_by_key(|r| r.start);
    ranges.dedup_by(|b, a| b.start < a.end);
    ranges
}

/// A live log of messages between assistants and people.
pub struct AgentMessageStream {
    people: Vec<Participant>,
    messages: Vec<StreamMessage>,
    filter: Option<SharedString>,
    me: Option<SharedString>,
    live: bool,
    field: Entity<TextareaState>,
    picked: usize,
    _field_events: Subscription,
}

impl EventEmitter<MessageStreamEvent> for AgentMessageStream {}

impl Focusable for AgentMessageStream {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl AgentMessageStream {
    /// Create a stream for these participants.
    pub fn new(people: Vec<Participant>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx)
                .auto_grow(1, 4)
                .placeholder("Write to the stream, @ to mention");
            field.set_submit_on_enter(true, cx);
            field
        });
        let field_events =
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => {
                    if !this.complete_mention(window, cx) {
                        this.send(window, cx);
                    }
                }
                InputEvent::Change => {
                    this.picked = 0;
                    cx.notify();
                }
                _ => {}
            });
        Self {
            people,
            messages: Vec::new(),
            filter: None,
            me: None,
            live: false,
            field,
            picked: 0,
            _field_events: field_events,
        }
    }

    /// Show these messages, oldest first.
    pub fn set_messages(&mut self, messages: Vec<StreamMessage>, cx: &mut Context<Self>) {
        self.messages = messages;
        cx.notify();
    }

    /// Add one message at the end.
    pub fn push(&mut self, message: StreamMessage, cx: &mut Context<Self>) {
        self.messages.push(message);
        cx.notify();
    }

    /// Say which participant is the reader. Their messages stand on the right
    /// and are named "You".
    pub fn set_me(&mut self, me: Option<SharedString>, cx: &mut Context<Self>) {
        self.me = me;
        cx.notify();
    }

    /// Say whether the run is still going, with a light at the top.
    pub fn set_live(&mut self, live: bool, cx: &mut Context<Self>) {
        self.live = live;
        cx.notify();
    }

    /// Show only messages from or to this participant.
    pub fn set_filter(&mut self, filter: Option<SharedString>, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    fn matches(&self, cx: &App) -> Vec<Participant> {
        let text = self.field.read(cx).value();
        typing_mention(&text)
            .map(|typed| {
                mention_matches(&self.people, typed)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn complete_mention(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let found = self.matches(cx);
        let Some(person) = found.get(self.picked.min(found.len().saturating_sub(1))) else {
            return false;
        };
        let text = self.field.read(cx).value().to_string();
        let Some(at) = text.rfind('@') else {
            return false;
        };
        let next = format!("{}@{} ", &text[..at], person.handle);
        self.field
            .update(cx, |field, cx| field.set_value(next, window, cx));
        self.picked = 0;
        cx.notify();
        true
    }

    fn pick(&mut self, handle: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value().to_string();
        if let Some(at) = text.rfind('@') {
            let next = format!("{}@{handle} ", &text[..at]);
            self.field
                .update(cx, |field, cx| field.set_value(next, window, cx));
        }
        self.field.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let mentions = mentions_in(&self.people, trimmed);
        cx.emit(MessageStreamEvent::Send {
            text: trimmed.to_string().into(),
            mentions,
        });
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        cx.notify();
    }

    /// A participant's name as the reader sees it.
    fn name(&self, id: &SharedString) -> SharedString {
        if self.me.as_ref() == Some(id) {
            "You".into()
        } else {
            self.handle(id)
        }
    }

    /// A participant's mark: an agent's pixels, or a person's icon.
    fn mark(&self, spot: &str, id: &SharedString, cell: f32, cx: &App) -> AnyElement {
        let at = self.people.iter().position(|p| &p.id == id);
        let person = at.map(|at| &self.people[at]);
        if person.is_some_and(|p| p.kind == ParticipantKind::Person) {
            return Icon::new(IconName::User)
                .xsmall()
                .text_color(cx.theme().muted_foreground)
                .into_any_element();
        }
        let palette = look::data_palette(cx);
        pixel_mark(
            ElementId::Name(format!("mark-{spot}-{id}").into()),
            &self.handle(id),
            palette[at.unwrap_or(0) % palette.len()],
            false,
            true,
            cell,
        )
    }

    fn handle(&self, id: &SharedString) -> SharedString {
        self.people
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.handle.clone())
            .unwrap_or_else(|| id.clone())
    }
}

impl Render for AgentMessageStream {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let chip = fill.blend(look::ink::wash_strong(cx));
        let accent = theme.primary;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let found = self.matches(cx);
        let picked = self.picked.min(found.len().saturating_sub(1));

        let shown: Vec<&StreamMessage> = self
            .messages
            .iter()
            .filter(|m| {
                self.filter.as_ref().is_none_or(|f| {
                    m.from.as_ref() == Some(f) || m.to.as_ref() == Some(f) || m.from.is_none()
                })
            })
            .collect();

        let chips: Vec<_> = std::iter::once(None)
            .chain(self.people.iter().map(|p| Some(p.clone())))
            .map(|person| {
                let id = person.as_ref().map(|p| p.id.clone());
                let active = self.filter == id;
                let label: SharedString = person
                    .as_ref()
                    .map(|p| self.name(&p.id))
                    .unwrap_or_else(|| "Everyone".into());
                h_flex()
                    .id(ElementId::Name(format!("filter-{label}").into()))
                    .gap_1p5()
                    .h(px(26.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .when(active, |this| this.bg(chip).text_color(ink))
                    .when(!active, |this| this.text_color(quiet))
                    .cursor_pointer()
                    .press_tint_on(if active { chip } else { fill }, cx)
                    .key_stop(cx)
                    .text_label_small()
                    .aria_selected(active)
                    .role(Role::Tab)
                    .aria_label(format!("Show {label}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = id.clone();
                        cx.emit(MessageStreamEvent::Filter(id.clone()));
                        cx.notify();
                    }))
                    // Escape on a filter goes back to everyone.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape"
                            && !event.keystroke.modifiers.modified()
                            && this.filter.is_some()
                        {
                            this.filter = None;
                            cx.emit(MessageStreamEvent::Filter(None));
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }))
                    .children(person.map(|p| self.mark("filter", &p.id, 3., cx)))
                    .child(label)
            })
            .collect();

        let rows: Vec<_> = shown
            .iter()
            .map(|message| {
                let ranges = mention_ranges(&self.people, &message.text);
                let text = StyledText::new(message.text.clone()).with_highlights(
                    ranges
                        .into_iter()
                        .map(|r| {
                            (
                                r,
                                HighlightStyle {
                                    color: Some(accent),
                                    background_color: Some(accent.opacity(0.1)),
                                    ..Default::default()
                                },
                            )
                        })
                        .collect::<Vec<_>>(),
                );
                match &message.from {
                    None => div()
                        .pl(px(34.))
                        .py_1()
                        .text_caption()
                        .text_color(quiet)
                        .child(message.text.clone())
                        .into_any_element(),
                    Some(from) => {
                        let mine = self.me.as_ref() == Some(from);
                        let quoted = message
                            .reply_to
                            .as_ref()
                            .and_then(|id| self.messages.iter().find(|m| &m.id == id));
                        let addressed = |id: &SharedString| {
                            h_flex()
                                .gap_1p5()
                                .text_caption()
                                .text_color(quiet)
                                .child("to")
                                .child(self.mark(&message.id, id, 2.5, cx))
                                .child(div().text_color(ink.opacity(0.8)).child(self.name(id)))
                        };
                        let extras: Vec<_> = message
                            .tools
                            .iter()
                            .map(|tool| (Icon::new(CatalogIcon::Code), tool))
                            .chain(
                                message
                                    .files
                                    .iter()
                                    .map(|file| (Icon::new(IconName::File), file)),
                            )
                            .map(|(icon, words)| {
                                h_flex()
                                    .gap_1()
                                    .h(px(22.))
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .bg(chip)
                                    .text_caption()
                                    .child(icon.xsmall().text_color(quiet))
                                    .child(words.clone())
                            })
                            .collect();
                        let card = v_flex()
                            .min_w_0()
                            .max_w(relative(0.86))
                            .gap_1()
                            .px_3()
                            .py_2()
                            .rounded(radius_lg)
                            .map(|this| {
                                if mine {
                                    this.bg(chip)
                                } else {
                                    this.bg(fill).shadow(look::surface::resting(cx))
                                }
                            })
                            .child(
                                h_flex()
                                    .gap_4()
                                    .justify_between()
                                    .child(div().text_label().child(self.name(from)))
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(message.when.clone()),
                                    ),
                            )
                            .map(|this| match (quoted, &message.to) {
                                (Some(quoted), to) => {
                                    let whose = to.clone().or_else(|| quoted.from.clone());
                                    this.child(
                                        v_flex()
                                            .px_2()
                                            .py_1()
                                            .rounded(radius)
                                            .bg(chip)
                                            .text_caption()
                                            .text_color(quiet)
                                            .children(whose.as_ref().map(addressed))
                                            .child(div().line_clamp(2).child(quoted.text.clone())),
                                    )
                                }
                                (None, Some(to)) if mine => {
                                    this.child(h_flex().child(
                                        addressed(to).px_2().py_0p5().rounded(radius).bg(fill),
                                    ))
                                }
                                (None, Some(to)) => this.child(addressed(to)),
                                (None, None) => this,
                            })
                            .child(div().text_message().child(text))
                            .when(!extras.is_empty(), |this| {
                                this.child(h_flex().flex_wrap().gap_1p5().pt_0p5().children(extras))
                            });
                        h_flex()
                            .items_start()
                            .gap_2()
                            .py_1p5()
                            .when(mine, |this| this.justify_end())
                            .when(!mine, |this| {
                                this.child(
                                    div()
                                        .size(px(26.))
                                        .pt_2()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(self.mark("row", from, 4., cx)),
                                )
                            })
                            .child(card)
                            .into_any_element()
                    }
                }
            })
            .collect();

        let picker = (!found.is_empty()).then(|| {
            v_flex()
                .absolute()
                .bottom(px(76.))
                .left(px(8.))
                .w(px(220.))
                .p_1()
                .rounded(radius)
                .bg(fill)
                .shadow(resting_shadow(cx))
                .children(found.iter().enumerate().map(|(ix, person)| {
                    let handle = person.handle.clone();
                    h_flex()
                        .id(ElementId::Name(format!("mention-{}", person.id).into()))
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(corner::sm(cx))
                        .cursor_pointer()
                        .when(ix != picked, |this| this.press_tint(cx))
                        .when(ix == picked, |this| this.bg(chip))
                        .aria_selected(ix == picked)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.pick(handle.clone(), window, cx)
                        }))
                        .child(
                            Icon::new(if person.kind == ParticipantKind::Agent {
                                IconName::Bot
                            } else {
                                IconName::User
                            })
                            .xsmall()
                            .text_color(quiet),
                        )
                        .child(format!("@{}", person.handle))
                }))
        });

        let count = found.len();
        let audience: SharedString = {
            let text = self.field.read(cx).value();
            let named: Vec<String> = mentions_in(&self.people, &text)
                .iter()
                .map(|id| format!("@{}", self.handle(id)))
                .collect();
            if named.is_empty() {
                "to everyone".into()
            } else {
                format!("to {}", named.join(", ")).into()
            }
        };
        // Flat on the page, as the original sits: no card around the stream
        // and no rule under the tabs. Only the composer is a raised card.
        v_flex()
            .escape_lets_go()
            .w_full()
            .max_w(px(720.))
            .text_color(ink)
            .text_body()
            .child(
                h_flex()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .flex_wrap()
                            .gap_0p5()
                            .children(chips),
                    )
                    .when(self.live, |this| {
                        this.child(
                            h_flex()
                                .flex_none()
                                .gap_1p5()
                                .pr_1()
                                .text_caption()
                                .text_color(theme.info)
                                .child(div().size(px(6.)).rounded_full_style(cx).bg(theme.info))
                                .child("Live"),
                        )
                    }),
            )
            .child(
                v_flex()
                    .id("stream-log")
                    .px_3()
                    .py_1()
                    .max_h(px(520.))
                    .overflow_y_scroll()
                    .children(rows)
                    .when(shown.is_empty(), |this| {
                        this.child(div().py_4().text_color(quiet).child("Nothing said yet."))
                    }),
            )
            .child(
                v_flex()
                    .relative()
                    .m_3()
                    .mt_2()
                    .px_1()
                    .pt_1()
                    .pb_1p5()
                    .rounded(radius_lg)
                    .bg(fill)
                    .shadow(resting_shadow(cx))
                    .capture_key_down(cx.listener(
                        move |this, event: &isonomic_ui::KeyDownEvent, _, cx| {
                            if count == 0 {
                                return;
                            }
                            match event.keystroke.key.as_str() {
                                "down" => {
                                    this.picked = (this.picked + 1) % count;
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                                "up" => {
                                    this.picked = (this.picked + count - 1) % count;
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                                _ => {}
                            }
                        },
                    ))
                    .child(
                        div().w_full().min_w_0().min_h(px(52.)).child(
                            Textarea::new(&self.field)
                                .appearance(false)
                                .aria_label("Message to the stream"),
                        ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .pl_2()
                            .pr_0p5()
                            .pt_1()
                            .child(Icon::new(CatalogIcon::AtSign).small().text_color(quiet))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(audience),
                            )
                            .child(
                                Button::new("stream-send")
                                    .small()
                                    .primary()
                                    .rounded(corner::full(cx))
                                    .icon(IconName::ArrowUp)
                                    .accessibility_label("Send to the stream")
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.send(window, cx)),
                                    ),
                            ),
                    )
                    .children(picker),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people() -> Vec<Participant> {
        vec![
            Participant::new("r", "Reconciler", ParticipantKind::Agent),
            Participant::new("p", "Payables", ParticipantKind::Agent),
            Participant::new("m", "Maya", ParticipantKind::Person),
        ]
    }

    #[test]
    fn a_mention_is_typed_only_after_an_at_with_no_space() {
        assert_eq!(typing_mention("hi @Rec"), Some("Rec"));
        assert_eq!(typing_mention("@"), Some(""));
        assert_eq!(typing_mention("hi @Rec there"), None);
        assert_eq!(typing_mention("mail@home"), None);
    }

    #[test]
    fn matches_and_mentions_find_people() {
        let people = people();
        let found: Vec<_> = mention_matches(&people, "pa")
            .iter()
            .map(|p| p.id.to_string())
            .collect();
        assert_eq!(found, ["p"]);
        assert_eq!(
            mentions_in(&people, "@Maya and @Payables, please"),
            ["p", "m"]
        );
        assert!(mentions_in(&people, "@Mayan").is_empty());
        assert_eq!(mention_ranges(&people, "ok @Maya"), [3..8]);
    }
}
