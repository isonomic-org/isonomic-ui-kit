// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live cursors overlay: who else is in a shared document, where their cursors are, what they've selected and what they suggest.
//!
//! The document is laid out word by word. Each collaborator, person or
//! assistant, has a colour: their selection is tinted in it, their cursor
//! is a bar of it with their name on a flag, and their suggestions show the
//! words they'd remove struck through beside the words they'd add. The
//! header shows everyone present, and a list at the side holds every open
//! suggestion with accept and reject buttons.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, PressTintExt as _, Sizable as _,
    StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, BoxShadow, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, pixel_mark, resting_shadow};

/// Someone in the document.
#[derive(Debug, Clone, PartialEq)]
pub struct Collaborator {
    /// Identifies them.
    pub id: SharedString,
    /// Their name.
    pub name: SharedString,
    /// Whether they're an assistant.
    pub agent: bool,
    /// What they are doing, beside their pointer.
    pub doing: Option<SharedString>,
    /// What they have cost so far, as written.
    pub cost: Option<SharedString>,
}

impl Collaborator {
    /// Create a person.
    pub fn person(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            agent: false,
            doing: None,
            cost: None,
        }
    }

    /// Create an assistant.
    pub fn agent(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            agent: true,
            doing: None,
            cost: None,
        }
    }

    /// Say what they are doing.
    pub fn doing(mut self, doing: impl Into<SharedString>) -> Self {
        self.doing = Some(doing.into());
        self
    }

    /// Say what they have cost so far.
    pub fn cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.cost = Some(cost.into());
        self
    }
}

/// Where someone is: after a word, with an optional selection, in a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct Presence {
    /// Who.
    pub who: SharedString,
    /// The paragraph.
    pub paragraph: usize,
    /// The word their cursor sits after.
    pub after_word: usize,
    /// The words they've selected, first to last, if any.
    pub selection: Option<(usize, usize)>,
}

/// A suggested change to some words.
#[derive(Debug, Clone, PartialEq)]
pub struct WordSuggestion {
    /// Identifies it.
    pub id: SharedString,
    /// Who suggests it.
    pub who: SharedString,
    /// The paragraph.
    pub paragraph: usize,
    /// The words it replaces, first to last.
    pub words: (usize, usize),
    /// What it would put there.
    pub replacement: SharedString,
}

/// What a word is covered by.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WordMarks {
    /// The collaborator whose selection covers it.
    pub selected_by: Option<usize>,
    /// The suggestion that would replace it.
    pub suggested: Option<usize>,
    /// Collaborators whose cursor sits right after it.
    pub cursors_after: Vec<usize>,
}

/// Marks for each word of a paragraph.
pub fn word_marks(
    words: usize,
    paragraph: usize,
    people: &[Collaborator],
    presence: &[Presence],
    suggestions: &[WordSuggestion],
) -> Vec<WordMarks> {
    let mut marks = vec![WordMarks::default(); words];
    for p in presence.iter().filter(|p| p.paragraph == paragraph) {
        let Some(who) = people.iter().position(|c| c.id == p.who) else {
            continue;
        };
        if let Some((a, b)) = p.selection {
            for mark in marks
                .iter_mut()
                .take(b.min(words.saturating_sub(1)) + 1)
                .skip(a)
            {
                mark.selected_by = Some(who);
            }
        }
        if let Some(mark) = marks.get_mut(p.after_word.min(words.saturating_sub(1))) {
            mark.cursors_after.push(who);
        }
    }
    for (ix, s) in suggestions
        .iter()
        .enumerate()
        .filter(|(_, s)| s.paragraph == paragraph)
    {
        for mark in marks
            .iter_mut()
            .take(s.words.1.min(words.saturating_sub(1)) + 1)
            .skip(s.words.0)
        {
            mark.suggested = Some(ix);
        }
    }
    marks
}

type SuggestionHandler = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;

