// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grid background: thin grid lines drifting one cell per loop behind your
//! content, fading out toward the edges, uncovered by a growing circle the
//! first time they show.

use std::time::Duration;

use isonomic_ui::component::{ActiveTheme as _, StyledExt as _};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, RenderOnce, StyleRefinement, Styled, Window, canvas, div, fill, point, px, size,
};

/// Which way the grid drifts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridDrift {
    /// Toward the top.
    Up,
    /// Toward the bottom.
    Down,
    /// Toward the left.
    Left,
    /// Toward the right.
    Right,
    /// From the top right toward the bottom left.
    #[default]
    Diagonal,
}

impl GridDrift {
    fn vector(self) -> (f32, f32) {
        match self {
            Self::Up => (0., -1.),
            Self::Down => (0., 1.),
            Self::Left => (-1., 0.),
            Self::Right => (1., 0.),
            Self::Diagonal => (-1., 1.),
        }
    }
}

/// How long the first reveal takes.
const REVEAL: Duration = Duration::from_millis(1600);
/// Length of the pieces each line is drawn in, so the fade can follow it.
const PIECE: f32 = 6.;

/// A drifting grid behind its children.
#[derive(IntoElement)]
pub struct GridBackground {
    id: ElementId,
    cell: f32,
    color: Option<Hsla>,
    speed: f32,
    drift: GridDrift,
    reveal: bool,
    fade: f32,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl GridBackground {
    /// A grid with an id that keeps its drift and reveal steady.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cell: 48.,
            color: None,
            speed: 3.,
            drift: GridDrift::Diagonal,
            reveal: true,
            fade: 0.7,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Cell size in pixels; 48 by default.
    pub fn cell(mut self, cell: f32) -> Self {
        self.cell = cell.max(4.);
        self
    }

    /// Line colour. Defaults to faint black in light mode and faint white in dark mode.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Seconds per cell of drift; 3 by default, 0 keeps the grid still.
    pub fn speed(mut self, seconds: f32) -> Self {
        self.speed = seconds.max(0.);
        self
    }

    /// Which way it drifts; diagonally by default.
    pub fn drift(mut self, drift: GridDrift) -> Self {
        self.drift = drift;
        self
    }

    /// Whether a circle growing from the centre uncovers the grid the first
    /// time it shows; on by default.
    pub fn reveal(mut self, reveal: bool) -> Self {
        self.reveal = reveal;
        self
    }

    /// Radius of the edge fade, as a share of the distance to the corners;
    /// 0.7 by default.
    pub fn fade(mut self, fade: f32) -> Self {
        self.fade = fade.clamp(0.05, 2.);
        self
    }
}

impl ParentElement for GridBackground {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for GridBackground {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// How visible the grid is at a point: 1 at the centre, fading to 0 at
/// `fade` of the way to the corners. `dx` and `dy` are the offsets from the
/// centre as shares of the half width and half height.
pub fn edge_fade(dx: f32, dy: f32, fade: f32) -> f32 {
    let d = (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2;
    // Keep the centre solid. An end stop inside the solid region makes a hard edge.
    const INNER: f32 = 0.2;
    if d <= INNER {
        1.
    } else if d >= fade {
        0.
    } else {
        (fade - d) / (fade - INNER)
    }
}

/// The soft edge extends beyond the fully revealed disc by 12% of the corner radius.
fn reveal_alpha(distance: f32, corner: f32, progress: f32) -> f32 {
    (1. - (distance / corner - progress) / 0.12).clamp(0., 1.)
}

/// The first line's position along one axis, for a drift of `shift` cells.
pub fn first_line(shift: f32, cell: f32) -> f32 {
    (shift * cell).rem_euclid(cell)
}

fn reveal_progress(elapsed: Duration, enabled: bool, reduced: bool) -> f32 {
    if reduced || !enabled || elapsed >= REVEAL {
        return 1.;
    }
    crate::common::ease_out().sample(elapsed.as_secs_f32() / REVEAL.as_secs_f32())
}

impl RenderOnce for GridBackground {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| {
            let ink = if cx.theme().is_dark() {
                Hsla::white()
            } else {
                Hsla::black()
            };
            ink.opacity(0.07)
        });
        let started = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "started".into()),
            cx,
            |_, cx| cx.background_executor().now(),
        );
        let still = cx.reduce_motion();
        let elapsed = cx
            .background_executor()
            .now()
            .saturating_duration_since(*started.read(cx));
        let shift = if still || self.speed == 0. {
            0.
        } else {
            (elapsed.as_secs_f32() / self.speed).fract()
        };
        let revealed = reveal_progress(elapsed, self.reveal, still);
        if !still && (self.speed > 0. || revealed < 1.) {
            window.request_animation_frame();
        }
        let (vx, vy) = self.drift.vector();
        let cell = self.cell;
        let fade = self.fade;

