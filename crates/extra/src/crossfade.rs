// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Crossfade: swaps content in place, the old copy fading out as the new one
//! fades in, while the box glides to the new content's size.
//!
//! The content comes from a builder called with the current key, so the
//! leaving copy can still be drawn while it fades.

use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use isonomic_ui::component::StyledExt as _;
use isonomic_ui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, RenderOnce, SharedString, Size, StyleRefinement, Styled, Window,
    div, prelude::FluentBuilder as _, px,
};

/// Which sides of the box glide to the new content's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Morph {
    /// The height glides; the box keeps its width.
    #[default]
    Height,
    /// Height and width glide; the box is as wide as its content.
    Both,
    /// The box jumps to the new size.
    None,
}

type Builder = Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement>;

/// Content that crossfades when its key changes.
#[derive(IntoElement)]
pub struct Crossfade {
    id: ElementId,
    key: SharedString,
    content: Builder,
    duration: Duration,
    morph: Morph,
    style: StyleRefinement,
}

impl Crossfade {
    /// Show `content` for `key`; changing the key starts the swap.
    pub fn new(
        id: impl Into<ElementId>,
        key: impl Into<SharedString>,
        content: impl Fn(&SharedString, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            content: Rc::new(content),
            duration: Duration::from_millis(420),
            morph: Morph::Height,
            style: StyleRefinement::default(),
        }
    }

    /// Length of the swap and the size glide; 420ms by default.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration.max(Duration::from_millis(1));
        self
    }

    /// Which sides glide; the height by default.
    pub fn morph(mut self, morph: Morph) -> Self {
        self.morph = morph;
        self
    }
}

impl Styled for Crossfade {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct Swap {
    current: SharedString,
    leaving: Option<SharedString>,
    since: Instant,
    sizes: HashMap<SharedString, Size<Pixels>>,
}

/// The swap's eased progress after `elapsed` of `duration`.
pub fn progress(elapsed: Duration, duration: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.);
    // Ease in and out, so the size glide starts and lands softly.
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}

/// The leaving copy fades out over the first part of the swap and the new
/// copy fades in over the rest, overlapping in the middle: (out, in).
pub fn fades(p: f32) -> (f32, f32) {
    let out = 1. - (p / 0.6).clamp(0., 1.);
    let into = ((p - 0.25) / 0.75).clamp(0., 1.);
    (out, into)
}

fn lerp(a: Pixels, b: Pixels, t: f32) -> Pixels {
    a + (b - a) * t
}

impl RenderOnce for Crossfade {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.key.clone();
        let state = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "swap".into()),
            cx,
            |_, cx| Swap {
                current: key.clone(),
                leaving: None,
                since: cx.background_executor().now(),
                sizes: HashMap::new(),
            },
        );
        let still = cx.reduce_motion();
        let now = cx.background_executor().now();
        state.update(cx, |swap, _| {
            if swap.current != key {
                // Only the latest leaving copy and the current one are ever
                // drawn, however fast the key changes.
                swap.leaving = (!still).then(|| swap.current.clone());
                swap.current = key.clone();
                swap.since = now;
            }
            // The preference can change while the same key is fading in.
            if swap.leaving.is_some()
                && (still || now.saturating_duration_since(swap.since) >= self.duration)
            {
                swap.leaving = None;
            }
        });
        let swap = state.read(cx);
        let leaving = swap.leaving.clone();
        let p = progress(now.saturating_duration_since(swap.since), self.duration);
        let from = leaving.as_ref().and_then(|k| swap.sizes.get(k).copied());
        let to = swap.sizes.get(&key).copied();

        let keys: Vec<SharedString> = leaving.iter().cloned().chain([key.clone()]).collect();
        let measured = state.clone();
        let record =
            move |bounds: Vec<isonomic_ui::Bounds<Pixels>>, _: &mut Window, cx: &mut App| {
                measured.update(cx, |swap, _| {
                    for (k, b) in keys.iter().zip(bounds) {
                        swap.sizes.insert(k.clone(), b.size);
                    }
                });
            };

        // Escape from inside the content stops a swap in flight: the new copy
        // shows at once and the box takes its size. With nothing fading it
        // passes on.
        let escape = {
            let state = state.clone();
            move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
                if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() {
                    return;
                }
                let stopped = state.update(cx, |swap, cx| {
                    let stopped = swap.leaving.take().is_some();
                    if stopped {
                        cx.notify();
                    }
                    stopped
                });
                if stopped {
                    cx.stop_propagation();
                }
            }
        };

        let current = (self.content)(&key, window, cx);
        let Some(leaving) = leaving else {
            return div()
                .on_children_prepainted(record)
                .id(self.id)
                .on_key_down(escape)
                .child(div().child(current))
                .refine_style(&self.style)
                .into_any_element();
        };

        window.request_animation_frame();
        let old = (self.content)(&leaving, window, cx);
        let (out, into) = fades(p);
        let from = from.or(to);
        let size = match (from, to) {
            (Some(a), Some(b)) => Some(Size {
                width: lerp(a.width, b.width, p),
                height: lerp(a.height, b.height, p),
            }),
            (Some(a), None) => Some(a),
            _ => None,
        };
        let size = if self.morph == Morph::None {
            to.or(size)
        } else {
            size
        };
        let both = self.morph == Morph::Both;
        let layer = |child: AnyElement, opacity: f32| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .when(!both, |this| this.right_0())
                .opacity(opacity)
                .child(child)
        };

        div()
            .on_children_prepainted(record)
            .id(self.id)
            .on_key_down(escape)
            .relative()
            .overflow_hidden()
            .when_some(size, |this, size| {
                this.h(size.height).when(both, |this| this.w(size.width))
            })
            .when(size.is_none(), |this| this.min_h(px(1.)))
            .child(layer(old, out))
            .child(layer(current, into))
            .refine_style(&self.style)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Example(&'static str);

    impl isonomic_ui::Render for Example {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut isonomic_ui::Context<Self>,
        ) -> impl IntoElement {
            Crossfade::new("swap", self.0, |_, _, _| {
                div().size(px(20.)).into_any_element()
            })
        }
    }

    #[isonomic_ui::test]
    fn reducing_motion_finishes_an_active_swap(cx: &mut isonomic_ui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|_, _| Example("first"));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            page.update(cx, |view, _| view.0 = "second");
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(window.simulate_next_frame(cx) > 0);

            for reduced in [true, false] {
                cx.set_reduce_motion(reduced);
                window.refresh();
                window.draw(cx).clear(cx);
                assert_eq!(window.simulate_next_frame(cx), 0);
            }

            page.update(cx, |view, _| view.0 = "third");
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(window.simulate_next_frame(cx) > 0);
        });
    }

    #[test]
    fn the_swap_eases_from_start_to_end() {
        let ms = Duration::from_millis;
        assert_eq!(progress(ms(0), ms(420)), 0.);
        assert_eq!(progress(ms(420), ms(420)), 1.);
        assert!((progress(ms(210), ms(420)) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_copies_overlap_in_the_middle() {
        assert_eq!(fades(0.), (1., 0.));
        assert_eq!(fades(1.), (0., 1.));
        let (out, into) = fades(0.4);
        assert!(out > 0. && into > 0.);
    }
}