/// A shared document with everyone's cursors, selections and suggestions.
#[derive(IntoElement)]
pub struct LiveCursorsOverlay {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    place: Option<SharedString>,
    cost: Option<SharedString>,
    table: Vec<Vec<SharedString>>,
    paragraphs: Vec<SharedString>,
    people: Vec<Collaborator>,
    presence: Vec<Presence>,
    suggestions: Vec<WordSuggestion>,
    on_resolve: Option<SuggestionHandler>,
}

impl LiveCursorsOverlay {
    /// Create an overlay on a document's paragraphs.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        paragraphs: Vec<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            place: None,
            cost: None,
            table: Vec::new(),
            paragraphs,
            people: Vec::new(),
            presence: Vec::new(),
            suggestions: Vec::new(),
            on_resolve: None,
        }
    }

    /// Say where the document is kept, in the bar at the top.
    pub fn place(mut self, place: impl Into<SharedString>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// Say what everyone's work has cost so far, in the bar at the top.
    pub fn cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.cost = Some(cost.into());
        self
    }

    /// Give the document a table, headings first. Tabs then switch between
    /// the text and the table.
    pub fn table(mut self, rows: Vec<Vec<SharedString>>) -> Self {
        self.table = rows;
        self
    }

    /// Set who's here and where they are.
    pub fn people(mut self, people: Vec<Collaborator>, presence: Vec<Presence>) -> Self {
        self.people = people;
        self.presence = presence;
        self
    }

    /// Set the open suggestions.
    pub fn suggestions(mut self, suggestions: Vec<WordSuggestion>) -> Self {
        self.suggestions = suggestions;
        self
    }

    /// Run when a suggestion is accepted (`true`) or rejected.
    pub fn on_resolve(
        mut self,
        handler: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resolve = Some(Rc::new(handler));
        self
    }
}

impl Styled for LiveCursorsOverlay {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for LiveCursorsOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let table_shown = window.use_keyed_state((self.id.clone(), "table"), cx, |_, _| false);
        let on_table = *table_shown.read(cx) && !self.table.is_empty();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let chip = fill.blend(look::ink::wash_strong(cx));
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let palette = look::data_palette(cx);
        let color = |who: usize| palette[who % palette.len()];

        let paragraphs: Vec<AnyElement> = self
            .paragraphs
            .iter()
            .enumerate()
            .map(|(px_ix, text)| {
                let words: Vec<&str> = text.split_whitespace().collect();
                let marks = word_marks(
                    words.len(),
                    px_ix,
                    &self.people,
                    &self.presence,
                    &self.suggestions,
                );
                let mut pieces: Vec<AnyElement> = Vec::new();
                let mut ix = 0;
                while ix < words.len() {
                    if let Some(s) = marks[ix].suggested {
                        let suggestion = &self.suggestions[s];
                        let who = self
                            .people
                            .iter()
                            .position(|c| c.id == suggestion.who)
                            .unwrap_or(0);
                        let end = suggestion.words.1.min(words.len() - 1);
                        let old = words[ix..=end].join(" ");
                        pieces.push(
                            h_flex()
                                .gap_1()
                                .px_0p5()
                                .rounded(px(3.))
                                .bg(color(who).opacity(0.08))
                                .border_b_1()
                                .border_color(color(who))
                                .child(div().line_through().text_color(quiet).child(old))
                                .child(
                                    div()
                                        .text_color(color(who))
                                        .child(suggestion.replacement.clone()),
                                )
                                .into_any_element(),
                        );
                        for after in marks[ix..=end].iter().flat_map(|m| m.cursors_after.iter()) {
                            pieces.push(pointer(*after, &self.people, color(*after), cx));
                        }
                        ix = end + 1;
                        continue;
                    }
                    let mark = &marks[ix];
                    pieces.push(
                        div()
                            .px_px()
                            .rounded(px(2.))
                            .when_some(mark.selected_by, |this, who| {
                                this.bg(color(who).opacity(0.22))
                            })
                            .child(words[ix].to_string())
                            .into_any_element(),
                    );
                    for after in &mark.cursors_after {
                        pieces.push(pointer(*after, &self.people, color(*after), cx));
                    }
                    ix += 1;
                }
                h_flex()
                    .flex_wrap()
                    .items_end()
                    .gap_x(px(4.))
                    .gap_y(px(6.))
                    .line_height(px(22.))
                    .children(pieces)
                    .into_any_element()
            })
            .collect();

