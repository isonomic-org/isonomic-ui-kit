// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Catch-up summary: what happened while you were away, as a card that folds to a divider.
//!
//! Open, the card counts what finished, what needs you and what failed, and
//! lists the moments worth knowing, each with a way to jump to it. Folded,
//! it becomes a thin divider in the conversation that still says how long
//! you were away and how much needs you. Folding and every jump go to the owner.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, resting_shadow};

/// What kind of moment an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatchUpKind {
    /// Something finished.
    Done,
    /// Something waits on you.
    NeedsYou,
    /// Something went wrong.
    Failed,
    /// Worth knowing, nothing to do.
    Note,
}

impl CatchUpKind {
    fn tone(self) -> Tone {
        match self {
            Self::Done => Tone::Info,
            Self::NeedsYou => Tone::Warning,
            Self::Failed => Tone::Danger,
            Self::Note => Tone::Neutral,
        }
    }

    /// Color of the kind's mark, its dot and icon: the bright signal hues,
    /// since a mark carries no text that needs the darker readable tones.
    fn mark(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Self::NeedsYou => theme.yellow,
            Self::Failed => theme.red,
            _ => self.tone().color(cx),
        }
    }

    fn icon(self) -> CatalogIcon {
        match self {
            Self::Done => CatalogIcon::CheckmarkFilled,
            Self::NeedsYou => CatalogIcon::RadioButtonChecked,
            Self::Failed => CatalogIcon::WarningFilled,
            Self::Note => CatalogIcon::InformationFilled,
        }
    }
}

/// One moment worth knowing.
#[derive(Debug, Clone, PartialEq)]
pub struct CatchUpItem {
    /// Identifies it.
    pub id: SharedString,
    /// What kind of moment.
    pub kind: CatchUpKind,
    /// What happened, in a sentence.
    pub text: SharedString,
    /// When, as written.
    pub when: SharedString,
    /// The jump button's label, if it has one.
    pub action: Option<SharedString>,
}

impl CatchUpItem {
    /// Create an item.
    pub fn new(
        id: impl Into<SharedString>,
        kind: CatchUpKind,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            text: text.into(),
            when: SharedString::default(),
            action: None,
        }
    }

    /// Say when it happened.
    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = when.into();
        self
    }

    /// Give it a jump button.
    pub fn action(mut self, label: impl Into<SharedString>) -> Self {
        self.action = Some(label.into());
        self
    }
}

/// How many items are of a kind.
pub fn count_kind(items: &[CatchUpItem], kind: CatchUpKind) -> usize {
    items.iter().filter(|i| i.kind == kind).count()
}

/// Items in reading order: what needs you first, then failures, then the rest as given.
pub fn reading_order(items: &[CatchUpItem]) -> Vec<&CatchUpItem> {
    let rank = |kind| match kind {
        CatchUpKind::NeedsYou => 0,
        CatchUpKind::Failed => 1,
        CatchUpKind::Done => 2,
        CatchUpKind::Note => 3,
    };
    let mut items: Vec<_> = items.iter().collect();
    items.sort_by_key(|item| rank(item.kind));
    items
}

/// How many items show before Show more.
const VISIBLE: usize = 5;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type ItemHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A summary of what happened while away.
#[derive(IntoElement)]
pub struct CatchUpSummary {
    id: ElementId,
    style: StyleRefinement,
    away: SharedString,
    summary: SharedString,
    items: Vec<CatchUpItem>,
    /// Quiet lines under items, by item id. Kept here rather than on
    /// [`CatchUpItem`], whose fields are all public, so an item written out
    /// field by field still builds.
    details: Vec<(SharedString, SharedString)>,
    folded: bool,
    on_fold: Option<Handler>,
    on_open: Option<ItemHandler>,
    on_dismiss: Option<Handler>,
}

