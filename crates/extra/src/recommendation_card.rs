// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recommendation card: one suggested option with the reason for it, how sure
//! the suggestion is, alternatives to switch to, and accept with undo.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{self, TestSupportExt as _};
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use isonomic_ui::{
    App, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, accesskit::Toggled, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{pending_line, resting_shadow};

/// How sure a suggestion is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Confidence {
    /// Nothing to go on.
    #[default]
    Unknown,
    /// A weak hint.
    Low,
    /// A reasonable basis.
    Medium,
    /// Strong evidence.
    High,
}

impl Confidence {
    /// How many of the three bars are lit.
    fn level(self) -> usize {
        match self {
            Confidence::Unknown => 0,
            Confidence::Low => 1,
            Confidence::Medium => 2,
            Confidence::High => 3,
        }
    }

    /// The confidence in words, shown next to the bars.
    fn label(self) -> &'static str {
        match self {
            Confidence::Unknown => "Unknown confidence",
            Confidence::Low => "Low confidence",
            Confidence::Medium => "Medium confidence",
            Confidence::High => "High confidence",
        }
    }
}

/// One option the card can suggest.
#[derive(Debug, Clone)]
pub struct RecommendationOption {
    id: SharedString,
    label: SharedString,
    reason: SharedString,
    points: Vec<SharedString>,
    confidence: Confidence,
}

impl RecommendationOption {
    /// Create an option. The label is its short name, used in the accept button.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            reason: SharedString::default(),
            points: Vec::new(),
            confidence: Confidence::Unknown,
        }
    }

    /// One sentence on why this option fits.
    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = reason.into();
        self
    }

    /// Add a short supporting point below this option's reason, up to four.
    pub fn point(mut self, text: impl Into<SharedString>) -> Self {
        if self.points.len() < 4 {
            self.points.push(text.into());
        }
        self
    }

    /// How sure the suggestion is.
    pub fn confidence(mut self, confidence: Confidence) -> Self {
        self.confidence = confidence;
        self
    }
}

type OptionHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A card that recommends the first option and offers the rest as alternatives.
#[derive(IntoElement)]
pub struct RecommendationCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    icon: Option<Icon>,
    options: Vec<RecommendationOption>,
    default_open: bool,
    inline_options: bool,
    accepted: Option<SharedString>,
    read_only: bool,
    accept_label: Option<SharedString>,
    on_accept: Option<OptionHandler>,
    on_undo: Option<OptionHandler>,
    writing: bool,
}

impl RecommendationCard {
    /// Draw the card while its input is still arriving: the title, label
    /// and reason not known yet (empty) are bars of their lines' height, so
    /// the card already has the size its text will give it. Nothing can be
    /// accepted until it is written. A long option label can still wrap the
    /// footer onto a second row once it lands.
    pub fn writing(mut self, writing: bool) -> Self {
        self.writing = writing;
        self
    }

    /// Create a card titled "Recommendation" with no options. A card without
    /// options renders nothing.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Recommendation".into(),
            icon: None,
            options: Vec::new(),
            default_open: true,
            inline_options: true,
            accepted: None,
            read_only: false,
            accept_label: None,
            on_accept: None,
            on_undo: None,
            writing: false,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Replace the mark in front of the heading.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Add an option. The first one added is the recommendation.
    pub fn option(mut self, option: RecommendationOption) -> Self {
        self.options.push(option);
        self
    }

    /// Whether the reason is visible to begin with. On by default.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Choose whether the expanded card also lists options already in
    /// the Alternatives menu. Enabled by default.
    pub fn inline_options(mut self, visible: bool) -> Self {
        self.inline_options = visible;
        self
    }

    /// Show a recorded choice with no way to change it. An unknown id
    /// shows the recommendation read-only without claiming it was accepted.
    pub fn accepted(mut self, id: impl Into<SharedString>) -> Self {
        self.accepted = Some(id.into());
        self
    }

    /// Show only the recommendation and its details, without a decision.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Replace the action's default words, such as "Accept CSV".
    pub fn accept_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accept_label = Some(label.into());
        self
    }

    /// Run when an option is accepted, with its id.
    pub fn on_accept(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_accept = Some(Rc::new(handler));
        self
    }

    /// Run when an accept is undone, with the option's id.
    pub fn on_undo(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }
}

