// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project summary card: a project at a glance, opening onto its subtasks.
//!
//! The header shows a ring of how far along it is with what is left in the
//! middle, the project's name, its status and when it's due, and who's on
//! it. The status chip is a menu for a new status and the faces are a menu
//! for taking someone off. Open, the card lists the subtasks to tick and a
//! footer with how many are left and an Open button. Every edit goes to the
//! owner, which passes the project back.

use std::rc::Rc;

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    div, prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, Tone, paint_progress_ring, resting_shadow, wire_stroke};

/// How a project is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectStatus {
    /// Going to plan.
    OnTrack,
    /// Could slip.
    AtRisk,
    /// Has slipped.
    OffTrack,
    /// Finished.
    Done,
}

impl ProjectStatus {
    /// Every status, in menu order.
    pub const ALL: [ProjectStatus; 4] = [Self::OnTrack, Self::AtRisk, Self::OffTrack, Self::Done];

    /// Its name.
    pub fn word(self) -> &'static str {
        match self {
            Self::OnTrack => "On track",
            Self::AtRisk => "At risk",
            Self::OffTrack => "Off track",
            Self::Done => "Done",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Self::OnTrack => Tone::Info,
            Self::AtRisk => Tone::Warning,
            Self::OffTrack => Tone::Danger,
            Self::Done => Tone::Success,
        }
    }
}

/// One subtask.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtask {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub label: SharedString,
    /// Whether it's done.
    pub done: bool,
}

impl Subtask {
    /// Create an open subtask.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            done: false,
        }
    }

    /// Mark it done.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }
}

/// What the card reports.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectEdit {
    /// The card was opened or closed.
    Toggle,
    /// A new status was picked.
    Status(ProjectStatus),
    /// A person was taken off.
    RemovePerson(SharedString),
    /// A subtask was ticked or unticked.
    Subtask(SharedString, bool),
    /// The footer's Open button was pressed.
    Open,
}

/// The ring as one segment per subtask, with a small gap between them,
/// clockwise from twelve o'clock; the done ones in `color`.
fn paint_segments(
    bounds: isonomic_ui::Bounds<isonomic_ui::Pixels>,
    (total, done): (usize, usize),
    width: f32,
    track: Hsla,
    color: Hsla,
    window: &mut Window,
) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let radius = (bounds.size.width.min(bounds.size.height).to_f64() as f32 - width) / 2.;
    let (x, y) = (
        bounds.center().x.to_f64() as f32,
        bounds.center().y.to_f64() as f32,
    );
    // The gap is measured along the ring, so it stays the same at any size.
    let gap = (width * 1.6 + 1.) / radius.max(1.);
    let each = TAU / total as f32;
    for n in 0..total {
        let start = n as f32 * each + gap / 2. - FRAC_PI_2;
        let sweep = (each - gap).max(0.01);
        let steps = 12;
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|step| {
                let angle = start + sweep * step as f32 / steps as f32;
                (x + radius * angle.cos(), y + radius * angle.sin())
            })
            .collect();
        wire_stroke(&points, width, if n < done { color } else { track }, window);
    }
}

/// Initials for a name: up to two letters.
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

type EditHandler = Rc<dyn Fn(ProjectEdit, &mut Window, &mut App)>;

/// A project summary that opens for quick edits.
#[derive(IntoElement)]
pub struct ProjectSummaryCard {
    id: ElementId,
    style: StyleRefinement,
    name: SharedString,
    status: ProjectStatus,
    people: Vec<SharedString>,
    due: SharedString,
    subtasks: Vec<Subtask>,
    open: bool,
    on_edit: Option<EditHandler>,
}

impl ProjectSummaryCard {
    /// Create a card.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        status: ProjectStatus,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            name: name.into(),
            status,
            people: Vec::new(),
            due: SharedString::default(),
            subtasks: Vec::new(),
            open: false,
            on_edit: None,
        }
    }

    /// Set who's on it.
    pub fn people(mut self, people: Vec<SharedString>) -> Self {
        self.people = people;
        self
    }

    /// Set when it's due, as written.
    pub fn due(mut self, due: impl Into<SharedString>) -> Self {
        self.due = due.into();
        self
    }

    /// Set its subtasks.
    pub fn subtasks(mut self, subtasks: Vec<Subtask>) -> Self {
        self.subtasks = subtasks;
        self
    }

    /// Open it for edits.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Run with each edit.
    pub fn on_edit(
        mut self,
        handler: impl Fn(ProjectEdit, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }
}

