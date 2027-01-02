// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The finished look every component shares: text roles, ink levels, surface
//! shadows and the hover fade.
//!
//! Components reach for these instead of picking sizes, alphas and shadows
//! themselves, so the whole library reads as one system. The values are the
//! ones `docs/design-language.md` records.

use std::time::Duration;

use gpui::{
    App, Background, BoxShadow, ElementId, FontWeight, Hsla, Styled, Window, hsla, point, px,
};
use isonomic_ui_base::{
    Easing,
    motion::{Transition, transition},
};

use crate::ActiveTheme as _;
use crate::Colorize as _;

/// Shared spacing for margins, padding and gaps, in logical pixels.
pub mod spacing {
    use gpui::{Pixels, px};

    /// Two parts of a single value.
    pub const PAIR: Pixels = px(2.);
    /// Badge contents and menu rows.
    pub const CHIP: Pixels = px(4.);
    /// Leading icon and text.
    pub const INLINE: Pixels = px(6.);
    /// Adjacent controls.
    pub const CONTROL: Pixels = px(8.);
    /// Row padding and groups within a panel.
    pub const ROW: Pixels = px(12.);
    /// Content within a panel.
    pub const PANEL: Pixels = px(16.);
    /// Sections in a dialog or page.
    pub const SECTION: Pixels = px(24.);
}

/// Text roles. Each sets size, line height and weight together, so a box is
/// exactly as tall as the design says and baselines line up across components.
pub trait TextRole: Styled + Sized {
    /// Running text: 13px on a 20px line. Leaves the weight alone, so it
    /// combines with a weight set before or after it.
    fn text_body(self) -> Self {
        self.text_size(px(13.)).line_height(px(20.))
    }

    /// Dense diagram labels use 13px body text on an 18px line, preserving weight.
    fn text_body_compact(self) -> Self {
        self.text_body().line_height(px(18.))
    }

    /// Supporting text alongside actions in a card footer, 12.5px on 18px.
    fn text_card_footer(self) -> Self {
        self.text_size(px(12.5)).line_height(px(18.))
    }