        let marks = h_flex()
            .id((self.id.clone(), "people"))
            .role(Role::Group)
            .aria_label(format!("{} here", self.people.len()))
            .children(self.people.iter().enumerate().map(|(ix, person)| {
                let place = self
                    .presence
                    .iter()
                    .find(|p| p.who == person.id)
                    .map(|p| match p.selection {
                        Some((a, b)) => format!(
                            "selecting {} words in paragraph {}",
                            b + 1 - a,
                            p.paragraph + 1
                        ),
                        None => format!("in paragraph {}", p.paragraph + 1),
                    })
                    .unwrap_or_else(|| "away".into());
                div()
                    .id((self.id.clone(), format!("person-{ix}")))
                    .role(Role::Label)
                    .aria_label(format!("{}, {place}", person.name))
                    .size(px(26.))
                    .when(ix > 0, |this| this.ml(px(-6.)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(fill)
                    .bg(fill.blend(color(ix).opacity(0.18)))
                    .child(if person.agent {
                        pixel_mark(
                            ElementId::Name(format!("mark-{ix}").into()),
                            &person.name,
                            color(ix),
                            false,
                            true,
                            2.5,
                        )
                    } else {
                        div()
                            .text_label_small()
                            .text_color(color(ix))
                            .child(
                                person
                                    .name
                                    .chars()
                                    .next()
                                    .map(String::from)
                                    .unwrap_or_default(),
                            )
                            .into_any_element()
                    })
            }));
        let accept_all = {
            let handler = self.on_resolve.clone();
            let ids: Vec<SharedString> = self.suggestions.iter().map(|s| s.id.clone()).collect();
            Button::new((self.id.clone(), "accept-all"))
                .primary()
                .small()
                .label("Accept all")
                .disabled(ids.is_empty())
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &handler {
                        for id in &ids {
                            handler(id, true, window, cx);
                        }
                    }
                })
        };
        let bar = h_flex()
            .gap_2()
            .pl_4()
            .pr_2()
            .h(px(46.))
            .border_b_1()
            .border_color(line)
            .child(Icon::new(IconName::File).small().text_color(quiet))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(quiet)
                    .children(self.place.clone()),
            )
            .child(marks)
            .child(
                div()
                    .flex_none()
                    .text_caption()
                    .text_color(quiet)
                    .child(format!("{} here", self.people.len())),
            )
            .children(
                self.cost
                    .clone()
                    .map(|cost| div().flex_none().text_label_small().child(cost)),
            )
            .child(accept_all);
        let tabs = (!self.table.is_empty()).then(|| {
            h_flex()
                .id((self.id.clone(), "tabs"))
                .role(Role::TabList)
                .aria_label("View")
                .gap_1()
                .pb_2()
                .children([("Doc", false), ("Table", true)].map(|(words, table)| {
                    let on = on_table == table;
                    let shown = table_shown.clone();
                    div()
                        .id((self.id.clone(), words))
                        .role(Role::Tab)
                        .aria_label(words)
                        .aria_selected(on)
                        .px_2p5()
                        .py_1()
                        .rounded(px(7.))
                        .text_label_small()
                        .cursor_pointer()
                        .when(on, |this| this.bg(fill).shadow(look::surface::resting(cx)))
                        .when(!on, |this| this.text_color(quiet))
                        .press_tint_on(fill, cx)
                        .key_stop(cx)
                        .on_click(move |_, _, cx| {
                            shown.update(cx, |shown, cx| {
                                *shown = table;
                                cx.notify();
                            })
                        })
                        .child(words)
                }))
        });
        let table = on_table.then(|| {
            v_flex()
                .rounded(radius)
                .border_1()
                .border_color(line)
                .children(self.table.iter().enumerate().map(|(row, cells)| {
                    h_flex()
                        .when(row > 0, |this| this.border_t_1().border_color(line))
                        .when(row == 0, |this| {
                            this.bg(chip).text_label_small().text_color(quiet)
                        })
                        .children(cells.iter().map(|cell| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .px_3()
                                .py_1p5()
                                .child(cell.clone())
                        }))
                }))
        });

        let suggestion_rows: Vec<_> = self
            .suggestions
            .iter()
            .map(|s| {
                let who = self.people.iter().position(|c| c.id == s.who).unwrap_or(0);
                let name = self
                    .people
                    .get(who)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                let words: Vec<&str> = self
                    .paragraphs
                    .get(s.paragraph)
                    .map(|p| p.split_whitespace().collect())
                    .unwrap_or_default();
                let old = words
                    .get(s.words.0..=s.words.1.min(words.len().saturating_sub(1)))
                    .map(|w| w.join(" "))
                    .unwrap_or_default();
                let (accept, reject) = (self.on_resolve.clone(), self.on_resolve.clone());
                let (a_id, r_id) = (s.id.clone(), s.id.clone());
                v_flex()
                    .gap_1()
                    .p_2()
                    .rounded(radius)
                    .bg(fill)
                    .shadow(look::surface::resting(cx))
                    .text_caption()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(div().size(px(6.)).rounded_full().bg(color(who)))
                            .child(div().font_medium().child(name)),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_1()
                            .child(div().line_through().text_color(quiet).child(old))
                            .child("\u{2192}")
                            .child(div().text_color(ink).child(s.replacement.clone())),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .justify_end()
                            .child(
                                Button::new(ElementId::NamedChild(
                                    self.id.clone().into(),
                                    format!("reject-{}", s.id).into(),
                                ))
                                .xsmall()
                                .ghost()
                                .label("Reject")
                                .on_click(move |_, window, cx| {
                                    if let Some(reject) = &reject {
                                        reject(&r_id, false, window, cx);
                                    }
                                }),
                            )
                            .child(
                                Button::new(ElementId::NamedChild(
                                    self.id.clone().into(),
                                    format!("accept-{}", s.id).into(),
                                ))
                                .xsmall()
                                .primary()
                                .label("Accept")
                                .on_click(move |_, window, cx| {
                                    if let Some(accept) = &accept {
                                        accept(&a_id, true, window, cx);
                                    }
                                }),
                            ),
                    )
            })
            .collect();

        v_flex()
            .id(self.id.clone())
            .w_full()
            .max_w(px(900.))
            .text_color(ink)
            .text_body()
            .children(tabs)
            .child(
                v_flex()
                    .rounded(radius_lg)
                    .bg(fill)
                    .shadow(resting_shadow(cx))
                    .child(bar)
                    .child(
                        h_flex()
                            .items_stretch()
                            .flex_wrap()
                            .child(
                                v_flex()
                                    .flex_grow(3.)
                                    .w(px(420.))
                                    .max_w_full()
                                    // Room under each paragraph for a pointer's words.
                                    .gap(px(34.))
                                    .px_6()
                                    .pt_6()
                                    .pb(px(56.))
                                    .child(
                                        div()
                                            .mb(px(-18.))
                                            .text_heading_small()
                                            .child(self.title.clone()),
                                    )
                                    .map(|this| match table {
                                        Some(table) => this.child(table),
                                        None => this.children(paragraphs),
                                    }),
                            )
                            .when(!self.suggestions.is_empty(), |this| {
                                this.child(
                                    v_flex()
                                        .flex_grow(1.)
                                        .w(px(220.))
                                        .max_w_full()
                                        .gap_3()
                                        .p_4()
                                        .border_l_1()
                                        .border_color(line)
                                        .child(div().text_label_small().text_color(quiet).child(
                                            match self.suggestions.len() {
                                                1 => "1 suggestion".to_string(),
                                                n => format!("{n} suggestions"),
                                            },
                                        ))
                                        .children(suggestion_rows),
                                )
                            }),
                    ),
            )
            .refine_style(&self.style)
    }
}

