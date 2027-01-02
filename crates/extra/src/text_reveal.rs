// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text reveal: text that arrives word by word or letter by letter, each
//! piece fading in as it rises a little, one after another.

use std::time::Duration;

use isonomic_ui::base::animation::cubic_bezier;
use isonomic_ui::component::{StyledExt as _, h_flex};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Refineable as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, px,
};

/// How the text is cut into pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealBy {
    /// One word at a time.
    #[default]
    Word,
    /// One letter at a time.
    Char,
}

/// Text that arrives one piece at a time.
#[derive(IntoElement)]
pub struct TextReveal {
    id: ElementId,
    text: SharedString,
    by: RevealBy,
    stagger: Duration,
    delay: Duration,
    duration: Duration,
    style: StyleRefinement,
}

impl TextReveal {
    /// Reveal `text`; the id keeps the reveal from replaying on every
    /// frame. Give it a new id to play it again.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            by: RevealBy::Word,
            stagger: Duration::from_millis(40),
            delay: Duration::ZERO,
            duration: Duration::from_millis(700),
            style: StyleRefinement::default(),
        }
    }

    /// Word by word (the default) or letter by letter.
    pub fn by(mut self, by: RevealBy) -> Self {
        self.by = by;
        self
    }

    /// Time between two pieces; 40ms by default.
    pub fn stagger(mut self, stagger: Duration) -> Self {
        self.stagger = stagger;
        self
    }

    /// Wait before the first piece; none by default.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Time each piece takes to arrive; 700ms by default.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration.max(Duration::from_millis(1));
        self
    }
}

impl Styled for TextReveal {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Words, each split into the pieces that arrive on their own. Words never
/// split across lines, so letters stay grouped inside their word.
pub fn pieces(text: &str, by: RevealBy) -> Vec<Vec<String>> {
    text.split_whitespace()
        .map(|word| match by {
            RevealBy::Word => vec![word.to_string()],
            RevealBy::Char => word.chars().map(String::from).collect(),
        })
        .collect()
}

/// How far piece `n` has arrived (0..1) after `elapsed`.
pub fn arrived(
    n: usize,
    elapsed: Duration,
    delay: Duration,
    stagger: Duration,
    duration: Duration,
) -> f32 {
    let start = delay + stagger * n as u32;
    let t = elapsed.saturating_sub(start).as_secs_f32() / duration.as_secs_f32();
    let t = t.clamp(0., 1.);
    cubic_bezier(0.2, 0.7, 0.2, 1.)(t)
}

impl RenderOnce for TextReveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let started = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "started".into()),
            cx,
            |_, _| Some(now),
        );
        // Once the text has been shown in full, only a new ID can replay it.
        if cx.reduce_motion() && started.read(cx).is_some() {
            started.update(cx, |start, _| *start = None);
        }
        let elapsed = started
            .read(cx)
            .map_or(Duration::MAX, |start| now.saturating_duration_since(start));
        let words = pieces(&self.text, self.by);
        let total: usize = words.iter().map(Vec::len).sum();
        let last = arrived(
            total.saturating_sub(1),
            elapsed,
            self.delay,
            self.stagger,
            self.duration,
        );
        if last < 1. {
            window.request_animation_frame();
        }

        // Match both the rise and the space between words to the face
        // that paints the pieces, including a caller's text refinements.
        let mut style = window.text_style();
        style.refine(&self.style.text);
        let font = style.font_size.to_pixels(window.rem_size());
        let text = window.text_system();
        let space = text
            .advance(text.resolve_font(&style.to_run(1).font), font, ' ')
            .map(|advance| advance.width)
            .unwrap_or(font * 0.25);
        let rise = font.as_f32() * 0.35;
        let mut n = 0;
        let words = words.into_iter().map(|word| {
            let mut letters = Vec::with_capacity(word.len());
            for piece in word {
                let p = arrived(n, elapsed, self.delay, self.stagger, self.duration);
                n += 1;
                letters.push(
                    div()
                        .relative()
                        .top(px(rise * (1. - p)))
                        .opacity(p)
                        .child(piece),
                );
            }
            h_flex().children(letters)
        });

        h_flex()
            .id(self.id)
            .role(Role::Label)
            .aria_label(self.text.clone())
            .flex_wrap()
            .items_baseline()
            .gap_x(space)
            .children(words)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn restoring_motion_only_replays_text_with_a_new_id(cx: &mut isonomic_ui::TestAppContext) {
        struct Headline(usize);

        impl isonomic_ui::Render for Headline {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut isonomic_ui::Context<Self>,
            ) -> impl IntoElement {
                TextReveal::new(("headline", self.0), "Ready now")
            }
        }

        let (page, cx) = cx.add_window_view(|_, _| Headline(0));
        cx.update(|window, cx| {
            assert!(window.simulate_next_frame(cx) > 0);
            for reduced in [true, false] {
                cx.set_reduce_motion(reduced);
                window.refresh();
                window.draw(cx).clear(cx);
                assert_eq!(window.simulate_next_frame(cx), 0);
            }

            page.update(cx, |view, _| view.0 += 1);
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(window.simulate_next_frame(cx) > 0);
        });
    }

    #[test]
    fn words_keep_their_letters_together() {
        assert_eq!(
            pieces("Words that  arrive", RevealBy::Word),
            vec![vec!["Words"], vec!["that"], vec!["arrive"]]
        );
        let letters = pieces("Hi you", RevealBy::Char);
        assert_eq!(letters, vec![vec!["H", "i"], vec!["y", "o", "u"]]);
    }

    #[test]
    fn pieces_arrive_in_turn() {
        let ms = Duration::from_millis;
        assert_eq!(arrived(0, ms(0), ms(0), ms(40), ms(700)), 0.);
        assert_eq!(arrived(0, ms(700), ms(0), ms(40), ms(700)), 1.);
        let halfway = arrived(0, ms(350), ms(0), ms(40), ms(700));
        assert!((halfway - 0.92958).abs() < 0.0001);
        assert_eq!(arrived(1, ms(590), ms(200), ms(40), ms(700)), halfway);
        assert!(
            arrived(1, ms(100), ms(0), ms(40), ms(700))
                < arrived(0, ms(100), ms(0), ms(40), ms(700))
        );
        assert_eq!(arrived(2, ms(80), ms(0), ms(40), ms(700)), 0.);
        assert_eq!(arrived(0, ms(100), ms(200), ms(40), ms(700)), 0.);
    }
}