impl Styled for ProjectSummaryCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ProjectSummaryCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let radius_lg = theme.radius_lg;
        let tone = self.status.tone();
        let tone_color = tone.color(cx);
        let tint = tone.tint(cx);
        // Progress is drawn in blue whatever the status says.
        let progress = theme.info;
        let done = self.subtasks.iter().filter(|s| s.done).count();
        let total = self.subtasks.len();
        let share = if total == 0 {
            0.
        } else {
            done as f32 / total as f32
        };
        let edit = self.on_edit.clone();
        let emit = move |e: ProjectEdit, window: &mut Window, cx: &mut App| {
            if let Some(edit) = &edit {
                edit(e, window, cx);
            }
        };
        let emit = Rc::new(emit);

        let palette = look::data_palette(cx);
        let extra = self.people.len().saturating_sub(4);
        let face = |words: String, tint: Hsla, ix: usize| {
            let surface = fill.blend(tint.opacity(0.2));
            div()
                .size(px(26.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full_style(cx)
                .border_2()
                .border_color(fill)
                .bg(surface)
                .text_color(crate::common::readable(tint, surface, cx))
                .when(ix > 0, |this| this.ml(px(-7.)))
                .text_label_small()
                .child(words)
        };
        // One letter each: two do not fit where faces overlap.
        let faces = {
            let emit = emit.clone();
            let people = self.people.clone();
            Button::new(ElementId::NamedChild(
                self.id.clone().into(),
                "people".into(),
            ))
            .ghost()
            .xsmall()
            .rounded_full_style(cx)
            .px_0p5()
            .accessibility_label(format!("People: {}", self.people.join(", ")))
            .child(
                h_flex()
                    .flex_none()
                    .children(self.people.iter().take(4).enumerate().map(|(ix, name)| {
                        let letter: String =
                            name.chars().take(1).flat_map(char::to_uppercase).collect();
                        face(letter, palette[ix % palette.len()], ix)
                    }))
                    .when(extra > 0, |this| {
                        this.child(face(format!("+{extra}"), quiet, 4))
                    }),
            )
            .dropdown_menu(move |menu, _, _| {
                people.iter().fold(menu, |menu, name| {
                    let emit = emit.clone();
                    let who = name.clone();
                    menu.item(
                        PopupMenuItem::new(format!("Take {name} off"))
                            .icon(IconName::Close)
                            .on_click(move |_, window, cx| {
                                emit(ProjectEdit::RemovePerson(who.clone()), window, cx)
                            }),
                    )
                })
            })
        };
        // How far along it is, with what is left in the middle.
        let left = total - done;
        let ring = div()
            .relative()
            .flex_none()
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .text_label_small()
            .font_semibold()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        if total > 1 {
                            paint_segments(
                                bounds,
                                (total, done),
                                2.5,
                                ink.opacity(0.1),
                                progress,
                                window,
                            );
                        } else {
                            paint_progress_ring(
                                bounds,
                                share,
                                2.5,
                                ink.opacity(0.1),
                                progress,
                                window,
                            );
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .map(|this| {
                if total > 0 && left == 0 {
                    this.child(Icon::new(IconName::Check).xsmall().text_color(progress))
                } else {
                    this.child(left.to_string())
                }
            });

        let status_chip = {
            let emit = emit.clone();
            let current = self.status;
            Button::new(ElementId::NamedChild(
                self.id.clone().into(),
                "status".into(),
            ))
            .ghost()
            .xsmall()
            .h(px(20.))
            .px_1p5()
            .rounded(corner::sm(cx))
            .bg(tint)
            .text_color(tone_color)
            .accessibility_label(format!("Status: {}", self.status.word()))
            .child(
                h_flex()
                    .gap_1()
                    .text_caption()
                    .font_medium()
                    .text_color(tone_color)
                    .child(div().size(px(6.)).rounded_full_style(cx).bg(tone_color))
                    .child(self.status.word()),
            )
            .dropdown_menu(move |menu, _, _| {
                ProjectStatus::ALL.iter().fold(menu, |menu, status| {
                    let emit = emit.clone();
                    let status = *status;
                    menu.item(
                        PopupMenuItem::new(status.word())
                            .checked(status == current)
                            .on_click(move |_, window, cx| {
                                emit(ProjectEdit::Status(status), window, cx)
                            }),
                    )
                })
            })
        };

        let head = {
            let emit = emit.clone();
            h_flex()
                .gap_3()
                .px_3()
                .py_3()
                .child(
                    h_flex()
                        .id(ElementId::NamedChild(self.id.clone().into(), "head".into()))
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .p_1()
                        .rounded(corner::md(cx))
                        .cursor_pointer()
                        .press_tint(cx)
                        .key_stop_inside(cx)
                        .role(Role::Button)
                        .aria_label(format!(
                            "{}, {}, {done} of {total} subtasks done",
                            self.name,
                            self.status.word()
                        ))
                        .aria_expanded(self.open)
                        .on_click(move |_, window, cx| emit(ProjectEdit::Toggle, window, cx))
                        .child(ring)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_body_large()
                                .font_medium()
                                .truncate()
                                .child(self.name.clone()),
                        ),
                )
                .child(faces)
        };
        let meta = h_flex()
            .gap_2()
            .pl(px(58.))
            .mt(px(-14.))
            .pb_3()
            .text_body()
            .text_color(quiet)
            .child(status_chip)
            .when(!self.due.is_empty(), |this| {
                this.child(format!("Due {}", self.due))
            });

        let body = self.open.then(|| {
            let tasks: Vec<_> = self
                .subtasks
                .iter()
                .map(|task| {
                    let emit = emit.clone();
                    let id = task.id.clone();
                    let done = task.done;
                    h_flex()
                        .id(ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("task-{}", task.id).into(),
                        ))
                        .gap_2p5()
                        .h(px(32.))
                        .px_1()
                        .cursor_pointer()
                        .rounded(corner::md(cx))
                        .press_tint(cx)
                        .key_stop(cx)
                        .role(Role::CheckBox)
                        .aria_label(format!(
                            "{}, {}",
                            task.label,
                            if done { "done" } else { "open" }
                        ))
                        .aria_selected(done)
                        .on_click(move |_, window, cx| {
                            emit(ProjectEdit::Subtask(id.clone(), !done), window, cx)
                        })
                        .child(
                            div()
                                .size(px(15.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full_style(cx)
                                .border_1()
                                .border_color(if done { progress } else { ink.opacity(0.3) })
                                .when(done, |this| this.bg(progress))
                                .when(done, |this| {
                                    this.child(
                                        Icon::new(IconName::Check)
                                            .with_size(px(10.))
                                            .text_color(fill),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_body_large()
                                .when(done, |this| this.text_color(quiet))
                                .child(task.label.clone()),
                        )
                })
                .collect();
            let open_button = {
                let emit = emit.clone();
                Button::new(ElementId::NamedChild(self.id.clone().into(), "open".into()))
                    .primary()
                    .small()
                    .child(
                        h_flex()
                            .gap_1()
                            .child("Open")
                            .child(Icon::new(IconName::ArrowRight).xsmall()),
                    )
                    .accessibility_label(format!("Open {}", self.name))
                    .on_click(move |_, window, cx| emit(ProjectEdit::Open, window, cx))
            };
            v_flex()
                .child(
                    v_flex()
                        .mx_3()
                        .py_2()
                        .border_t_1()
                        .border_color(line)
                        .children(tasks),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .pl_3()
                        .pr_2()
                        .py_2()
                        .border_t_1()
                        .border_color(line)
                        .child(div().text_body().text_color(quiet).child(if left == 0 {
                            "All done".to_string()
                        } else {
                            format!("{left} left")
                        }))
                        .child(open_button),
                )
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(340.))
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(head)
            .child(meta)
            .children(body)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_and_status_words() {
        assert_eq!(initials("Maya Okafor"), "MO");
        assert_eq!(ProjectStatus::AtRisk.word(), "At risk");
        assert_eq!(ProjectStatus::ALL.len(), 4);
    }
}
