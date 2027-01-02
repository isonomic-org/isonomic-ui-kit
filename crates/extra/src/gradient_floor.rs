// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gradient floor: a soft, glowing band of colour along the bottom edge
//! whose crest rises and falls in slow waves, with a lighter wave moving
//! against it.
//!
//! The colour gathers from well above the crest down, so it is painted as
//! faint bands that each follow the crest's shape and cover all below them;
//! together they read as one blurred, pastel glow with no edge.

use std::f32::consts::TAU;

use isonomic_ui::component::{ActiveTheme as _, Colorize as _, StyledExt as _};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    PathBuilder, Pixels, RenderOnce, StyleRefinement, Styled, Window, canvas, div, point, px,
};

/// Points along each wave.
const STEPS: usize = 72;
/// Bands the colour is painted in, from the crest down.
const BANDS: usize = 144;

/// A glowing floor of colour behind its children.
#[derive(IntoElement)]
pub struct GradientFloor {
    id: ElementId,
    colors: Option<[Hsla; 3]>,
    speed: f32,
    radius: Pixels,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl GradientFloor {
    /// A floor with an id that keeps its waves steady.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            colors: None,
            speed: 3.,
            radius: px(0.),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The gradient from the crest down: crest, middle, bottom. By default a
    /// warm crest over rose that settles into pale blue, with pools of
    /// light moving along the bottom.
    pub fn colors(
        mut self,
        crest: impl Into<Hsla>,
        middle: impl Into<Hsla>,
        bottom: impl Into<Hsla>,
    ) -> Self {
        self.colors = Some([crest.into(), middle.into(), bottom.into()]);
        self
    }

    /// Seconds per wave loop; 3 by default, 0 keeps the shape still.
    pub fn speed(mut self, seconds: f32) -> Self {
        self.speed = seconds.max(0.);
        self
    }

    /// Corner radius; the floor follows the bottom corners. Square by
    /// default.
    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = radius.into();
        self
    }
}