        let grid = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                if w <= 0. || h <= 0. {
                    return;
                }
                let (cx_, cy_) = (w / 2., h / 2.);
                let corner = (cx_ * cx_ + cy_ * cy_).sqrt();
                let alpha_at = |x: f32, y: f32| {
                    let ring = if revealed >= 1. {
                        1.
                    } else {
                        let dist = ((x - cx_).powi(2) + (y - cy_).powi(2)).sqrt();
                        reveal_alpha(dist, corner, revealed)
                    };
                    edge_fade((x - cx_) / cx_, (y - cy_) / cy_, fade) * ring
                };
                let origin = bounds.origin;
                let mut piece = |x: f32, y: f32, pw: f32, ph: f32, mid: (f32, f32)| {
                    let a = alpha_at(mid.0, mid.1);
                    if a > 0.004 {
                        window.paint_quad(fill(
                            Bounds::new(origin + point(px(x), px(y)), size(px(pw), px(ph))),
                            color.opacity(a),
                        ));
                    }
                };
                let mut x = first_line(shift * vx, cell);
                while x < w {
                    let mut y = 0.;
                    while y < h {
                        let len = PIECE.min(h - y);
                        piece(x, y, 1., len, (x, y + len / 2.));
                        y += PIECE;
                    }
                    x += cell;
                }
                let mut y = first_line(shift * vy, cell);
                while y < h {
                    let mut x = 0.;
                    while x < w {
                        let len = PIECE.min(w - x);
                        piece(x, y, len, 1., (x + len / 2., y));
                        x += PIECE;
                    }
                    y += cell;
                }
            },
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .overflow_hidden()
            .child(grid)
            .child(div().relative().size_full().children(self.children))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_runs_from_centre_to_edge() {
        assert_eq!(edge_fade(0., 0., 0.7), 1.);
        assert_eq!(edge_fade(1., 1., 0.7), 0.);
        assert_eq!(edge_fade(0.15, 0.15, 0.7), 1.);
        assert!((edge_fade(0.45, 0.45, 0.7) - 0.5).abs() < 1e-5);
        assert!((edge_fade(1., 1., 1.2) - 0.2).abs() < 1e-5);
        assert_eq!(edge_fade(0.1, 0.1, 0.05), 1.);
        assert_eq!(edge_fade(0.3, 0.3, 0.2), 0.);
    }

    #[test]
    fn reveal_edge_scales_with_the_corner_radius() {
        for corner in [100., 500.] {
            assert_eq!(reveal_alpha(0.5 * corner, corner, 0.5), 1.);
            assert!((reveal_alpha(0.56 * corner, corner, 0.5) - 0.5).abs() < 1e-5);
            assert_eq!(reveal_alpha(0.63 * corner, corner, 0.5), 0.);
        }
        assert_eq!(reveal_alpha(1., 1., 1.), 1.);
    }

    #[test]
    fn reveal_follows_the_shared_curve_and_can_be_skipped() {
        assert_eq!(reveal_progress(Duration::ZERO, true, false), 0.);
        for ms in [100, 400, 800, 900, 1200] {
            let expected = crate::common::ease_out().sample(ms as f32 / 1600.);
            let actual = reveal_progress(Duration::from_millis(ms), true, false);
            assert!((actual - expected).abs() < 1e-5);
            assert!(actual > 0. && actual < 1.);
        }
        for ms in [1600, 2000, 3200] {
            assert_eq!(reveal_progress(Duration::from_millis(ms), true, false), 1.);
        }
        assert_eq!(reveal_progress(Duration::ZERO, false, false), 1.);
        assert_eq!(reveal_progress(Duration::ZERO, true, true), 1.);
    }

    #[test]
    fn lines_move_one_cell_per_loop() {
        assert_eq!(first_line(0., 48.), 0.);
        assert_eq!(first_line(0.5, 48.), 24.);
        assert_eq!(first_line(-0.25, 48.), 36.);
        assert!(first_line(0.9999, 48.) < 48.);
    }
}
