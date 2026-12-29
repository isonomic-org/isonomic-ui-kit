// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The hover and press tint for a plain pressable surface.
//!
//! A library control draws its own hover and pressed states. A plain element
//! made pressable with [`PressableExt::pressable`](isonomic_ui_base::PressableExt)
//! (a row, a chip, a cell) shows it can be pressed with this tint: the faint
//! wash while hovered and a stronger one while held. A coloured surface keeps
//! its colour with [`PressTintExt::press_tint_on`]. Leave the tint off while a
//! surface carries a selected fill, so the tint does not replace it.

use gpui::{
    App, Hsla, InteractiveElement, Rgba, StatefulInteractiveElement, Styled, transparent_black,
};

use crate::look::ink;

/// Applies the hover and press tint.
pub trait PressTintExt: InteractiveElement + StatefulInteractiveElement + Styled + Sized {
    /// The wash while hovered and the stronger wash while held, on a surface
    /// with no fill of its own.
    fn press_tint(self, cx: &App) -> Self {
        self.press_tint_on(transparent_black(), cx)
    }

    /// The same tint laid over `fill`, the surface's resting fill, so a
    /// coloured chip or bar keeps its colour and darkens or lightens a little.
    fn press_tint_on(self, fill: Hsla, cx: &App) -> Self {
        let (hover, held) = press_fills(fill, cx);
        self.hover(move |style| style.bg(hover))
            .active(move |style| style.bg(held))
    }
}

impl<T: InteractiveElement + StatefulInteractiveElement + Styled> PressTintExt for T {}

// Defer the default until render, when the theme and disabled state are known.
// An explicit active style replaces the default, just as on a plain GPUI element.
macro_rules! control_active {
    ($control:ty) => {
        impl gpui::StatefulInteractiveElement for $control {
            fn active(
                mut self,
                f: impl FnOnce(gpui::StyleRefinement) -> gpui::StyleRefinement,
            ) -> Self {
                self.active_style = Some(f(gpui::StyleRefinement::default()));
                self
            }
        }
    };
}
pub(crate) use control_active;

/// The hovered and the held fill over a resting `fill`.
pub fn press_fills(fill: Hsla, cx: &App) -> (Hsla, Hsla) {
    let wash = ink::wash_strong(cx);
    let hover = over(fill, wash);
    (hover, over(hover, wash))
}

/// `top` composited over `under`, alpha included, so a wash over a clear or
/// translucent fill still shows.
fn over(under: Hsla, top: Hsla) -> Hsla {
    let (u, t) = (Rgba::from(under), Rgba::from(top));
    let a = t.a + u.a * (1. - t.a);
    if a <= 0. {
        return under;
    }
    let mix = |t: f32, u_: f32| (t * top.a + u_ * u.a * (1. - top.a)) / a;
    Hsla::from(Rgba {
        r: mix(t.r, u.r),
        g: mix(t.g, u.g),
        b: mix(t.b, u.b),
        a,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, hsla};

    #[gpui::test]
    fn held_reads_stronger_than_hovered_and_keeps_the_fill(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            let (hover, held) = press_fills(transparent_black(), cx);
            assert!(hover.a > 0., "the hover shows");
            assert!(held.a > hover.a, "the press reads stronger");
            let fill = hsla(0.6, 0.5, 0.5, 1.);
            let (hover, _) = press_fills(fill, cx);
            assert!(
                (hover.h - fill.h).abs() < 0.05,
                "a coloured fill keeps its hue"
            );
        });
    }
}