impl ParentElement for GradientFloor {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for GradientFloor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn loop_phase(elapsed: f32, seconds: f32) -> f32 {
    (elapsed / seconds).fract()
}

/// Scale the glow with its span so a tall narrow panel keeps the light
/// near its bottom. Very wide banners only need the part that can be seen.
fn wave_depth(width: f32, height: f32) -> f32 {
    (width * 0.30).min(height * 1.5)
}

/// The crest's height above its resting line at `u` (0..1 across) and loop
/// phase `t` (0..1), from -1 to 1. Two waves of different length move in
/// opposite directions, so the peaks and valleys keep changing.
pub fn crest(u: f32, t: f32, offset: f32) -> f32 {
    let a = (TAU * (u * 1.1 + t + offset)).sin();
    let b = (TAU * (u * 2.3 - t + offset * 1.7 + 0.25)).sin();
    0.62 * a + 0.38 * b
}

/// The colour `share` of the way from the crest (0) to the bottom (1).
pub fn shade(colors: &[Hsla; 3], share: f32) -> Hsla {
    let s = share.clamp(0., 1.);
    if s < 0.4 {
        colors[0].mix_oklab(colors[1], 1. - s / 0.4)
    } else {
        colors[1].mix_oklab(colors[2], 1. - (s - 0.4) / 0.6)
    }
}

/// How strongly the band `share` of the way down is laid over the ones above
/// it: nothing at the top, easing in, never more than a tint.
fn gather(share: f32) -> f32 {
    let s = share.clamp(0., 1.);
    (0.055 * s * s * (3. - 2. * s) + 0.002) * 72. / BANDS as f32
}

/// The lowest a point may sit at `x` and stay inside the bottom corners.
fn floor_limit(x: f32, w: f32, h: f32, r: f32) -> f32 {
    let inset = if x < r {
        r - x
    } else if x > w - r {
        x - (w - r)
    } else {
        return h;
    };
    h - r + (r * r - inset * inset).max(0.).sqrt()
}

struct Floor {
    w: f32,
    h: f32,
    r: f32,
    t: f32,
    drift: f32,
}

impl Floor {
    /// The region under a wave resting at `rest`, shifted down by `drop`,
    /// clipped to the rounded bottom corners.
    fn paint(
        &self,
        bounds: Bounds<Pixels>,
        wave: (f32, f32, f32),
        drop: f32,
        color: Hsla,
        window: &mut Window,
    ) {
        let (rest, amp, offset) = wave;
        let (w, h, r) = (self.w, self.h, self.r);
        let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
        let mut path = PathBuilder::fill();
        for n in 0..=STEPS {
            let u = n as f32 / STEPS as f32;
            let x = u * w;
            let limit = floor_limit(x, w, h, r);
            let y =
                (rest + drop - amp * crest(u + self.drift, self.t, offset)).clamp(h - limit, limit);
            if n == 0 {
                path.move_to(at(x, y));
            } else {
                path.line_to(at(x, y));
            }
        }
        // Down the right side and back along the bottom, round the corners.
        let arc = 8;
        for k in 0..=arc {
            let a = k as f32 / arc as f32 * std::f32::consts::FRAC_PI_2;
            path.line_to(at(w - r + r * a.cos(), h - r + r * a.sin()));
        }
        for k in 0..=arc {
            let a =
                std::f32::consts::FRAC_PI_2 + k as f32 / arc as f32 * std::f32::consts::FRAC_PI_2;
            path.line_to(at(r + r * a.cos(), h - r + r * a.sin()));
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }

    /// A soft round glow centred at `(x, y)`, painted as faint rings that
    /// grow brighter towards the middle, kept inside the rounded bottom.
    fn glow(
        &self,
        bounds: Bounds<Pixels>,
        (x, y): (f32, f32),
        (rx, ry): (f32, f32),
        color: Hsla,
        strength: f32,
        window: &mut Window,
    ) {
        let (w, h, r) = (self.w, self.h, self.r);
        let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
        let rings = 48;
        for ring in 0..rings {
            let k = 1. - ring as f32 / rings as f32;
            // The outer rings are the faintest, so the glow has no rim.
            let share = 2. * (ring as f32 + 0.5) / rings as f32;
            let mut path = PathBuilder::fill();
            let points = 48;
            for n in 0..=points {
                let a = n as f32 / points as f32 * TAU;
                let px_ = (x + rx * k * a.cos()).clamp(0., w);
                let limit = floor_limit(px_, w, h, r);
                let py_ = (y + ry * k * a.sin()).clamp(h - limit, limit);
                if n == 0 {
                    path.move_to(at(px_, py_));
                } else {
                    path.line_to(at(px_, py_));
                }
            }
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color.opacity(strength * share / rings as f32));
            }
        }
    }
}

