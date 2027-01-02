// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tilt card: a card that leans toward the pointer, with a soft glare that
//! follows it and a shadow that swings the other way, springing back to rest
//! when the pointer leaves.
//!
//! GPUI draws no 3D transforms, so the lean is carried by light and shadow:
//! the raised edge catches the glare, the shadow falls away from it, and the
//! content shifts a little toward the pointer.

use std::time::Duration;

use isonomic_ui::base::{Spring, Transition, spring, transition};
use isonomic_ui::component::{ActiveTheme as _, StyledExt as _};
use isonomic_ui::{
    AnyElement, App, Bounds, BoxShadow, Corners, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, fill, linear_color_stop, linear_gradient, point, px,
};

/// A card that leans toward the pointer.
#[derive(IntoElement)]
pub struct TiltCard {
    id: ElementId,
    max_tilt: f32,
    glare: bool,
    radius: Pixels,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl TiltCard {
    /// A tilt card; the id keeps its lean steady between frames.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            max_tilt: 10.,
            glare: true,
            radius: px(16.),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The largest lean, in degrees; 10 by default. It sets how far the
    /// shadow swings and the content shifts.
    pub fn max_tilt(mut self, degrees: f32) -> Self {
        self.max_tilt = degrees.clamp(0., 45.);
        self
    }

    /// Whether a soft glare follows the pointer; on by default.
    pub fn glare(mut self, glare: bool) -> Self {
        self.glare = glare;
        self
    }

    /// Corner radius of the card, so the glare and shadow match it; 16 by
    /// default.
    pub fn radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.radius = radius.into();
        self
    }
}

impl ParentElement for TiltCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TiltCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct Pointer {
    bounds: Option<Bounds<Pixels>>,
    at: Option<(f32, f32)>,
}

/// Where the pointer is over `bounds`, from -1 (left, top) to 1 (right,
/// bottom).
pub fn lean(bounds: Bounds<Pixels>, pointer: (f32, f32)) -> (f32, f32) {
    let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    if w <= 0. || h <= 0. {
        return (0., 0.);
    }
    let x = (pointer.0 - bounds.origin.x.as_f32()) / w * 2. - 1.;
    let y = (pointer.1 - bounds.origin.y.as_f32()) / h * 2. - 1.;
    (x.clamp(-1., 1.), y.clamp(-1., 1.))
}

/// The glare's direction for a lean: it points from the pointer back across
/// the card, in degrees as linear gradients take them.
pub fn glare_angle(x: f32, y: f32) -> f32 {
    // 0 points up and the angle turns clockwise; the gradient starts at
    // the pointer's side, so it runs away from it.
    (x.atan2(-y).to_degrees() + 180.).rem_euclid(360.)
}

impl RenderOnce for TiltCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let dark = theme.is_dark();
        let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let state = window.use_keyed_state(part("pointer"), cx, |_, _| Pointer::default());
        let still = cx.reduce_motion();
        let (target, over) = {
            let s = state.read(cx);
            match (s.bounds, s.at) {
                (Some(b), Some(at)) => (lean(b, at), true),
                _ => ((0., 0.), false),
            }
        };
        let target = if still { (0., 0.) } else { target };
        // A soft overshoot on the way back to rest.
        let springy = Spring::new(Duration::from_millis(520)).with_damping(0.55);
        let x: f32 = spring(part("x"), target.0, springy, window, cx);
        let y: f32 = spring(part("y"), target.1, springy, window, cx);
        let lift: f32 = transition(
            part("lift"),
            if over { 1. } else { 0. },
            Transition::new(Duration::from_millis(200)),
            window,
            cx,
        );

        let reach = self.max_tilt / 10.;
        let shift = 3. * reach;
        let shadow = isonomic_ui::black().opacity(if dark { 0.5 } else { 0.14 });
        let shadows = vec![
            BoxShadow {
                color: isonomic_ui::black().opacity(if dark { 0.3 } else { 0.06 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(1.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: shadow.opacity(0.6 + 0.4 * lift),
                offset: point(px(-x * 8. * reach), px(6. + 6. * lift - y * 8. * reach)),
                blur_radius: px(10. + 8. * lift),
                spread_radius: px(-2.),
                inset: false,
            },
        ];
        let radius = self.radius;
        let glare_on = self.glare && !still;
        let strength = lift * (x * x + y * y).sqrt().clamp(0.35, 1.);
        let glare_color = if dark {
            theme.foreground.opacity(0.12 * strength)
        } else {
            theme.background.opacity(0.12 * strength)
        };
        let angle = glare_angle(x, y);
        let glare = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if !glare_on || strength <= 0.01 {
                    return;
                }
                let mut quad = fill(
                    bounds,
                    linear_gradient(
                        angle,
                        linear_color_stop(glare_color, 0.),
                        linear_color_stop(glare_color.opacity(0.), 0.6),
                    ),
                );
                quad.corner_radii = Corners::all(radius);
                window.paint_quad(quad);
            },
        )
        .absolute()
        .inset_0();
        let measure = state.clone();
        let sensor = canvas(
            move |bounds, _, cx| {
                measure.update(cx, |s, _| s.bounds = Some(bounds));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let moved = state.clone();
        let left = state;

        div()
            .id(self.id.clone())
            .relative()
            .rounded(radius)
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .shadow(shadows)
            .on_mouse_move(move |event, _, cx| {
                let at = (event.position.x.as_f32(), event.position.y.as_f32());
                moved.update(cx, |s, cx| {
                    if s.at != Some(at) {
                        s.at = Some(at);
                        cx.notify();
                    }
                });
            })
            .on_hover(move |hovered, _, cx| {
                if !*hovered {
                    left.update(cx, |s, cx| {
                        s.at = None;
                        cx.notify();
                    });
                }
            })
            .child(sensor)
            // Keep the highlight underneath labels and interactive children.
            .child(glare)
            .child(
                div()
                    .relative()
                    .left(px(x * shift))
                    .top(px(y * shift))
                    .children(self.children),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::size;

    #[test]
    fn the_lean_follows_the_pointer() {
        let b = Bounds::new(point(px(10.), px(10.)), size(px(100.), px(50.)));
        assert_eq!(lean(b, (60., 35.)), (0., 0.));
        assert_eq!(lean(b, (10., 10.)), (-1., -1.));
        assert_eq!(lean(b, (500., 500.)), (1., 1.));
    }

    #[test]
    fn the_glare_runs_away_from_the_pointer() {
        // Pointer at the top: the glare starts at the top and runs down.
        assert!((glare_angle(0., -1.) - 180.).abs() < 1e-3);
        // Pointer at the right: it runs toward the left.
        assert!((glare_angle(1., 0.) - 270.).abs() < 1e-3);
    }
}