impl CatchUpSummary {
    /// Create a summary for an absence, such as "3 hours".
    pub fn new(
        id: impl Into<ElementId>,
        away: impl Into<SharedString>,
        items: Vec<CatchUpItem>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            away: away.into(),
            summary: SharedString::default(),
            items,
            details: Vec::new(),
            folded: false,
            on_fold: None,
            on_open: None,
            on_dismiss: None,
        }
    }

    /// A sentence that sums it up.
    pub fn summary(mut self, text: impl Into<SharedString>) -> Self {
        self.summary = text.into();
        self
    }

    /// Add a quiet line under the item with this id, such as what it waits
    /// on or what came of it.
    pub fn detail(mut self, item: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        let (item, text) = (item.into(), text.into());
        match self.details.iter_mut().find(|(id, _)| *id == item) {
            Some((_, slot)) => *slot = text,
            None => self.details.push((item, text)),
        }
        self
    }

    /// Fold the card to a divider.
    pub fn folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    /// Run when the card is folded or unfolded.
    pub fn on_fold(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_fold = Some(Rc::new(handler));
        self
    }

    /// Run when Got it or Escape puts the summary away. Folds it when unset.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Run when an item's jump button is clicked.
    pub fn on_open(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl Styled for CatchUpSummary {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CatchUpSummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let radius_lg = theme.radius_lg;
        let warning = Tone::Warning.color(cx);
        let needs = count_kind(&self.items, CatchUpKind::NeedsYou);
        let failed = count_kind(&self.items, CatchUpKind::Failed);
        let done = count_kind(&self.items, CatchUpKind::Done);
        let on_fold = self.on_fold.clone();
        let toggle = move |_: &isonomic_ui::ClickEvent, window: &mut Window, cx: &mut App| {
            if let Some(on_fold) = &on_fold {
                on_fold(window, cx);
            }
        };

        if self.folded {
            let rule = || div().flex_1().h(px(1.)).bg(line);
            return h_flex()
                .id(self.id.clone())
                .w_full()
                .gap_3()
                .py_1()
                .cursor_pointer()
                .rounded(corner::sm(cx))
                .press_tint(cx)
                .text_caption()
                .text_color(quiet)
                .role(Role::Button)
                .aria_label(format!(
                    "While you were away, {}. {needs} need you. Show summary",
                    self.away
                ))
                .aria_expanded(false)
                .on_click(toggle)
                .child(rule())
                .child(
                    h_flex()
                        .flex_none()
                        .gap_1p5()
                        .child(Icon::new(IconName::Time).xsmall())
                        .child(format!("While you were away \u{b7} {}", self.away))
                        .when(needs > 0, |this| {
                            this.child(
                                div()
                                    .text_color(warning)
                                    .font_medium()
                                    .child(format!("\u{b7} {needs} need you")),
                            )
                        })
                        .child(Icon::new(IconName::ChevronDown).xsmall()),
                )
                .child(rule())
                .refine_style(&self.style)
                .into_any_element();
        }

        // The counts sit at the end of the header, each behind a dot of its tone.
        let count = |count: usize, label: &'static str, kind: CatchUpKind| {
            h_flex()
                .gap_1p5()
                .child(div().size(px(6.)).rounded_full_style(cx).bg(kind.mark(cx)))
                .child(format!("{count} {label}"))
        };
        let dot = || div().text_color(quiet.opacity(0.6)).child("\u{b7}");
        let mut counts = Vec::new();
        for (n, label, kind) in [
            (needs, "need you", CatchUpKind::NeedsYou),
            (failed, "failed", CatchUpKind::Failed),
            (done, "done", CatchUpKind::Done),
        ] {
            if n == 0 {
                continue;
            }
            if !counts.is_empty() {
                counts.push(dot().into_any_element());
            }
            counts.push(count(n, label, kind).into_any_element());
        }

        let more = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "more".into()),
            cx,
            |_, _| false,
        );
        let showing_all = *more.read(cx);
        let ordered = reading_order(&self.items);
        let hidden = if showing_all {
            0
        } else {
            ordered.len().saturating_sub(VISIBLE)
        };
        let shown = ordered.len() - hidden;

        let rows: Vec<_> = ordered
            .into_iter()
            .take(shown)
            .map(|item| {
                let open = self.on_open.clone();
                let id = item.id.clone();
                let note = self
                    .details
                    .iter()
                    .find(|(id, _)| *id == item.id)
                    .map(|(_, text)| text.clone())
                    .unwrap_or_default();
                let detail: SharedString = match (note.is_empty(), item.when.is_empty()) {
                    (false, false) => format!("{note} \u{b7} {}", item.when).into(),
                    (false, true) => note,
                    (true, _) => item.when.clone(),
                };
                h_flex()
                    .items_start()
                    .gap_3()
                    .px_4()
                    .py_1()
                    .child(
                        div().h_5().flex().items_center().flex_none().child(
                            Icon::new(item.kind.icon())
                                .size(px(16.))
                                .text_color(item.kind.mark(cx)),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_body_large().child(item.text.clone()))
                            .when(!detail.is_empty(), |this| {
                                this.child(div().text_body().text_color(quiet).child(detail))
                            }),
                    )
                    .children(item.action.clone().map(|label| {
                        let needs_you = item.kind == CatchUpKind::NeedsYou;
                        Button::new(ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("open-{}", item.id).into(),
                        ))
                        .when(needs_you, |this| this.outline())
                        .when(!needs_you, |this| this.ghost())
                        .label(label.clone())
                        .accessibility_label(format!("{label}: {}", item.text))
                        .on_click(move |_, window, cx| {
                            if let Some(open) = &open {
                                open(&id, window, cx);
                            }
                        })
                    }))
            })
            .collect();

        let on_dismiss = self.on_dismiss.clone().or(self.on_fold.clone());
        let on_escape = on_dismiss.clone();
        let more_state = more;

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(600.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .role(Role::Region)
            .aria_label(format!("While you were away, {}", self.away))
            // Escape puts the summary away, as Got it does.
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(dismiss) = &on_escape
                {
                    cx.stop_propagation();
                    dismiss(window, cx);
                }
            })
            .child(
                h_flex()
                    .id(ElementId::NamedChild(self.id.clone().into(), "head".into()))
                    .gap_2()
                    .px_4()
                    .py_2p5()
                    .rounded_t(radius_lg)
                    .cursor_pointer()
                    .press_tint(cx)
                    .key_stop_inside(cx)
                    .border_b_1()
                    .border_color(line)
                    .role(Role::Button)
                    .aria_label("Fold the summary")
                    .aria_expanded(true)
                    .on_click(toggle)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_body_large()
                                    .font_medium()
                                    .child("While you were away"),
                            )
                            .child(
                                div()
                                    .text_body_large()
                                    .text_color(quiet)
                                    .child(format!("\u{b7} {}", self.away)),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1p5()
                            .text_body()
                            .text_color(quiet)
                            .children(counts),
                    ),
            )
            .when(!self.summary.is_empty(), |this| {
                this.child(
                    div()
                        .px_4()
                        .pt_3()
                        .line_height(relative(1.45))
                        .child(self.summary.clone()),
                )
            })
            .child(v_flex().py_1().children(rows))
            .child(
                h_flex()
                    .px_2()
                    .py_1p5()
                    .border_t_1()
                    .border_color(line)
                    .when(hidden > 0, |this| {
                        this.child(
                            Button::new(ElementId::NamedChild(
                                self.id.clone().into(),
                                "more".into(),
                            ))
                            .ghost()
                            .label(format!("Show {hidden} more"))
                            .dropdown_caret(true)
                            .on_click(move |_, _, cx| {
                                more_state.update(cx, |all, cx| {
                                    *all = true;
                                    cx.notify();
                                })
                            }),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new(ElementId::NamedChild(
                            self.id.clone().into(),
                            "got-it".into(),
                        ))
                        .ghost()
                        .icon(IconName::Check)
                        .label("Got it")
                        .on_click(move |_, window, cx| {
                            if let Some(dismiss) = &on_dismiss {
                                dismiss(window, cx);
                            }
                        }),
                    ),
            )
            .refine_style(&self.style)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_needs_you_comes_first() {
        let items = vec![
            CatchUpItem::new("a", CatchUpKind::Done, "x"),
            CatchUpItem::new("b", CatchUpKind::Failed, "y"),
            CatchUpItem::new("c", CatchUpKind::NeedsYou, "z"),
            CatchUpItem::new("d", CatchUpKind::Done, "w"),
        ];
        let ids: Vec<_> = reading_order(&items)
            .iter()
            .map(|i| i.id.to_string())
            .collect();
        assert_eq!(ids, ["c", "b", "a", "d"]);
        assert_eq!(count_kind(&items, CatchUpKind::Done), 2);
    }
}