impl RenderOnce for GradientFloor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let custom = self.colors.is_some();
        let light = if theme.is_dark() {
            theme.foreground
        } else {
            theme.background
        };
        let pool = theme.blue.mix_oklab(light, 0.74);
        let warm = theme.red.mix_oklab(theme.yellow, 0.55);
        let rose = theme.magenta.mix_oklab(theme.red, 0.55);
        let colors = self
            .colors
            .unwrap_or([warm, rose, theme.blue.mix_oklab(light, 0.6)]);
        let started = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "started".into()),
            cx,
            |_, cx| cx.background_executor().now(),
        );
        let still = cx.reduce_motion() || self.speed == 0.;
        let t = if still {
            0.15
        } else {
            let elapsed = cx
                .background_executor()
                .now()
                .saturating_duration_since(*started.read(cx));
            loop_phase(elapsed.as_secs_f32(), self.speed)
        };
        let radius = self.radius.as_f32().max(0.);

        let floor = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                let clip = bounds
                    .intersect(&window.content_mask().bounds)
                    .intersect(&Bounds::new(Default::default(), window.viewport_size()));
                if clip.size.width <= px(0.) || clip.size.height <= px(0.) {
                    return;
                }
                if !still {
                    window.request_animation_frame();
                }
                // Both layers drift sideways on the same beat, the light one less.
                let drift = 0.08 * (TAU * t).sin();
                let floor = Floor {
                    w,
                    h,
                    r: radius.min(w / 2.).min(h / 2.),
                    t,
                    drift,
                };
                let scale = wave_depth(w, h);
                let rest = h - scale * 0.40;
                let amp = scale * 0.16;
                let main = (rest, amp, 0.);
                // The colour starts well above the crest as nothing and
                // gathers all the way to the bottom: every band is faint and
                // covers all below it, so no edge shows anywhere.
                let feather = scale * 0.45;
                let depth = feather + h - rest + amp;
                for n in 0..BANDS {
                    let share = n as f32 / BANDS as f32;
                    let color = shade(&colors, share).opacity(gather(share));
                    floor.paint(bounds, main, share * depth - feather, color, window);
                }
                // Use the same proportions for every size. The two pools
                // of light move less than the colour underneath.
                if !custom {
                    let sway = 0.5 * w * drift;
                    floor.glow(
                        bounds,
                        (w * 0.5 + sway, h - scale * 0.41),
                        (w * 0.32, scale * 0.62),
                        warm.mix_oklab(rose, 0.72),
                        0.75,
                        window,
                    );
                    floor.glow(
                        bounds,
                        (w * 0.26 - sway, h - scale * 0.12),
                        (w * 0.23, scale * 0.46),
                        pool,
                        1.5,
                        window,
                    );
                    floor.glow(
                        bounds,
                        (w * 0.48 + sway, h),
                        (w * 0.27, scale * 0.38),
                        light,
                        5.,
                        window,
                    );
                    floor.glow(
                        bounds,
                        (w * 0.08 - sway, h),
                        (w * 0.18, scale * 0.36),
                        light,
                        3.2,
                        window,
                    );
                }
                // The light wave moves against the colour, brightest at its crest.
                let sheen = (h - scale * 0.22, amp * 0.5, 0.45);
                let floor = Floor {
                    drift: drift * 0.6,
                    ..floor
                };
                // Each band adds a sliver, so the sheen fades in from nothing
                // at its crest and no edge shows.
                let sheen_alpha = if custom { 0.035 } else { 1.4 };
                let sheen_bands = 24;
                for n in 0..sheen_bands {
                    let share = n as f32 / sheen_bands as f32;
                    let alpha = sheen_alpha * 2. * (1. - share) / sheen_bands as f32;
                    floor.paint(
                        bounds,
                        sheen,
                        share * scale * 0.32,
                        light.opacity(alpha),
                        window,
                    );
                }
            },
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .overflow_hidden()
            .rounded(self.radius)
            .bg(theme.background)
            .child(floor)
            .child(div().relative().size_full().children(self.children))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::hsla;

    #[test]
    fn the_glow_tracks_the_panel_width_and_bounds_very_wide_banners() {
        assert_eq!(wave_depth(320., 360.), 96.);
        assert_eq!(wave_depth(640., 360.), 192.);
        assert_eq!(wave_depth(1800., 100.), 150.);
    }

    #[test]
    fn requested_seconds_are_one_whole_wave_period() {
        assert_eq!(loop_phase(1.25, 2.5), 0.5);
        assert_eq!(loop_phase(2.5, 2.5), 0.);
        assert_eq!(loop_phase(3., 3.), 0.);
    }

    #[test]
    fn the_crest_stays_in_range_and_loops() {
        for n in 0..=20 {
            let u = n as f32 / 20.;
            assert!((-1.0..=1.0).contains(&crest(u, 0.3, 0.)));
            assert!((crest(u, 0., 0.) - crest(u, 1., 0.)).abs() < 1e-4);
        }
    }

    #[test]
    fn the_shade_runs_through_all_three() {
        let colors = [
            hsla(0.1, 1., 0.5, 1.),
            hsla(0.0, 1., 0.5, 1.),
            hsla(0.6, 1., 0.5, 1.),
        ];
        assert!((shade(&colors, 0.).h - 0.1).abs() < 0.02);
        assert!((shade(&colors, 0.4).h - 0.0).abs() < 0.02);
        assert!((shade(&colors, 1.).h - 0.6).abs() < 0.02);
    }

    #[test]
    fn points_stay_inside_the_corners() {
        assert_eq!(floor_limit(50., 100., 80., 10.), 80.);
        assert_eq!(floor_limit(0., 100., 80., 10.), 70.);
        assert!((floor_limit(10., 100., 80., 10.) - 80.).abs() < 1e-4);
    }
}
