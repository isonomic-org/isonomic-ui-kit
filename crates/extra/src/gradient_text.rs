// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gradient text: letters filled with a slow, flowing gradient that sweeps
//! in from the left the first time the text is shown.
//!
//! The text is laid out once by `StyledText`, so it wraps and inherits the
//! parent's font like any other text. Its glyphs are then painted through
//! narrow vertical slices, each in the gradient's colour at that point.

use std::time::Duration;

use isonomic_ui::component::{ActiveTheme as _, Colorize as _, StyledExt as _};
use isonomic_ui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, StyledText, Window,
    div, point, px,
};

/// Width of one colour slice, in pixels.
const SLICE: f32 = 2.;
/// How long the first sweep takes.
const SWEEP: Duration = Duration::from_millis(1100);
/// Width of the soft edge at the front of the sweep, as a share of the text.
const SOFT: f32 = 0.18;

/// A word or short phrase filled with a flowing gradient.
#[derive(IntoElement)]
pub struct GradientText {
    id: ElementId,
    text: SharedString,
    colors: Option<Vec<Hsla>>,
    speed: f32,
    sweep: bool,
    style: StyleRefinement,
}

impl GradientText {
    /// Gradient text with an id that keeps its sweep and flow steady.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            colors: None,
            speed: 8.,
            sweep: true,
            style: StyleRefinement::default(),
        }
    }

    /// The gradient's start and end colours, then up to two colours that
    /// drift across it. Fewer than two keeps the theme's colours.
    pub fn colors(mut self, colors: impl IntoIterator<Item = impl Into<Hsla>>) -> Self {
        let colors: Vec<Hsla> = colors.into_iter().map(Into::into).take(4).collect();
        self.colors = (colors.len() >= 2).then_some(colors);
        self
    }

    /// Seconds per flow cycle; 8 by default.
    pub fn speed(mut self, seconds: f32) -> Self {
        self.speed = seconds.max(0.5);
        self
    }

    /// Whether the colour sweeps in from the left the first time the text
    /// is shown; on by default.
    pub fn sweep(mut self, sweep: bool) -> Self {
        self.sweep = sweep;
        self
    }
}

impl Styled for GradientText {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The gradient's colour at `u` (0 at the left edge, 1 at the right) and
/// flow phase `t` (0..1). The first two colours make a left-to-right base;
/// the others are soft blobs that drift back and forth across it.
pub fn gradient_at(colors: &[Hsla], u: f32, t: f32) -> Hsla {
    let u = u.clamp(0., 1.);
    let mut color = match colors {
        [] => return Hsla::default(),
        [only] => *only,
        [start, end, ..] => start.mix_oklab(*end, 1. - u),
    };
    for (n, blob) in colors.iter().skip(2).enumerate() {
        let turn = std::f32::consts::TAU * (t + n as f32 * 0.5);
        let center = 0.5 + 0.55 * turn.sin();
        let reach = 0.32;
        let weight = (-((u - center) / reach).powi(2)).exp() * 0.85;
        color = color.mix_oklab(*blob, 1. - weight);
    }
    color
}

/// How much of the ink still covers the text at `u` while the sweep is at
/// `p` (0..1): 1 is all ink, 0 all gradient, with a soft edge between.
pub fn ink_share(u: f32, p: f32) -> f32 {
    let front = p * (1. + SOFT);
    ((u - front + SOFT) / SOFT).clamp(0., 1.)
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

impl RenderOnce for GradientText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let colors = self.colors.unwrap_or_else(|| {
            let palette = if theme.is_dark() {
                vec![
                    theme.magenta_light,
                    theme.blue_light,
                    theme.magenta,
                    theme.blue,
                ]
            } else {
                vec![
                    theme.magenta,
                    theme.blue,
                    theme.magenta_light,
                    theme.blue_light,
                ]
            };
            palette
                .into_iter()
                .map(|stop| crate::common::readable(stop, theme.background, cx))
                .collect()
        });
        let started = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "started".into()),
            cx,
            |_, cx| cx.background_executor().now(),
        );
        let still = cx.reduce_motion();
        let now = cx.background_executor().now();
        let elapsed = now
            .saturating_duration_since(*started.read(cx))
            .as_secs_f32();
        let (phase, swept) = if still {
            (0.2, 1.)
        } else {
            let phase = (elapsed / self.speed).fract();
            let swept = if self.sweep {
                ease_out(elapsed / SWEEP.as_secs_f32())
            } else {
                1.
            };
            (phase, swept)
        };
        if !still {
            window.request_animation_frame();
        }

        let glyphs = GradientGlyphs {
            text: StyledText::new(self.text.clone()),
            colors,
            ink: theme.foreground,
            phase,
            swept,
        };
        div()
            .id(self.id)
            .role(Role::Label)
            .aria_label(self.text)
            .flex()
            .child(glyphs)
            .refine_style(&self.style)
    }
}

