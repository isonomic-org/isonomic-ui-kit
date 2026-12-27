// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Approval card: an assistant asks before it does something hard to undo.
//!
//! The card names the action, says how risky it is and previews what will
//! happen. Approve and Deny have shortcuts, a request can expire on its own,
//! and once decided the card folds into one resolved row.
//!
//! A read-only card, for a view that cannot act such as an old chat opened to
//! read, shows what was asked with no buttons, no shortcuts and no countdown.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _, DropdownButton},
    checkbox::Checkbox,
    h_flex,
    key_hint::KeyHint,
    menu::PopupMenuItem,
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, BoxShadow, ElementId, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Task, TestSupportExt as _, Window, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::Unanswered;

const SECOND: Duration = Duration::from_secs(1);
/// The countdown turns to the warning colour from here on.
const URGENT_FROM: Duration = Duration::from_secs(10);
/// The note an action that cannot be taken back carries.
pub const IRREVERSIBLE_NOTE: &str = "This can't be undone.";

/// How risky the action is. Set it from the action: anything external, paid
/// or impossible to undo is at least medium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalRisk {
    /// Easy to take back.
    Low,
    /// Others will see it, or it costs something.
    Medium,
    /// Cannot be taken back.
    High,
}

impl ApprovalRisk {
    fn label(self) -> &'static str {
        match self {
            Self::Low => "Low risk",
            Self::Medium => "Medium risk",
            Self::High => "High risk",
        }
    }
}

/// Where a request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalStatus {
    /// Waiting for an answer.
    Pending,
    /// Approved.
    Approved,
    /// Denied, or expired.
    Denied,
}

/// Why a request was denied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenyReason {
    /// A person said no.
    Declined,
    /// Nobody answered in time.
    Expired,
}

type ApproveHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type DenyHandler = Rc<dyn Fn(DenyReason, &mut Window, &mut App)>;
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A request to approve or deny one action.
#[derive(IntoElement)]
pub struct ApprovalCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    description: Option<SharedString>,
    risk: Option<ApprovalRisk>,
    icon: IconName,
    details: Vec<(SharedString, SharedString)>,
    preview: Option<AnyElement>,
    status: Option<ApprovalStatus>,
    default_status: ApprovalStatus,
    expires_in: Option<Duration>,
    busy: bool,
    allow_always: bool,
    always_label: SharedString,
    approve_label: SharedString,
    deny_label: SharedString,
    shortcuts: bool,
    split: bool,
    irreversible: Option<SharedString>,
    on_approve: Option<ApproveHandler>,
    on_deny: Option<DenyHandler>,
    on_edit: Option<Handler>,
    read_only: bool,
    unanswered: Option<Unanswered>,
}