impl Styled for RecommendationCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct CardState {
    /// Position of the option on show. By position, so equal ids stay apart.
    chosen: usize,
    accepted: Option<usize>,
    open: bool,
}

/// Lowercase a label for use mid-sentence, keeping acronyms: "Full refresh"
/// becomes "full refresh" while "CSV export" stays as it is.
fn lower_first(label: &str) -> String {
    let mut chars = label.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && second.is_lowercase() => {
            first.to_lowercase().chain([second]).chain(chars).collect()
        }
        _ => label.to_string(),
    }
}

/// Three bars of rising height, lit up to `level`.
fn bars(level: usize, lit: Hsla, unlit: Hsla) -> impl IntoElement {
    h_flex()
        .flex_none()
        .items_end()
        .gap(px(2.))
        .h(px(10.))
        .children((1..=3).map(move |bar| {
            div()
                .w(px(3.))
                .h(px(1. + 3. * bar as f32))
                .rounded(px(1.))
                .bg(if level >= bar { lit } else { unlit })
        }))
}

impl RenderOnce for RecommendationCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let pill = theme.muted;
        let accent = theme.info;
        let success = theme.success;
        let inset = px(6.);
        let radius = corner::panel(cx);

        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CardState {
            chosen: 0,
            accepted: None,
            open: default_open,
        });
        let (chosen, accepted, open) = {
            let state = state.read(cx);
            (state.chosen, state.accepted, state.open)
        };
        let root = v_flex().id(self.id.clone()).w_full().max_w(px(440.));
        let frozen = self.read_only || self.accepted.is_some();
        let recorded = self
            .accepted
            .as_ref()
            .and_then(|id| self.options.iter().position(|option| &option.id == id));
        let at = if frozen {
            recorded.unwrap_or_default()
        } else if chosen < self.options.len() {
            chosen
        } else {
            0
        };
        let Some(current) = self.options.get(at).cloned() else {
            return root.refine_style(&self.style);
        };
        let writing = self.writing;
        let done = recorded.is_some() || (!frozen && accepted == Some(at) && !writing);
        let shows_choices = self.options.len() > 1 && !done && !frozen;

        let head_id = ElementId::NamedChild(self.id.clone().into(), "head".into());
        let head_focus = window
            .use_keyed_state((head_id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let head_focused = head_focus.is_focused(window);
        let head_name = if at == 0 {
            self.title.to_string()
        } else {
            format!("{}, Alternative", self.title)
        };
        let head = base::Button::new(head_id)
            .accessibility_label(head_name)
            .aria_expanded(open)
            .track_focus(&head_focus)
            .on_click({
                let state = state.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.open = !state.open;
                        cx.notify();
                    })
                }
            })
            .justify_start()
            .gap_2p5()
            .w_full()
            .h(px(40.))
            .rounded(corner::xl(cx))
            .px_2p5()
            .text_title()
            .line_height(relative(1.4))
            .cursor_pointer()
            .press_tint(cx)
            .when(head_focused, |this| this.focus_ring_style(window, cx))
            .child(
                self.icon
                    .unwrap_or_else(|| Icon::new(CatalogIcon::Sparkles))
                    .with_size(px(16.))
                    .flex_none()
                    .text_color(accent),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_medium()
                    .child(pending_line(self.title, writing, 0.4)),
            )
            .when(at != 0, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1p5()
                        .rounded(corner::sm(cx))
                        .bg(pill)
                        .text_color(crate::common::readable(
                            quiet,
                            crate::common::held_surface(fill, fill, cx).blend(pill),
                            cx,
                        ))
                        .text_caption()
                        .child("Alternative"),
                )
            })
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .with_size(px(16.))
                .flex_none()
                .text_color(quiet),
            );

        let alternatives = shows_choices.then(|| {
            let button = Button::new((self.id.clone(), "alternatives"))
                .outline()
                .large()
                .rounded(corner::container(cx))
                .label("Alternatives");
            if writing {
                return button.disabled(true).into_any_element();
            }
            let labels: Vec<SharedString> = self
                .options
                .iter()
                .enumerate()
                .map(|(ix, option)| match ix {
                    0 => format!("{} (recommended)", option.label).into(),
                    _ => option.label.clone(),
                })
                .collect();
            let state = state.clone();
            button
                .dropdown_menu(move |mut menu, _, _| {
                    for (ix, label) in labels.iter().enumerate() {
                        let state = state.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label.clone())
                                .checked(ix == at)
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |state, cx| {
                                        state.chosen = ix;
                                        state.open = true;
                                        cx.notify();
                                    })
                                }),
                        );
                    }
                    menu
                })
                .into_any_element()
        });

        let id = current.id.clone();
        let decide = |accept: bool, handler: Option<OptionHandler>| {
            let state = state.clone();
            let id = id.clone();
            move |_: &isonomic_ui::ClickEvent, window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.accepted = accept.then_some(at);
                    cx.notify();
                });
                if let Some(handler) = &handler {
                    handler(&id, window, cx);
                }
            }
        };
        // Accept and Undo replace one another. Keep keyboard focus on the
        // decision without moving focus on a pointer click elsewhere.
        let decision_focus = window
            .use_keyed_state((self.id.clone(), "decision-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let actions = if done {
            h_flex()
                .gap_2()
                .min_w_0()
                .child(
                    h_flex()
                        .id((self.id.clone(), "accepted"))
                        .test_support()
                        .role(Role::Status)
                        .aria_label(format!("{} accepted", current.label))
                        .gap_1p5()
                        .min_w_0()
                        .text_color(success)
                        .child(Icon::new(IconName::Check).small().flex_none())
                        .child(
                            div()
                                .truncate()
                                .child(format!("{} accepted", current.label)),
                        ),
                )
                .when(!frozen, |this| {
                    this.child(
                        Button::new((self.id.clone(), "undo"))
                            .track_focus(&decision_focus)
                            .outline()
                            .icon(IconName::Undo)
                            .label("Undo")
                            .on_click(decide(false, self.on_undo)),
                    )
                })
        } else if frozen {
            h_flex()
                .min_w_0()
                .child(div().truncate().child(current.label.clone()))
        } else {
            h_flex()
                .gap_1p5()
                .min_w_0()
                .max_w_full()
                .flex_wrap()
                .children(alternatives)
                .child(
                    Button::new((self.id.clone(), "accept"))
                        .track_focus(&decision_focus)
                        .primary()
                        .large()
                        .rounded(corner::container(cx))
                        .label(self.accept_label.unwrap_or_else(|| {
                            format!("Accept {}", lower_first(&current.label)).into()
                        }))
                        .disabled(writing)
                        .when(!writing, |this| this.on_click(decide(true, self.on_accept))),
                )
        };

        // Every option, the recommended one first, each a choice of its own
        // with a Tab stop; picking one shows its reason and what Accept takes.
        // While writing the rows are drawn at their final size but take no
        // input.
        let option_focus: Vec<FocusHandle> = if self.inline_options && shows_choices {
            (0..self.options.len())
                .map(|ix| {
                    let option_id = ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("option-{ix}").into(),
                    );
                    window
                        .use_keyed_state((option_id, "focus"), cx, |_, cx| {
                            cx.focus_handle().tab_stop(true)
                        })
                        .read(cx)
                        .clone()
                })
                .collect()
        } else {
            Vec::new()
        };
        let choices = (self.inline_options && shows_choices).then(|| {
            let picked_fill = isonomic_ui::component::look::ink::wash_strong(cx);
            let row_radius = cx.theme().radius;
            v_flex()
                .id((self.id.clone(), "options"))
                .role(Role::RadioGroup)
                .aria_label("Options")
                .gap_0p5()
                .px_2()
                .pb_2()
                .children(self.options.iter().enumerate().map(|(ix, option)| {
                    let option_id = ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("option-{ix}").into(),
                    );
                    let focus = option_focus[ix].clone();
                    let focused = focus.is_focused(window);
                    let picked = ix == at;
                    let state = state.clone();
                    let words = match ix {
                        0 => format!(
                            "{} (recommended), {}",
                            option.label,
                            option.confidence.label()
                        ),
                        _ => format!("{}, {}", option.label, option.confidence.label()),
                    };
                    base::Button::new(option_id)
                        .role(Role::RadioButton)
                        .accessibility_label(words)
                        .track_focus(&focus)
                        .disabled(writing)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |state, cx| {
                                state.chosen = ix;
                                cx.notify();
                            })
                        })
                        .aria_toggled(if picked {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .justify_start()
                        .gap_2()
                        .w_full()
                        .h(px(32.))
                        .px_2()
                        .rounded(row_radius)
                        .when(!writing, |this| this.cursor_pointer())
                        .map(|this| {
                            if writing {
                                this.when(picked, |this| this.bg(picked_fill))
                            } else if picked {
                                this.bg(picked_fill).press_tint_on(picked_fill, cx)
                            } else {
                                this.press_tint(cx)
                            }
                        })
                        .when(focused, |this| this.focus_ring_style(window, cx))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(14.))
                                .rounded_full_style(cx)
                                .border_1()
                                .border_color(if picked { accent } else { line })
                                .when(picked, |this| {
                                    this.child(div().size(px(6.)).rounded_full_style(cx).bg(accent))
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(ink)
                                .child(pending_line(option.label.clone(), writing, 0.5)),
                        )
                        .when(ix == 0, |this| {
                            let row = if picked {
                                crate::common::held_surface(fill, picked_fill, cx)
                            } else {
                                crate::common::held_surface(fill, fill, cx)
                            };
                            this.child(
                                div()
                                    .flex_none()
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .bg(pill)
                                    .text_color(crate::common::readable(quiet, row.blend(pill), cx))
                                    .text_caption()
                                    .child("Recommended"),
                            )
                        })
                        .child(bars(option.confidence.level(), quiet, line))
                }))
        });

        let level = current.confidence.level();
        // Escape folds an open reason away, the way the heading does; with
        // the reason already folded it passes on to whatever holds the card.
        let has_reason = writing || !current.reason.is_empty() || !current.points.is_empty();
        let escape = {
            let state = state.clone();
            move |event: &isonomic_ui::KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.key != "escape" || !has_reason || !state.read(cx).open {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.open = false;
                    cx.notify();
                });
                // The options fold away with the reason; focus on one of them
                // goes to the heading that opens them again.
                if option_focus.iter().any(|focus| focus.is_focused(window)) {
                    window.focus(&head_focus, cx);
                }
                cx.stop_propagation();
            }
        };
        // Keep the heading and details on a shared inset surface. The
        // action row wraps independently so the heading retains its width.
        root.on_key_down(escape)
            .rounded(corner::outer(radius, inset))
            .bg(pill)
            .p(inset)
            .text_color(ink)
            .text_body()
            .line_height(relative(1.5))
            .child(
                v_flex()
                    .w_full()
                    .rounded(radius)
                    .bg(fill)
                    .border_1()
                    .border_color(line)
                    .px_2()
                    .pt_1p5()
                    .pb_2()
                    .shadow(resting_shadow(cx))
                    .child(head)
                    .when(open && has_reason, |this| {
                        this.child(
                            v_flex()
                                .gap_1()
                                .overflow_hidden()
                                .px_2p5()
                                .pb_1p5()
                                .text_message()
                                .text_color(quiet)
                                .when(writing || !current.reason.is_empty(), |this| {
                                    this.child(pending_line(current.reason.clone(), writing, 0.8))
                                })
                                .children(current.points.iter().map(|point| {
                                    h_flex().gap_2().child("•").child(
                                        div().flex_1().min_w_0().truncate().child(pending_line(
                                            point.clone(),
                                            writing,
                                            0.7,
                                        )),
                                    )
                                })),
                        )
                    })
                    .when(open, |this| this.children(choices)),
            )
            .child(
                h_flex()
                    .overflow_hidden()
                    .flex_wrap()
                    // Keep a wrapped action row against the trailing edge.
                    .justify_end()
                    .min_h(px(50.))
                    .gap_1p5()
                    .px_2()
                    .py_2()
                    .child(
                        // Let the confidence label use the space left by the buttons.
                        // Wrap the actions only when the indicator would be squeezed out.
                        h_flex()
                            .flex_1()
                            .min_w(px(96.))
                            .pl_2()
                            .text_body_compact()
                            .gap_2()
                            .text_color(quiet)
                            .child(bars(level, quiet, line))
                            .child(div().min_w_0().truncate().child(current.confidence.label())),
                    )
                    .child(actions),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn history_matches_by_id_and_removes_all_decision_controls(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            AppContext as _, Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Cards;
        impl Render for Cards {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let card = |id: &'static str| {
                    RecommendationCard::new(id)
                        .option(RecommendationOption::new("a", "Text"))
                        .option(
                            RecommendationOption::new("b", "CSV")
                                .reason("Works offline")
                                .point("No signup")
                                .point("Small")
                                .point("Fast")
                                .point("Portable")
                                .point("Fifth point"),
                        )
                        .on_accept(|_, _, _| panic!("accepted history"))
                        .on_undo(|_, _, _| panic!("undid history"))
                };
                v_flex()
                    .child(card("recorded").accepted("b"))
                    .child(card("unanswered").read_only(true))
                    .child(card("missing").accepted("unknown"))
                    .child(
                        RecommendationCard::new("live")
                            .option(RecommendationOption::new("a", "Text"))
                            .accept_label("Use format"),
                    )
            }
        }

        cx.update(isonomic_ui::init);
        let (window, _) = cx.update(|cx| {
            isonomic_ui::open_window(Default::default(), cx, |_, cx| cx.new(|_| Cards)).unwrap()
        });
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find_by_label("CSV accepted").role(),
                Some(Role::Status)
            );
            assert_eq!(
                window.find_by_label("Use format").role(),
                Some(Role::Button)
            );
            for word in [
                "Undo",
                "Alternatives",
                "Accept text",
                "Accept CSV",
                "Text accepted",
            ] {
                assert!(window.try_find_by_label(word).is_none(), "{word}");
            }
        })
        .unwrap();
    }

    #[isonomic_ui::test]
    fn accepting_and_undoing_keep_the_keyboard_at_the_decision(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::{
            AppContext as _, Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Card;
        impl Render for Card {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                RecommendationCard::new("format")
                    .option(RecommendationOption::new("csv", "CSV"))
                    .accept_label("Use format")
            }
        }
        cx.update(isonomic_ui::init);
        let (window, _) = cx.update(|cx| {
            isonomic_ui::open_window(Default::default(), cx, |_, cx| cx.new(|_| Card)).unwrap()
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.focus_next(cx);
            window.press("tab", cx);
            assert_eq!(window.find_by_label("Use format").focused(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find_by_label("Undo").focused(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find_by_label("Use format").focused(), Some(true));
        })
        .unwrap();
    }

    #[test]
    fn each_option_keeps_only_its_first_four_points() {
        let option = RecommendationOption::new("a", "Text")
            .point("One")
            .point("Two")
            .point("Three")
            .point("Four")
            .point("Five");
        assert_eq!(option.points.len(), 4);
        assert_eq!(option.points[3].as_ref(), "Four");
    }

    #[test]
    fn labels_are_lowercased_mid_sentence() {
        assert_eq!(lower_first("Full refresh"), "full refresh");
        assert_eq!(lower_first("Incremental"), "incremental");
    }

    #[test]
    fn acronyms_keep_their_capitals() {
        assert_eq!(lower_first("CSV export"), "CSV export");
        assert_eq!(lower_first("S3 sync"), "S3 sync");
        assert_eq!(lower_first("A"), "A");
        assert_eq!(lower_first(""), "");
    }

    #[test]
    fn confidence_lights_one_bar_per_step() {
        let levels = [
            Confidence::Unknown,
            Confidence::Low,
            Confidence::Medium,
            Confidence::High,
        ]
        .map(Confidence::level);
        assert_eq!(levels, [0, 1, 2, 3]);
        assert_eq!(Confidence::High.label(), "High confidence");
    }
}