struct GradientGlyphs {
    text: StyledText,
    colors: Vec<Hsla>,
    ink: Hsla,
    phase: f32,
    swept: f32,
}

impl IntoElement for GradientGlyphs {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for GradientGlyphs {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.text
            .request_layout(global_id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.text
            .prepaint(global_id, inspector_id, bounds, layout, window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let width = bounds.size.width.as_f32();
        if width <= 0. {
            return;
        }
        let layout = self.text.layout();
        let line_height = layout.line_height();
        let mut line_origin = bounds.origin;

        window.paint_layer(bounds, |window| {
            for wrapped in layout.line_layouts() {
                let line = &wrapped.unwrapped_layout;
                let baseline = (line_height - line.ascent - line.descent) / 2. + line.ascent;
                let mut wraps = wrapped.wrap_boundaries.iter().peekable();
                let mut row_y = line_origin.y;
                let mut row_start = px(0.);
                for (run_ix, run) in line.runs.iter().enumerate() {
                    let glyph_size = cx
                        .text_system()
                        .bounding_box(run.font_id, line.font_size)
                        .size;
                    for (glyph_ix, glyph) in run.glyphs.iter().enumerate() {
                        if wraps
                            .peek()
                            .is_some_and(|w| w.run_ix == run_ix && w.glyph_ix == glyph_ix)
                        {
                            wraps.next();
                            row_start = glyph.position.x;
                            row_y += line_height;
                        }
                        let origin = point(line_origin.x + glyph.position.x - row_start, row_y);
                        let paint_at = origin + point(px(0.), baseline + glyph.position.y);
                        let left = (origin.x - bounds.origin.x).as_f32();
                        let right = left + glyph_size.width.as_f32();
                        let first = (left / SLICE).floor().max(0.) as usize;
                        let last = (right / SLICE).ceil().max(0.) as usize;
                        for slice in first..last {
                            let x = slice as f32 * SLICE;
                            let u = (x + SLICE / 2.) / width;
                            let color = gradient_at(&self.colors, u, self.phase)
                                .mix_oklab(self.ink, 1. - ink_share(u, self.swept));
                            let mask = ContentMask {
                                bounds: Bounds::new(
                                    point(bounds.origin.x + px(x), row_y),
                                    isonomic_ui::size(px(SLICE), line_height),
                                ),
                            };
                            window.with_content_mask(Some(mask), |window| {
                                let _ = window.paint_glyph(
                                    paint_at,
                                    run.font_id,
                                    glyph.id,
                                    line.font_size,
                                    color,
                                );
                            });
                        }
                    }
                }
                line_origin.y += wrapped.size(line_height).height;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::hsla;

    #[test]
    fn the_base_runs_from_start_to_end() {
        let start = hsla(0., 1., 0.5, 1.);
        let end = hsla(0.6, 1., 0.5, 1.);
        let colors = [start, end];
        let left = gradient_at(&colors, 0., 0.);
        let right = gradient_at(&colors, 1., 0.);
        assert!((left.h - start.h).abs() < 0.02);
        assert!((right.h - end.h).abs() < 0.02);
    }

    #[test]
    fn the_sweep_uncovers_from_the_left() {
        assert_eq!(ink_share(0.5, 0.), 1.);
        assert_eq!(ink_share(0.5, 1.), 0.);
        assert_eq!(ink_share(0., 0.5), 0.);
        assert_eq!(ink_share(1., 0.5), 1.);
    }
}