    /// A control's label, a row title, a card title: 13px on 20px, medium.
    fn text_label(self) -> Self {
        self.text_size(px(13.))
            .line_height(px(20.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// Secondary lines, hints, meta: 12px on 16px. Leaves the weight alone.
    fn text_caption(self) -> Self {
        self.text_size(px(12.)).line_height(px(16.))
    }

    /// A small control's label: 12px on 16px, medium.
    fn text_label_small(self) -> Self {
        self.text_size(px(12.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// Counts and status pills: 11px on 16px, medium.
    fn text_badge(self) -> Self {
        self.text_size(px(11.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// A section's small heading: 10px on 16px, medium, spaced. Pass the text
    /// in capitals; the element does not change case.
    fn text_eyebrow(self) -> Self {
        self.text_size(px(10.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// Uppercase labels in a tall status pill, 11px on an 18px line.
    fn text_status_label(self) -> Self {
        self.text_badge().line_height(px(18.))
    }

    /// A medium-weight card title with room for two lines.
    fn text_card_title(self) -> Self {
        self.text_size(px(16.))
            .line_height(px(22.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// Short descriptions within a card, 14px with 1.5 line spacing.
    fn text_card_description(self) -> Self {
        self.text_body_large().line_height(px(21.))
    }

    /// A verification digit scales with the width of its cell. The line
    /// stays fixed while a digit enters, so surrounding cells never move.
    fn text_code_digit(self, cell: gpui::Pixels, scale: f32) -> Self {
        self.text_size(cell * 0.46 * scale)
            .line_height(cell * 0.65)
            .font_weight(FontWeight::MEDIUM)
    }

    /// A chat message's text: 14px on a 22px line, for reading in a
    /// thread. Leaves the weight alone.
    fn text_message(self) -> Self {
        self.text_size(px(14.)).line_height(px(22.))
    }

    /// A panel or dialog title: 15px on 22px, medium.
    fn text_title(self) -> Self {
        self.text_size(px(15.))
            .line_height(px(22.))
            .font_weight(FontWeight::MEDIUM)
    }

    /// Body text a step above the default, for roomy interface text such as
    /// a setup step's explanation: 14px on 20px. Leaves the weight alone.
    /// Long reading takes [`TextRole::text_message`]'s looser line.
    fn text_body_large(self) -> Self {
        self.text_size(px(14.)).line_height(px(20.))
    }

    /// A lead paragraph under a heading: 15px on 24px. Leaves the weight
    /// alone.
    fn text_lead(self) -> Self {
        self.text_size(px(15.)).line_height(px(24.))
    }

    /// A data card heading next to a trailing action, 14px on 20px.
    fn text_action_title(self) -> Self {
        heading(self, 14., 20.)
    }

    /// A small heading, inside a page or a card: 15px on 22px,
    /// semibold. Headings step up in size, not weight.
    fn text_heading_small(self) -> Self {
        heading(self, 15., 22.)
    }

    /// A sheet's or a clause's title: 16px on 24px, semibold.
    fn text_sheet_title(self) -> Self {
        heading(self, 16., 24.)
    }

    /// A section heading: 18px on 26px, semibold.
    fn text_subheading(self) -> Self {
        heading(self, 18., 26.)
    }

    /// A step's title in a setup or onboarding flow: 20px on 28px, semibold.
    fn text_step_title(self) -> Self {
        heading(self, 20., 28.)
    }

    /// A page heading: 24px on 32px, semibold.
    fn text_heading(self) -> Self {
        heading(self, 24., 32.)
    }

    /// The largest heading, one to a page or a window, such as a welcome:
    /// 32px on 40px, semibold.
    fn text_display(self) -> Self {
        heading(self, 32., 40.)
    }
}

impl<T: Styled> TextRole for T {}

fn heading<T: Styled>(this: T, size: f32, line: f32) -> T {
    this.text_size(px(size))
        .line_height(px(line))
        .font_weight(FontWeight::SEMIBOLD)
}

/// The theme's data palette, in the order chart series and other categories
/// take it (`docs/design-language.md`, "Data palette"). It has a light and a
/// dark set, so data stays readable in both. Past the fifth, categories take
/// the colours again from the first.
pub fn data_palette(cx: &App) -> [Hsla; 5] {
    let theme = cx.theme();
    [
        theme.chart_1,
        theme.chart_2,
        theme.chart_3,
        theme.chart_4,
        theme.chart_5,
    ]
}

/// A brighter set of five, for steps in a row that each need a hue of their
/// own, such as the checks in a funnel: rose, violet, orange, yellow and
/// cyan, mixed from the theme's named hues so they follow light and dark.
/// Past the fifth, steps take the colours again from the first.
pub fn vivid_palette(cx: &App) -> [Hsla; 5] {
    let theme = cx.theme();
    [
        theme.magenta.mix_oklab(theme.red, 0.5),
        theme.magenta.mix_oklab(theme.blue, 0.65),
        theme.red.mix_oklab(theme.yellow, 0.45),
        theme.yellow,
        theme.cyan,
    ]
}

/// Ink levels, all taken from the theme's foreground so they hold in light
/// and dark.
pub mod ink {
    use super::*;

    /// Titles and values.
    pub fn strong(cx: &App) -> Hsla {
        cx.theme().foreground
    }

    /// Body text in a quiet control, ghost buttons, menu items at rest.
    pub fn muted(cx: &App) -> Hsla {
        let fg = cx.theme().foreground;
        fg.alpha(fg.a * 0.69)
    }

    /// Icons at rest.
    pub fn icon(cx: &App) -> Hsla {
        let fg = cx.theme().foreground;
        fg.alpha(
            fg.a * if cx.theme().mode.is_dark() {
                0.56
            } else {
                0.51
            },
        )
    }

    /// Hints, meta and placeholders.
    pub fn subtle(cx: &App) -> Hsla {
        cx.theme().muted_foreground
    }

    /// Placeholder text in an empty field: a touch lighter than hint text, so
    /// it never reads as a value, yet still 4.5:1 on the page and on a field.
    pub fn placeholder(cx: &App) -> Hsla {
        readable_quiet(cx)
    }

    /// Shortcuts, counters and time stamps: the quietest text, still 4.5:1.
    pub fn faint(cx: &App) -> Hsla {
        readable_quiet(cx)
    }

    /// Quiet marks that are not text: dashes, rules, unplayed bars, idle bars
    /// in a chart. Text uses [`faint`] instead.
    pub fn faint_mark(cx: &App) -> Hsla {
        let fg = cx.theme().foreground;
        fg.alpha(fg.a * 0.32)
    }

    /// The lightest ink that still reads at 4.5:1: about #757575 on white and
    /// #848484 on the dark page.
    fn readable_quiet(cx: &App) -> Hsla {
        let fg = cx.theme().foreground;
        fg.alpha(
            fg.a * if cx.theme().mode.is_dark() {
                0.53
            } else {
                0.62
            },
        )
    }

    /// The faint fill of a tray that holds cards: a frame around a panel.
    pub fn tray(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() {
            hsla(0., 0., 1., 0.03)
        } else {
            hsla(0., 0., 0., 0.02)
        }
    }

    /// The fill a quiet control takes under the pointer.
    pub fn wash(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() {
            hsla(0., 0., 1., 0.06)
        } else {
            hsla(0., 0., 0., 0.03)
        }
    }

    /// The fill of a quiet control that is open or pressed, and of a
    /// selected menu row.
    pub fn wash_strong(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() {
            hsla(0., 0., 1., 0.08)
        } else {
            hsla(0., 0., 0., 0.05)
        }
    }

    /// A hairline: separators and the inset rule between a card's sections.
    pub fn hairline(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() {
            hsla(0., 0., 1., 0.08)
        } else {
            hsla(0., 0., 0., 0.06)
        }
    }
}

// GPUI treats a shadow's blur as the gaussian's deviation, where CSS treats it
// as twice that, so every blur below is half the CSS value it stands for.
fn layer(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / 2.),
        spread_radius: px(spread),
        inset: false,
    }
}

fn ring(width: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(width),
        inset: false,
    }
}

/// Surface shadows. Raised surfaces have no border: their edge is a 0.5px
/// ring and their depth a soft shadow. Empty when the theme turns shadows
/// off, except for the ring, which is the edge and stays.
pub mod surface {
    use super::*;

    fn dark(cx: &App) -> bool {
        cx.theme().mode.is_dark()
    }

    /// A card, a panel, a secondary button at rest.
    pub fn resting(cx: &App) -> Vec<BoxShadow> {
        if dark(cx) {
            let mut v = vec![ring(0.5, hsla(0., 0., 1., 0.10))];
            if cx.theme().shadow {
                v.push(layer(1., 2., 0., hsla(0., 0., 0., 0.4)));
            }
            v
        } else {
            let mut v = vec![ring(0.5, hsla(0., 0., 0., 0.06))];
            if cx.theme().shadow {
                v.push(layer(1., 1., -1., hsla(0., 0., 0., 0.10)));
                v.push(layer(1., 2., 0., hsla(0., 0., 0., 0.05)));
            }
            v
        }
    }

    /// The same surface under the pointer: the ring and shadow step up.
    pub fn resting_hover(cx: &App) -> Vec<BoxShadow> {
        if dark(cx) {
            let mut v = vec![ring(0.5, hsla(0., 0., 1., 0.16))];
            if cx.theme().shadow {
                v.push(layer(1., 2., 0., hsla(0., 0., 0., 0.4)));
            }
            v
        } else {
            let mut v = vec![ring(0.5, hsla(0., 0., 0., 0.10))];
            if cx.theme().shadow {
                v.push(layer(1., 1., -1., hsla(0., 0., 0., 0.12)));
                v.push(layer(1., 3., 0., hsla(0., 0., 0., 0.07)));
            }
            v
        }
    }

    /// The fill behind an inset panel. Small header marks can share the
    /// resting fill, so the card and its contents respond to the same theme.
    pub fn inset_tray(selection: f32, cx: &App) -> Hsla {
        let theme = cx.theme();
        if dark(cx) {
            mix(
                theme.popover.darken(0.44),
                theme.popover.lighten(0.23),
                selection,
            )
        } else {
            mix(
                theme.background.blend(theme.secondary_hover),
                theme.background.blend(theme.secondary_active.alpha(0.10)),
                selection,
            )
        }
    }

    /// An inset panel keeps its 1 px edge opaque at both ends of the
    /// transition. Mixing the final colors avoids a dark or bright flash
    /// halfway through a fade between opaque and translucent borders.
    pub fn inset_panel(surface: Hsla, selection: f32, lift: f32, cx: &App) -> Vec<BoxShadow> {
        let dark = dark(cx);
        let (quiet, strong) = if dark {
            (
                cx.theme().popover.lighten(0.35),
                cx.theme().popover.lighten(0.875),
            )
        } else {
            (
                surface.blend(hsla(0., 0., 0., 0.075)),
                surface.blend(hsla(0., 0., 0., 0.15)),
            )
        };
        let edge = mix(quiet, strong, selection);
        let mut shadows = Vec::with_capacity(2);
        if cx.theme().shadow {
            let contact = if dark { selection * 0.04 } else { 0.04 };
            let strength = if dark { 0.4 } else { 0.08 };
            let alpha = contact + (strength - contact) * lift;
            if alpha > 0. {
                shadows.push(layer(
                    1. + lift,
                    2. + 4. * lift,
                    if dark { 0. } else { -lift },
                    hsla(0., 0., 0., alpha),
                ));
            }
        }
        // GPUI paints layers in order. Lay the opaque outline over the
        // diffuse shadow so the edge keeps its color throughout the lift.
        shadows.push(ring(1., mix(edge, strong, lift)));
        shadows
    }

    /// A chosen surface that sinks: a firmer ring than at rest, with only
    /// the contact shadow left under it.
    pub fn sunken(cx: &App) -> Vec<BoxShadow> {
        let (edge, contact) = if dark(cx) {
            (hsla(0., 0., 1., 0.2), hsla(0., 0., 0., 0.3))
        } else {
            (hsla(0., 0., 0., 0.14), hsla(0., 0., 0., 0.05))
        };
        let mut v = vec![ring(0.5, edge)];
        if cx.theme().shadow {
            v.push(layer(1., 2., 0., contact));
        }
        v
    }

    /// A surface that waits above the page, such as a question or the front
    /// card of a stack: the resting edge plus a long, soft drop.
    pub fn raised(cx: &App) -> Vec<BoxShadow> {
        let mut v = resting(cx);
        if cx.theme().shadow {
            let alpha = if dark(cx) { 0.6 } else { 0.16 };
            v.push(layer(10., 28., -12., hsla(0., 0., 0., alpha)));
        }
        v
    }

    /// A well sunk into its surface: a hairline drawn inside the edge.
    pub fn well(cx: &App) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: super::ink::hairline(cx),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.5),
            inset: true,
        }]
    }

    /// A page's single main call to action at rest: the card's edge plus a
    /// wide, soft glow under it.
    pub fn call_to_action(cx: &App) -> Vec<BoxShadow> {
        call_to_action_with(cx, 0.14, 0.5, resting(cx))
    }

    /// The call to action under the pointer: its edge firms and its glow
    /// deepens.
    pub fn call_to_action_hover(cx: &App) -> Vec<BoxShadow> {
        call_to_action_with(cx, 0.2, 0.6, resting_hover(cx))
    }

    fn call_to_action_with(
        cx: &App,
        light: f32,
        dark_alpha: f32,
        mut edge: Vec<BoxShadow>,
    ) -> Vec<BoxShadow> {
        if cx.theme().shadow {
            let alpha = if dark(cx) { dark_alpha } else { light };
            edge.push(layer(8., 24., -6., hsla(0., 0., 0., alpha)));
        }
        edge
    }

    /// A text field's box: a slightly firmer ring than a card.
    pub fn field(cx: &App) -> Vec<BoxShadow> {
        field_with(cx, 0.08, 0.14, 0.5)
    }

    /// A text field's box under the pointer.
    pub fn field_hover(cx: &App) -> Vec<BoxShadow> {
        field_with(cx, 0.22, 0.32, 0.5)
    }

    /// A text field's box with the caret in it: the ring firms to a full
    /// pixel. Fields show no focus halo.
    pub fn field_focus(cx: &App) -> Vec<BoxShadow> {
        field_with(cx, 0.28, 0.30, 1.)
    }

    fn field_with(cx: &App, light: f32, dark_alpha: f32, width: f32) -> Vec<BoxShadow> {
        if dark(cx) {
            let mut v = vec![ring(width, hsla(0., 0., 1., dark_alpha))];
            if cx.theme().shadow {
                v.push(layer(1., 2., 0., hsla(0., 0., 0., 0.4)));
            }
            v
        } else {
            let mut v = vec![ring(width, hsla(0., 0., 0., light))];
            if cx.theme().shadow {
                if width < 1. {
                    v.push(layer(1., 1., -1., hsla(0., 0., 0., 0.10 + (light - 0.08))));
                }
                v.push(layer(
                    1.,
                    2.,
                    0.,
                    hsla(0., 0., 0., 0.05 + (light - 0.08) * 0.2),
                ));
            }
            v
        }
    }

    /// A text field's box when its value is wrong.
    pub fn field_invalid(cx: &App) -> Vec<BoxShadow> {
        let red = cx.theme().red;
        vec![
            ring(1., red.alpha(if dark(cx) { 0.5 } else { 0.55 })),
            layer(1., 2., 0., hsla(0., 0., 0., 0.05)),
        ]
    }

    /// An invalid field with the caret in it: the red ring firms up.
    pub fn field_invalid_focus(cx: &App) -> Vec<BoxShadow> {
        let red = cx.theme().red;
        vec![
            ring(1., red.alpha(0.8)),
            layer(1., 2., 0., hsla(0., 0., 0., 0.05)),
        ]
    }

    /// A field-like box (a text field, a picker or select trigger) in the
    /// state it is showing: a softer ring when disabled, the danger ring when
    /// invalid, the full-pixel ring while `active` (caret in it, or its list
    /// open), otherwise the resting ring eased toward hover by `hover`.
    pub fn field_for(
        hover: f32,
        active: bool,
        invalid: bool,
        disabled: bool,
        cx: &App,
    ) -> Vec<BoxShadow> {
        if disabled {
            field(cx)
                .into_iter()
                .take(1)
                .map(|mut ring| {
                    ring.color = ring.color.alpha(ring.color.a * 0.75);
                    ring
                })
                .collect()
        } else if invalid && active {
            field_invalid_focus(cx)
        } else if invalid {
            mix_shadows(&field_invalid(cx), &field_invalid_focus(cx), hover)
        } else if active {
            field_focus(cx)
        } else {
            mix_shadows(&field(cx), &field_hover(cx), hover)
        }
    }

    /// Menus, popovers and tooltips floating over the page.
    pub fn floating(cx: &App) -> Vec<BoxShadow> {
        if dark(cx) {
            vec![
                ring(0.5, hsla(0., 0., 1., 0.12)),
                layer(12., 32., -8., hsla(0., 0., 0., 0.6)),
            ]
        } else {
            vec![
                ring(0.5, hsla(0., 0., 0., 0.10)),
                layer(12., 32., -8., hsla(0., 0., 0., 0.16)),
            ]
        }
    }

    /// The thumb of a switch or slider, the lifted pill of a segmented control.
    pub fn knob(cx: &App) -> Vec<BoxShadow> {
        let _ = cx;
        vec![
            layer(1., 2., 0., hsla(0., 0., 0., 0.18)),
            ring(0.5, hsla(0., 0., 0., 0.04)),
        ]
    }
}

/// Corner radii. One scale, derived from [`crate::Theme::radius`], so an app
/// that changes its radius rounds every part in step, and one that squares
/// its corners squares them all.
///
/// | Step | Of `radius` | Default |
/// |---|---|---|
/// | [`hair`] | 1/6 | 1px |
/// | [`xs`] | 1/3 | 2px |
/// | [`sm`] | 2/3 | 4px |
/// | [`md`] | 1 | 6px |
/// | [`lg`] | 4/3 | 8px |
/// | [`xl`] | 2 | 12px |
/// | [`xxl`] | 8/3 | 16px |
/// | [`full`] | a circle or a pill | |
/// | [`container`] | [`crate::Theme::radius_lg`], or 0 | 10px |
///
/// Containers (cards, popovers, panels) take [`container`]: the theme's own
/// large radius, which a theme sets on its own and so does not scale with
/// `radius`, but which is squared with the rest when `radius` is 0. The larger
/// surface tiers are [`crate::Theme::radius_2xl`] and up. A corner that must
/// match a size, such as half a bar's height, is computed from that size
/// instead.
///
/// These steps are not the theme's `RadiusTokens`, which share some names:
/// the token `sm` is half the radius (3px) and the token `lg` is
/// `radius_lg` (10px), where [`sm`] here is 4px and [`lg`] 8px. The tokens
/// describe a theme file; this scale is for drawing parts. The token `lg`'s
/// counterpart here is [`container`].
pub mod corner {
    use gpui::{App, Pixels};

    use crate::ActiveTheme as _;

    /// Main panel with room for a row of controls.
    pub fn panel(cx: &App) -> Pixels {
        xxl(cx)
    }

    /// Radius for the outside surface of two concentric boxes.
    /// A square theme stays square even when the tray has padding.
    pub fn outer(inner: Pixels, inset: Pixels) -> Pixels {
        if inner <= Pixels::ZERO {
            Pixels::ZERO
        } else {
            inner + inset.max(Pixels::ZERO)
        }
    }

    /// Radius of a child in a rounded parent, clamped for deep insets.
    pub fn inner(outer: Pixels, inset: Pixels) -> Pixels {
        (outer - inset.max(Pixels::ZERO)).max(Pixels::ZERO)
    }

    fn base(cx: &App) -> Pixels {
        cx.theme().radius
    }

    /// The corner of a tick, a meter segment or a tiny dot: 1px.
    pub fn hair(cx: &App) -> Pixels {
        base(cx) / 6.
    }

    /// A small mark, a thin bar, a swatch: 2px.
    pub fn xs(cx: &App) -> Pixels {
        base(cx) / 3.
    }

    /// A chip, a tag, a cell, a compact control: 4px.
    pub fn sm(cx: &App) -> Pixels {
        base(cx) * 2. / 3.
    }

    /// A control: the theme radius itself, 6px.
    pub fn md(cx: &App) -> Pixels {
        base(cx)
    }

    /// A row, a tile, a small card: 8px.
    pub fn lg(cx: &App) -> Pixels {
        base(cx) * 4. / 3.
    }

    /// A card or a panel: 12px.
    pub fn xl(cx: &App) -> Pixels {
        base(cx) * 2.
    }

    /// A large card or a sheet: 16px.
    pub fn xxl(cx: &App) -> Pixels {
        base(cx) * 8. / 3.
    }

    /// A container: a card, a popover, a panel. The theme's
    /// [`crate::Theme::radius_lg`] (10px by default), or square when the
    /// theme's radius is 0.
    pub fn container(cx: &App) -> Pixels {
        if base(cx) == gpui::px(0.) {
            gpui::px(0.)
        } else {
            cx.theme().radius_lg
        }
    }

    /// As round as the shape allows: a circle or a pill. Square when the
    /// theme is. See [`crate::Theme::radius_full`].
    pub fn full(cx: &App) -> Pixels {
        cx.theme().radius_full()
    }
}

/// Eases `id`'s hover from 0 (at rest) to 1 (under the pointer) over the
/// theme's fast duration, so fills, rings and ink fade instead of snapping.
///
/// `hovered` is the state now; the returned value trails it. Under reduced
/// motion the value jumps.
pub fn hover_fade(
    id: impl Into<ElementId>,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    fade_for(id, hovered, cx.theme().motion.duration_fast, window, cx)
}

/// Ease a boolean state over an explicit duration using the shared motion
/// policy, including interrupted transitions and reduced motion.
pub fn fade_for(
    id: impl Into<ElementId>,
    active: bool,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    // The browser's plain `ease`, which is what a hover colour change rides on.
    let ease = Easing::cubic_bezier(0.25, 0.1, 0.25, 1.0).unwrap_or(Easing::Linear);
    let policy = Transition::new(duration).easing(ease);
    transition(
        ElementId::NamedChild(std::sync::Arc::new(id.into()), "hover-fade".into()),
        if active { 1.0_f32 } else { 0.0 },
        policy,
        window,
        cx,
    )
}

/// An `on_hover` listener from [`tracked_hover`].
pub type HoverListener = Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

/// Tracks whether the pointer is over `id` and eases it with [`hover_fade`].
///
/// Returns the eased value and the listener to hand to the element's
/// `on_hover`. While `enabled` is false the value rests at 0.
pub fn tracked_hover(
    id: impl Into<ElementId>,
    enabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> (f32, HoverListener) {
    tracked_hover_for(id, enabled, cx.theme().motion.duration_fast, window, cx)
}

/// Track hover with the same easing and duration as a related state change.
pub fn tracked_hover_for(
    id: impl Into<ElementId>,
    enabled: bool,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) -> (f32, HoverListener) {
    let id = std::sync::Arc::new(id.into());
    let state = window.use_keyed_state(
        ElementId::NamedChild(id.clone(), "hovered".into()),
        cx,
        |_, _| false,
    );
    let hovered = enabled && *state.read(cx);
    let fade = fade_for(
        ElementId::NamedChild(id, "tracked".into()),
        hovered,
        duration,
        window,
        cx,
    );
    let listener = move |hovered: &bool, window: &mut Window, cx: &mut App| {
        let hovered = *hovered;
        state.update(cx, |state, cx| {
            if *state != hovered {
                *state = hovered;
                cx.notify();
            }
        });
        window.refresh();
    };
    (fade, Box::new(listener))
}

/// A fill eased toward its hover fill. A gradient cannot be mixed, so it
/// switches halfway.
pub(crate) fn mix_fills(from: Background, to: Background, t: f32) -> Background {
    match (from.as_solid(), to.as_solid()) {
        (Some(from), Some(to)) => mix(from, to, t).into(),
        _ if t >= 0.5 => to,
        _ => from,
    }
}

/// Mixes two colours for a fade.
pub fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    if t <= 0. {
        return from;
    }
    if t >= 1. {
        return to;
    }
    // Interpolate through a transparent end without dragging the hue to red.
    let (fh, fs, fl) = if from.a == 0. {
        (to.h, to.s, to.l)
    } else {
        (from.h, from.s, from.l)
    };
    let (th, ts, tl) = if to.a == 0. {
        (from.h, from.s, from.l)
    } else {
        (to.h, to.s, to.l)
    };
    hsla(
        fh + (th - fh) * t,
        fs + (ts - fs) * t,
        fl + (tl - fl) * t,
        from.a + (to.a - from.a) * t,
    )
}

/// Mixes two shadow stacks layer by layer. Stacks of different lengths take
/// the longer one's extra layers faded in or out.
pub fn mix_shadows(from: &[BoxShadow], to: &[BoxShadow], t: f32) -> Vec<BoxShadow> {
    let n = from.len().max(to.len());
    // `ix` stays below the longer stack's length, so one side always has a
    // layer; `filter_map` just keeps that out of a panic.
    (0..n)
        .filter_map(|ix| {
            let a = from.get(ix);
            let b = to.get(ix);
            Some(match (a, b) {
                (Some(a), Some(b)) => BoxShadow {
                    color: mix(a.color, b.color, t),
                    offset: point(
                        a.offset.x + (b.offset.x - a.offset.x) * t,
                        a.offset.y + (b.offset.y - a.offset.y) * t,
                    ),
                    blur_radius: a.blur_radius + (b.blur_radius - a.blur_radius) * t,
                    spread_radius: a.spread_radius + (b.spread_radius - a.spread_radius) * t,
                    inset: a.inset,
                },
                (Some(a), None) => BoxShadow {
                    color: a.color.alpha(a.color.a * (1. - t)),
                    ..a.clone()
                },
                (None, Some(b)) => BoxShadow {
                    color: b.color.alpha(b.color.a * t),
                    ..b.clone()
                },
                (None, None) => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role_of(mut el: gpui::Div) -> (f32, f32, Option<FontWeight>) {
        let text = el.style().text.clone();
        let size = match text.font_size {
            Some(gpui::AbsoluteLength::Pixels(p)) => f32::from(p),
            other => panic!("a size in pixels, not {other:?}"),
        };
        let line = match text.line_height {
            Some(gpui::DefiniteLength::Absolute(gpui::AbsoluteLength::Pixels(p))) => f32::from(p),
            other => panic!("a line height in pixels, not {other:?}"),
        };
        (size, line, text.font_weight)
    }

    #[test]
    fn inset_corners_follow_the_child_and_square_themes() {
        use super::{corner, spacing};
        assert_eq!(corner::outer(px(16.), spacing::CHIP), px(20.));
        assert_eq!(corner::inner(px(20.), spacing::CHIP), px(16.));
        assert_eq!(corner::outer(px(0.), spacing::ROW), px(0.));
        assert_eq!(corner::inner(px(2.), spacing::PANEL), px(0.));
        assert_eq!(corner::outer(px(8.), px(-1.)), px(8.));
        assert_eq!(corner::inner(px(8.), px(-1.)), px(8.));
    }

    #[test]
    fn heading_roles_step_up_in_size_at_one_weight() {
        let semibold = Some(FontWeight::SEMIBOLD);
        let headings = [
            (
                "text_heading_small",
                role_of(gpui::div().text_heading_small()),
                (15., 22.),
            ),
            (
                "text_sheet_title",
                role_of(gpui::div().text_sheet_title()),
                (16., 24.),
            ),
            (
                "text_subheading",
                role_of(gpui::div().text_subheading()),
                (18., 26.),
            ),
            (
                "text_step_title",
                role_of(gpui::div().text_step_title()),
                (20., 28.),
            ),
            (
                "text_heading",
                role_of(gpui::div().text_heading()),
                (24., 32.),
            ),
            (
                "text_display",
                role_of(gpui::div().text_display()),
                (32., 40.),
            ),
        ];
        for (name, (size, line, weight), want) in headings {
            assert_eq!((size, line), want, "{name}'s size and line");
            assert_eq!(weight, semibold, "{name}'s weight");
        }
    }

    #[test]
    fn reading_roles_leave_the_weight_alone() {
        assert_eq!(role_of(gpui::div().text_lead()), (15., 24., None));
        assert_eq!(role_of(gpui::div().text_body_large()), (14., 20., None));
        for kept in [
            role_of(gpui::div().font_weight(FontWeight::MEDIUM).text_lead()),
            role_of(
                gpui::div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_body_large(),
            ),
        ] {
            assert_eq!(kept.2, Some(FontWeight::MEDIUM));
        }
    }

    #[test]
    fn mixing_reaches_both_ends() {
        let a = hsla(0., 0., 0., 0.06);
        let b = hsla(0., 0., 0., 0.10);
        assert_eq!(mix(a, b, 0.), a);
        assert_eq!(mix(a, b, 1.), b);
        assert!((mix(a, b, 0.5).a - 0.08).abs() < 1e-6);
    }

    #[test]
    fn a_fade_through_transparent_keeps_the_colour() {
        let clear = hsla(0., 0., 0., 0.);
        let blue = hsla(0.6, 0.8, 0.5, 1.);
        let half = mix(clear, blue, 0.5);
        assert_eq!(half.h, blue.h);
        assert!((half.a - 0.5).abs() < 1e-6);
    }

    #[test]
    fn shadow_stacks_of_different_lengths_fade_the_extra_layer() {
        let one = vec![ring(0.5, hsla(0., 0., 0., 0.06))];
        let two = vec![
            ring(0.5, hsla(0., 0., 0., 0.10)),
            layer(1., 2., 0., hsla(0., 0., 0., 0.05)),
        ];
        let mid = mix_shadows(&one, &two, 0.5);
        assert_eq!(mid.len(), 2);
        assert!((mid[1].color.a - 0.025).abs() < 1e-6);
    }

    #[test]
    fn css_blur_is_halved() {
        assert_eq!(layer(1., 2., 0., hsla(0., 0., 0., 1.)).blur_radius, px(1.));
    }

    fn luminance(c: gpui::Rgba) -> f32 {
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    /// `top` laid over the solid `under`.
    fn over(top: Hsla, under: gpui::Rgba) -> gpui::Rgba {
        let t = top.to_rgb();
        let mix = |a: f32, b: f32| a * top.a + b * (1. - top.a);
        gpui::Rgba {
            r: mix(t.r, under.r),
            g: mix(t.g, under.g),
            b: mix(t.b, under.b),
            a: 1.,
        }
    }

    /// The contrast of `ink` laid over the solid `under`.
    fn contrast(ink: Hsla, under: gpui::Rgba) -> f32 {
        let (a, b) = (luminance(over(ink, under)), luminance(under));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Placeholders sit a step under hint text in either mode, so they never
    /// read as a value.
    #[gpui::test]
    fn placeholders_are_lighter_than_hints(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        for mode in [crate::ThemeMode::Light, crate::ThemeMode::Dark] {
            cx.update(|cx| {
                crate::Theme::change(mode, None, cx);
                let page = cx.theme().background.to_rgb();
                let (quiet, hint) = (
                    contrast(ink::placeholder(cx), page),
                    contrast(ink::subtle(cx), page),
                );
                assert!(quiet < hint - 0.1, "{mode:?}: {quiet:.2} vs {hint:.2}");
            });
        }
    }

    /// Placeholders, counters and time stamps still read at 4.5:1 on the
    /// page and on a field, in light and in dark.
    #[gpui::test]
    fn the_quietest_text_still_reads(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        for mode in [crate::ThemeMode::Light, crate::ThemeMode::Dark] {
            cx.update(|cx| {
                crate::Theme::change(mode, None, cx);
                let page = cx.theme().background.to_rgb();
                let field = over(cx.theme().input_background(), page);
                for (name, ink) in [
                    ("placeholder", ink::placeholder(cx)),
                    ("faint", ink::faint(cx)),
                ] {
                    for (under_name, under) in [("page", page), ("field", field)] {
                        let ratio = contrast(ink, under);
                        assert!(
                            ratio >= 4.5,
                            "{name} on the {under_name} in {mode:?} reads at {ratio:.2}:1"
                        );
                    }
                }
            });
        }
    }

    /// Status words read at 4.5:1 on the washes of their own colour that
    /// soft buttons, tags and badges lay on the page or a sidebar.
    #[gpui::test]
    fn status_ink_reads_on_its_own_tint(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        cx.update(|cx| {
            crate::Theme::change(crate::ThemeMode::Light, None, cx);
            let theme = cx.theme();
            let page = theme.background.to_rgb();
            let side = gpui::rgb(0xf7f7f7);
            for (name, ink, grounds) in [
                ("danger", theme.danger, [(0.2, page), (0.2, side)]),
                ("success", theme.success, [(0.15, page), (0.1, side)]),
                ("warning", theme.warning, [(0.16, page), (0., side)]),
                ("info", theme.info, [(0.12, page), (0.1, page)]),
            ] {
                for (alpha, under) in grounds {
                    let ratio = contrast(ink, over(ink.alpha(alpha), under));
                    assert!(ratio >= 4.5, "{name} at {alpha} reads at {ratio:.2}:1");
                }
            }
        });
    }

    /// Muted words still read at 4.5:1 on a chip or a highlighted row.
    #[gpui::test]
    fn muted_ink_reads_on_chips_and_highlights(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        for (mode, grounds) in [
            (crate::ThemeMode::Light, [0xf2f2f2, 0xf7f7f7]),
            (crate::ThemeMode::Dark, [0x252526, 0x28282b]),
        ] {
            cx.update(|cx| {
                crate::Theme::change(mode, None, cx);
                for ground in grounds {
                    let ratio = contrast(cx.theme().muted_foreground, gpui::rgb(ground));
                    assert!(ratio >= 4.5, "{mode:?} on #{ground:06x}: {ratio:.2}:1");
                }
            });
        }
    }

    #[gpui::test]
    fn an_invalid_field_firms_its_red_ring_with_the_caret_in_it(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        cx.update(|cx| {
            let red = cx.theme().red;
            let rest = surface::field_for(0., false, true, false, cx);
            let focus = surface::field_for(0., true, true, false, cx);
            assert_eq!(rest[0].color, red.alpha(0.55));
            assert_eq!(focus[0].color, red.alpha(0.8));
        });
    }

    #[gpui::test]
    fn a_tray_is_a_faint_wash_in_either_mode(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        cx.update(|cx| {
            assert_eq!(ink::tray(cx), gpui::hsla(0., 0., 0., 0.02));
            crate::Theme::change(crate::ThemeMode::Dark, None, cx);
            assert_eq!(ink::tray(cx), gpui::hsla(0., 0., 1., 0.03));
        });
    }

    #[gpui::test]
    fn corners_follow_the_theme_radius(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        cx.update(|cx| {
            let steps = |cx: &App| {
                [
                    corner::hair(cx),
                    corner::xs(cx),
                    corner::sm(cx),
                    corner::md(cx),
                    corner::lg(cx),
                    corner::xl(cx),
                    corner::xxl(cx),
                ]
            };
            assert_eq!(cx.theme().radius, px(6.));
            assert_eq!(corner::container(cx), cx.theme().radius_lg);
            assert_eq!(
                steps(cx),
                [1., 2., 4., 6., 8., 12., 16.].map(px),
                "the default theme keeps the common corners exact"
            );

            crate::Theme::global_mut(cx).radius = px(9.);
            assert_eq!(steps(cx), [1.5, 3., 6., 9., 12., 18., 24.].map(px));

            crate::Theme::global_mut(cx).radius = px(0.);
            assert!(steps(cx).iter().all(|r| *r == px(0.)));
            assert_eq!(corner::full(cx), px(0.), "a square theme squares pills too");
            assert_eq!(
                corner::container(cx),
                px(0.),
                "a square theme squares containers too"
            );
        });
    }
}