/// Someone in the text: a caret, and beside it either their name or, for an
/// assistant, a pointer with what it is doing.
fn pointer(who: usize, people: &[Collaborator], color: Hsla, cx: &App) -> AnyElement {
    let Some(person) = people.get(who) else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let (dark, light) = (theme.foreground, theme.background);
    let caret = div().relative().w(px(2.)).h(px(20.)).bg(color);
    if !person.agent {
        return caret
            .child(
                div()
                    .absolute()
                    .bottom(px(18.))
                    .left_0()
                    .px_1()
                    .rounded(px(3.))
                    .bg(color)
                    .text_color(light)
                    .text_label_small()
                    .whitespace_nowrap()
                    .child(person.name.clone()),
            )
            .into_any_element();
    }
    let arrow = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
            let shape = |grow: f32| {
                let mut path = PathBuilder::fill();
                path.move_to(at(1. - grow, 1. - grow));
                path.line_to(at(4.5 - grow * 0.3, 13. + grow * 1.6));
                path.line_to(at(7. + grow * 0.4, 7.5 + grow * 0.6));
                path.line_to(at(12.5 + grow * 1.6, 5. - grow * 0.3));
                path.close();
                path.build().ok()
            };
            if let Some(edge) = shape(1.2) {
                window.paint_path(edge, light);
            }
            if let Some(body) = shape(0.) {
                window.paint_path(body, dark);
            }
        },
    )
    .absolute()
    .size(px(14.));
    caret
        .child(
            div()
                .absolute()
                .top(px(16.))
                .left(px(1.))
                .child(arrow)
                .child(deferred(
                    v_flex()
                        .absolute()
                        .top(px(11.))
                        .left(px(10.))
                        .px_2()
                        .py_1()
                        .rounded(px(7.))
                        .bg(dark)
                        .text_color(light)
                        .shadow(vec![BoxShadow {
                            color: color.opacity(0.35),
                            offset: point(px(0.), px(4.)),
                            blur_radius: px(12.),
                            spread_radius: px(0.),
                            inset: false,
                        }])
                        .whitespace_nowrap()
                        .line_height(px(15.))
                        .child(
                            h_flex()
                                .gap_2()
                                .text_label_small()
                                .line_height(px(15.))
                                .child(person.name.clone())
                                .children(person.cost.clone().map(|cost| {
                                    div()
                                        .px_1()
                                        .rounded(px(3.))
                                        .bg(light.opacity(0.18))
                                        .text_caption()
                                        .line_height(px(14.))
                                        .child(cost)
                                })),
                        )
                        .children(person.doing.clone().map(|doing| {
                            div()
                                .text_caption()
                                .line_height(px(15.))
                                .text_color(light.opacity(0.75))
                                .child(doing)
                        })),
                )),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_cover_selections_suggestions_and_cursors() {
        let people = vec![
            Collaborator::person("m", "Maya"),
            Collaborator::agent("r", "Reconciler"),
        ];
        let presence = vec![
            Presence {
                who: "m".into(),
                paragraph: 0,
                after_word: 3,
                selection: Some((1, 3)),
            },
            Presence {
                who: "r".into(),
                paragraph: 1,
                after_word: 0,
                selection: None,
            },
        ];
        let suggestions = vec![WordSuggestion {
            id: "s".into(),
            who: "r".into(),
            paragraph: 0,
            words: (5, 6),
            replacement: "x".into(),
        }];
        let marks = word_marks(8, 0, &people, &presence, &suggestions);
        assert_eq!(marks[0].selected_by, None);
        assert_eq!(marks[2].selected_by, Some(0));
        assert_eq!(marks[3].cursors_after, [0]);
        assert_eq!(marks[6].suggested, Some(0));
        assert!(marks[4].suggested.is_none());
    }
}