impl ApprovalCard {
    /// Create a request. Word the title as the action: "Send the newsletter".
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            description: None,
            risk: None,
            icon: IconName::CircleAlert,
            details: Vec::new(),
            preview: None,
            status: None,
            default_status: ApprovalStatus::Pending,
            expires_in: None,
            busy: false,
            allow_always: true,
            always_label: "Always allow this action".into(),
            approve_label: "Approve".into(),
            deny_label: "Deny".into(),
            shortcuts: true,
            split: false,
            irreversible: None,
            on_approve: None,
            on_deny: None,
            on_edit: None,
            read_only: false,
            unanswered: None,
        }
    }

    /// One line of context under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Show a risk badge in the header.
    pub fn risk(mut self, risk: ApprovalRisk) -> Self {
        self.risk = Some(risk);
        self
    }

    /// Set the icon in the header tile.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// Add a labelled value to the preview: the recipients, the amount, the target.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }

    /// Show custom content above the details, such as a list of recipients.
    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
        self
    }

    /// Control where the request stands. Setting it back to pending starts a
    /// fresh request with a fresh countdown.
    pub fn status(mut self, status: ApprovalStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Set where the request stands at first, when the card keeps track itself.
    pub fn default_status(mut self, status: ApprovalStatus) -> Self {
        self.default_status = status;
        self
    }

    /// Let the request expire after this long. The countdown pauses while the
    /// card is pointed at.
    pub fn expires_in(mut self, duration: Duration) -> Self {
        self.expires_in = Some(duration);
        self
    }

    /// Lock the card and show Approve busy while the approved action starts.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Whether the "always allow" checkbox shows. On by default.
    pub fn allow_always(mut self, allow: bool) -> Self {
        self.allow_always = allow;
        self
    }

    /// Set the label of the "always allow" checkbox.
    pub fn always_label(mut self, label: impl Into<SharedString>) -> Self {
        self.always_label = label.into();
        self
    }

    /// Set the label of the Approve button.
    pub fn approve_label(mut self, label: impl Into<SharedString>) -> Self {
        self.approve_label = label.into();
        self
    }

    /// Set the label of the Deny button.
    pub fn deny_label(mut self, label: impl Into<SharedString>) -> Self {
        self.deny_label = label.into();
        self
    }

    /// Whether the shortcut hints show on the buttons. The shortcuts work
    /// either way.
    pub fn shortcuts(mut self, shortcuts: bool) -> Self {
        self.shortcuts = shortcuts;
        self
    }

    /// Offer "always allow" from a menu on the Approve button instead of a
    /// checkbox: the button allows once, its menu item (the `always_label`,
    /// such as "Allow for this chat") allows for good. The buttons sit at
    /// the start of the row at their own width, Approve first. With
    /// `allow_always(false)` the menu has nothing to offer, so Approve is a
    /// plain button. Off by default.
    pub fn split_approve(mut self, split: bool) -> Self {
        self.split = split;
        self
    }

    /// Say under the details that the action cannot be taken back, with
    /// [`IRREVERSIBLE_NOTE`]. The note is readable text, found by tests and
    /// assistive technology by its words; its id is the card's own with
    /// "irreversible".
    pub fn irreversible(mut self, irreversible: bool) -> Self {
        self.irreversible = irreversible.then(|| IRREVERSIBLE_NOTE.into());
        self
    }

    /// Say in these words that the action cannot be taken back, in place of
    /// [`IRREVERSIBLE_NOTE`].
    pub fn irreversible_note(mut self, note: impl Into<SharedString>) -> Self {
        self.irreversible = Some(note.into());
        self
    }

    /// Run on Approve, with whether "always allow" was ticked.
    pub fn on_approve(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    /// Run on Deny or Escape, and when the request expires.
    pub fn on_deny(
        mut self,
        handler: impl Fn(DenyReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_deny = Some(Rc::new(handler));
        self
    }

    /// Show an Edit button before Deny.
    pub fn on_edit(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    /// Draw the request for a view that cannot act on it, such as an old chat
    /// opened to read: what was asked, with its details and preview, but no
    /// buttons, no shortcuts and no countdown. A pending request stays drawn
    /// as asked and never expires here. Off by default.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Show that nobody decided the request, and why: it expired or was
    /// withdrawn. The card folds to its resolved row with the cause, never
    /// drawn as a denial, and takes no input. Use it to draw such a request
    /// again from history, whatever its status.
    pub fn unanswered(mut self, unanswered: Option<Unanswered>) -> Self {
        self.unanswered = unanswered;
        self
    }
}

impl Styled for ApprovalCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One second passes. Returns the time left, or `None` when the request has
/// just run out. A paused countdown stands still.
fn tick(remaining: Duration, paused: bool) -> Option<Duration> {
    if paused {
        return Some(remaining);
    }
    remaining.checked_sub(SECOND).filter(|left| !left.is_zero())
}

/// The time left as a clock: "0:42", "1:05".
fn clock(remaining: Duration) -> String {
    let seconds = remaining.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// How long ago a decision was made, for the resolved row.
fn ago(elapsed: Duration) -> String {
    let minutes = elapsed.as_secs() / 60;
    match minutes {
        0 => "just now".into(),
        1..60 => format!("{minutes} min ago"),
        _ => format!("{} h ago", minutes / 60),
    }
}

struct CardState {
    status: ApprovalStatus,
    expired: bool,
    always: bool,
    remaining: Option<Duration>,
    hovered: bool,
    decided_at: Option<Instant>,
    // Copied from the element on every draw, for the countdown to read.
    paused: bool,
    on_deny: Option<DenyHandler>,
    countdown: Option<Task<()>>,
}

impl CardState {
    fn decide(&mut self, status: ApprovalStatus, expired: bool) {
        self.status = status;
        self.expired = expired;
        self.decided_at = Some(Instant::now());
        self.countdown = None;
    }
}

impl RenderOnce for ApprovalCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let chip = theme.muted;
        let warning = theme.warning;
        let danger = theme.danger;
        let success = theme.success;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CardState {
            status: self.default_status,
            expired: false,
            always: false,
            remaining: self.expires_in,
            hovered: false,
            decided_at: None,
            paused: false,
            on_deny: None,
            countdown: None,
        });
        let controlled = self.status.is_some();
        let (status, expired, always, remaining, decided_at) = state.update(cx, |state, cx| {
            // A request set back to pending from outside starts fresh.
            if self.status == Some(ApprovalStatus::Pending) && state.decided_at.is_some() {
                state.decided_at = None;
                state.expired = false;
                state.always = false;
                state.remaining = self.expires_in;
            }
            if let Some(status) = self.status {
                if status != ApprovalStatus::Pending && state.decided_at.is_none() {
                    state.decide(status, false);
                }
                state.status = status;
            }
            state.paused = state.hovered || self.busy;
            state.on_deny = self.on_deny.clone();

            let counting = state.status == ApprovalStatus::Pending
                && state.remaining.is_some()
                && self.unanswered.is_none()
                && !self.read_only;
            if !counting {
                state.countdown = None;
            } else if state.countdown.is_none() {
                state.countdown = Some(cx.spawn_in(window, async move |this, cx| {
                    loop {
                        cx.background_executor().timer(SECOND).await;
                        let running = cx.update(|window, cx| {
                            let Some(this) = this.upgrade() else {
                                return false;
                            };
                            let expired = this.update(cx, |state: &mut CardState, cx| {
                                let left =
                                    state.remaining.and_then(|left| tick(left, state.paused));
                                state.remaining = left;
                                cx.notify();
                                left.is_none().then(|| state.on_deny.clone())
                            });
                            let Some(on_deny) = expired else {
                                return true;
                            };
                            if !controlled {
                                this.update(cx, |state, _| {
                                    state.decide(ApprovalStatus::Denied, true);
                                });
                            } else {
                                this.update(cx, |state, _| state.expired = true);
                            }
                            if let Some(handler) = on_deny {
                                handler(DenyReason::Expired, window, cx);
                            }
                            false
                        });
                        if !running.unwrap_or(false) {
                            break;
                        }
                    }
                }));
            }
            (
                state.status,
                state.expired,
                state.always,
                state.remaining,
                state.decided_at,
            )
        });

        // A request is a card with a hairline inner edge rather than a lift:
        // it sits in a conversation, among messages, not above them.
        let edge = |cx: &App| {
            let ink = cx.theme().foreground;
            vec![BoxShadow {
                color: ink.alpha(
                    ink.a
                        * if cx.theme().mode.is_dark() {
                            0.12
                        } else {
                            0.085
                        },
                ),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            }]
        };
        let hairline = isonomic_ui::component::look::ink::hairline(cx);
        let muted = isonomic_ui::component::look::ink::muted(cx);
        let card = v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(440.))
            .rounded(radius_lg + px(6.))
            .bg(fill)
            .text_color(ink)
            .text_body()
            .line_height(relative(1.45))
            .shadow(edge(cx));

        // A request that ran out is not one a person refused.
        let unanswered = self
            .unanswered
            .or((status == ApprovalStatus::Denied && expired).then_some(Unanswered::Expired));
        if status != ApprovalStatus::Pending || unanswered.is_some() {
            let approved = status == ApprovalStatus::Approved && unanswered.is_none();
            let word = match (approved, unanswered) {
                (true, _) => "Approved",
                (false, Some(why)) => why.label(),
                (false, None) => "Denied",
            };
            let icon: isonomic_ui::assets::IconName = match unanswered {
                _ if approved => IconName::CircleCheck.into(),
                Some(why) => why.icon(),
                None => IconName::CircleX.into(),
            };
            let when = match decided_at {
                Some(at) => format!("{word} · {}", ago(at.elapsed())),
                None => word.to_string(),
            };
            return card
                .child(
                    h_flex()
                        .gap_2p5()
                        .h(px(48.))
                        .px_4()
                        .child(Icon::new(icon).small().flex_none().text_color(if approved {
                            success
                        } else {
                            quiet
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_medium()
                                .child(self.title),
                        )
                        .child(div().flex_none().text_color(quiet).child(when)),
                )
                .refine_style(&self.style);
        }

        let approve_as: ApproveHandler = {
            let state = state.clone();
            let on_approve = self.on_approve.clone();
            let busy = self.busy;
            Rc::new(move |always, window, cx| {
                if busy {
                    return;
                }
                if !controlled {
                    state.update(cx, |state, cx| {
                        state.decide(ApprovalStatus::Approved, false);
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_approve {
                    handler(always, window, cx);
                }
            })
        };
        // The split button's own half allows once; the checkbox says otherwise.
        let approve: Handler = {
            let approve_as = approve_as.clone();
            let always = always && !self.split;
            Rc::new(move |window, cx| approve_as(always, window, cx))
        };
        let deny: Handler = {
            let state = state.clone();
            let on_deny = self.on_deny.clone();
            let busy = self.busy;
            Rc::new(move |window, cx| {
                if busy {
                    return;
                }
                if !controlled {
                    state.update(cx, |state, cx| {
                        state.decide(ApprovalStatus::Denied, false);
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_deny {
                    handler(DenyReason::Declined, window, cx);
                }
            })
        };

        let (badge_color, badge_fill) = match self.risk {
            Some(ApprovalRisk::High) => (danger, danger.opacity(0.1)),
            Some(ApprovalRisk::Medium) => (warning, warning.opacity(0.12)),
            _ => (muted, chip),
        };
        // `secondary` names Command on a Mac and Control elsewhere, so it can
        // only be read with the platform in hand.
        let os = cx.platform_info().os;
        let hint = |keys: &'static str| {
            self.shortcuts
                .then(|| Keystroke::parse_with_os(keys, os).ok().map(KeyHint::new))
                .flatten()
        };
        let has_preview = self.preview.is_some() || !self.details.is_empty();
        let read_only = self.read_only;
        let on_fill = cx.theme().primary_foreground;

        card.on_hover({
            let state = state.clone();
            move |hovered, _, cx| {
                state.update(cx, |state, _| state.hovered = *hovered);
            }
        })
        .on_key_down({
            let approve = approve.clone();
            let deny = deny.clone();
            move |event, window, cx| {
                if read_only {
                    return;
                }
                let keystroke = &event.keystroke;
                if keystroke.key == "enter" && keystroke.modifiers.secondary(cx) {
                    approve(window, cx);
                    cx.stop_propagation();
                } else if keystroke.key == "escape" && !keystroke.modifiers.modified() {
                    deny(window, cx);
                    cx.stop_propagation();
                }
            }
        })
        .p_4()
        .child(
            h_flex()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size_8()
                        .rounded(radius + px(3.))
                        .shadow(edge(cx))
                        .text_color(quiet)
                        .child(Icon::new(self.icon).small()),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pt(px(1.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_medium()
                                .child(self.title),
                        )
                        .children(self.description.map(|description| {
                            div()
                                .truncate()
                                .mt(px(1.))
                                .line_height(px(18.))
                                .text_color(muted)
                                .child(description)
                        })),
                )
                .children(self.risk.map(|risk| {
                    h_flex()
                        .flex_none()
                        .mt(px(1.))
                        .h(px(22.))
                        .px(px(7.))
                        .rounded(radius)
                        .bg(badge_fill)
                        .text_color(badge_color)
                        .text_label_small()
                        .child(risk.label())
                })),
        )
        .when(has_preview, |this| {
            this.child(
                v_flex()
                    .gap_1p5()
                    .mt(px(14.))
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(hairline)
                    .children(self.preview)
                    .children(self.details.into_iter().map(|(label, value)| {
                        h_flex()
                            .items_start()
                            .gap_4()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(56.))
                                    .truncate()
                                    .text_color(quiet)
                                    .child(label),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(value))
                    })),
            )
        })
        .children(self.irreversible.clone().map(|note| {
            div()
                .id((self.id.clone(), "irreversible"))
                .test_support()
                .role(Role::Label)
                .aria_label(note.clone())
                .mt_3()
                .text_caption()
                .text_color(muted)
                .child(note)
        }))
        .when(self.split && !read_only, |this| {
            let always_label = self.always_label.clone();
            let menu_approve = approve_as.clone();
            let deny = deny.clone();
            let on_edit = self.on_edit.clone();
            this.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .mt_4()
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(hairline)
                    .map(|this| {
                        let button = Button::new((self.id.clone(), "approve"))
                            .primary()
                            .loading(self.busy)
                            .label(self.approve_label.clone())
                            .on_click({
                                let approve = approve.clone();
                                move |_, window, cx| approve(window, cx)
                            });
                        // With nothing to put in the menu, Approve is a
                        // plain button.
                        if !split_menu(true, self.allow_always) {
                            return this.child(button);
                        }
                        this.child(
                            DropdownButton::new((self.id.clone(), "approve-split"))
                                .primary()
                                .disabled(self.busy)
                                .menu_accessibility_label(format!(
                                    "More ways to {}",
                                    self.approve_label.to_lowercase()
                                ))
                                .button(button)
                                .dropdown_menu(move |menu, _, _| {
                                    let approve = menu_approve.clone();
                                    menu.item(
                                        PopupMenuItem::new(always_label.clone()).on_click(
                                            move |_, window, cx| approve(true, window, cx),
                                        ),
                                    )
                                }),
                        )
                    })
                    .child(
                        Button::new((self.id.clone(), "deny"))
                            .ghost()
                            .disabled(self.busy)
                            .label(self.deny_label.clone())
                            .on_click(move |_, window, cx| deny(window, cx)),
                    )
                    .when_some(on_edit, |this, on_edit| {
                        this.child(
                            Button::new((self.id.clone(), "edit"))
                                .ghost()
                                .label("Edit")
                                .disabled(self.busy)
                                .on_click(move |_, window, cx| on_edit(window, cx)),
                        )
                    })
                    .children(remaining.map(|left| {
                        div()
                            .flex_none()
                            .ml_auto()
                            .text_caption()
                            .text_color(if left <= URGENT_FROM { warning } else { quiet })
                            .child(format!("Expires in {}", clock(left)))
                    })),
            )
        })
        .when(!self.split && !read_only, |this| {
            this.child(
                h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_2()
                    .mt_4()
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(hairline)
                    .when(self.allow_always, |this| {
                        // Never narrower than its label: in a narrow card the
                        // buttons move to a row of their own instead.
                        this.child(
                            div().flex_none().text_color(muted).child(
                                Checkbox::new((self.id.clone(), "always"))
                                    .label(self.always_label)
                                    .checked(always)
                                    .disabled(self.busy)
                                    .on_click({
                                        let state = state.clone();
                                        move |checked, _, cx| {
                                            state.update(cx, |state, cx| {
                                                state.always = *checked;
                                                cx.notify();
                                            })
                                        }
                                    }),
                            ),
                        )
                    })
                    .child(
                        h_flex()
                            .ml_auto()
                            .max_w_full()
                            .flex_wrap()
                            .justify_end()
                            .gap_1()
                            .children(remaining.map(|left| {
                                div()
                                    .id((self.id.clone(), "expires"))
                                    .test_support()
                                    .role(Role::Timer)
                                    .aria_label(format!("Expires in {}", clock(left)))
                                    .flex_none()
                                    .text_caption()
                                    .text_color(if left <= URGENT_FROM { warning } else { quiet })
                                    .child(format!("Expires in {}", clock(left)))
                            }))
                            .when_some(self.on_edit, |this, on_edit| {
                                this.child(
                                    Button::new((self.id.clone(), "edit"))
                                        .ghost()
                                        .small()
                                        .label("Edit")
                                        .disabled(self.busy)
                                        .on_click(move |_, window, cx| on_edit(window, cx)),
                                )
                            })
                            .child(
                                Button::new((self.id.clone(), "deny"))
                                    .ghost()
                                    .disabled(self.busy)
                                    .accessibility_label(self.deny_label.clone())
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(self.deny_label)
                                            .children(hint("escape")),
                                    )
                                    .on_click(move |_, window, cx| deny(window, cx)),
                            )
                            .child(
                                Button::new((self.id.clone(), "approve"))
                                    .primary()
                                    .loading(self.busy)
                                    .accessibility_label(self.approve_label.clone())
                                    .child(h_flex().gap_1p5().child(self.approve_label).children(
                                        hint("secondary-enter").map(|hint| {
                                            // A key cap in the button's own ink, so
                                            // it reads on the fill at full contrast.
                                            hint.bg(on_fill.opacity(0.14)).text_color(on_fill)
                                        }),
                                    ))
                                    .on_click(move |_, window, cx| approve(window, cx)),
                            ),
                    ),
            )
        })
        .refine_style(&self.style)
    }
}

/// Whether the split Approve button has a menu: only when it has the
/// "always allow" item to offer.
fn split_menu(split: bool, allow_always: bool) -> bool {
    split && allow_always
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_button_has_a_menu_only_with_always_allow() {
        assert!(split_menu(true, true));
        assert!(!split_menu(true, false));
        assert!(!split_menu(false, true));
    }

    #[test]
    fn the_countdown_loses_a_second_unless_paused() {
        let ten = Duration::from_secs(10);
        assert_eq!(tick(ten, false), Some(Duration::from_secs(9)));
        assert_eq!(tick(ten, true), Some(ten));
    }

    #[test]
    fn the_request_runs_out_at_zero() {
        assert_eq!(tick(Duration::from_secs(1), false), None);
        assert_eq!(tick(Duration::from_millis(400), false), None);
        // Paused at the last second, it holds.
        assert_eq!(tick(SECOND, true), Some(SECOND));
    }

    #[test]
    fn the_clock_shows_minutes_and_seconds() {
        assert_eq!(clock(Duration::from_secs(42)), "0:42");
        assert_eq!(clock(Duration::from_secs(65)), "1:05");
        assert_eq!(clock(Duration::from_secs(600)), "10:00");
    }

    #[test]
    fn a_decision_ages_in_words() {
        assert_eq!(ago(Duration::from_secs(20)), "just now");
        assert_eq!(ago(Duration::from_secs(150)), "2 min ago");
        assert_eq!(ago(Duration::from_secs(2 * 3600 + 60)), "2 h ago");
    }
}
