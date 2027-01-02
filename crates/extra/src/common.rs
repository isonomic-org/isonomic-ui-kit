// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pieces shared by the components in this crate.

use std::time::Duration;

use isonomic_ui::base::{Easing, Transition};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Colorize as _, Icon, TextRole as _, ThemeStyled as _, h_flex, look,
    skeleton::Skeleton,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Div, ElementId, Entity,
    FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement as _, PathBuilder, Pixels,
    Point, SharedString, StatefulInteractiveElement, Styled, Window, div, point,
    prelude::FluentBuilder as _, px,
};

/// The meaning a status carries, resolved to theme colors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    /// No particular meaning.
    #[default]
    Neutral,
    /// Informational, in progress.
    Info,
    /// Good, finished, safe.
    Success,
    /// Needs attention.
    Warning,
    /// Bad, failed, destructive.
    Danger,
}

impl Tone {
    /// Color for text and icons in this tone.
    pub fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Tone::Neutral => theme.muted_foreground,
            Tone::Info => theme.info,
            Tone::Success => theme.success,
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
        }
    }

    /// Soft fill to sit behind content in this tone.
    pub fn tint(self, cx: &App) -> Hsla {
        match self {
            Tone::Neutral => cx.theme().muted,
            _ => self.color(cx).opacity(0.12),
        }
    }
}

/// Use the strongest row tint to keep a stable text color from rest
/// through hover and press. Pass a clear fill for a plain pressable row.
pub(crate) fn held_surface(background: Hsla, resting: Hsla, cx: &App) -> Hsla {
    let (_, held) = isonomic_ui::component::press_fills(resting, cx);
    background.blend(held)
}

/// A stable secondary label for a neutral control, including a selected
/// row under the pointer. Account for both the resting tint and the press.
pub(crate) fn control_label(ink: Hsla, cx: &App) -> Hsla {
    let fill = held_surface(cx.theme().background, look::ink::wash_strong(cx), cx);
    readable(ink, fill, cx)
}

/// Keep a passing label unchanged. For a tinted label, pass its fill
/// or the fully composited surface if it also sits on a tinted row.
pub(crate) fn readable(ink: Hsla, fill: Hsla, cx: &App) -> Hsla {
    let surface = cx.theme().background.blend(fill);
    let base = surface.blend(ink);
    let ground = display_color(surface);
    let contrast =
        |color| crate::contrast_color_picker::contrast_ratio(display_color(color), ground);
    if contrast(base) >= 4.5 {
        return ink;
    }

    // Preserve the hue by mixing in RGB. Leave some headroom for the
    // rounding of translucent layers as the renderer composites them.
    // Search toward the surface's lightness extreme with the better ratio.
    let dark = surface.darken(1.);
    let light = dark.invert_l();
    let end = if contrast(dark) >= contrast(light) {
        dark
    } else {
        light
    };
    let target = contrast(end).min(4.95);
    let (mut low, mut high) = (0., 1.);
    for _ in 0..8 {
        let mid = (low + high) / 2.;
        if contrast(base.blend(end.opacity(mid))) < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    base.blend(end.opacity(high))
}

// Compare the same byte channels that reach the display.
fn display_color(color: Hsla) -> Hsla {
    let mut rgb = color.to_rgb();
    let channel = |v: f32| (v * 255.).round() / 255.;
    rgb.r = channel(rgb.r);
    rgb.g = channel(rgb.g);
    rgb.b = channel(rgb.b);
    rgb.into()
}

/// The pale yellow fill and readable caption of a caution badge such as
/// "Risky" or "Your call". Returns `(fill, ink)`.
pub fn caution_badge(cx: &App) -> (Hsla, Hsla) {
    let fill = cx.theme().yellow.opacity(0.2);
    (fill, readable(caution_mark(cx), fill, cx))
}

/// Keep the amber glyph independent of the caption's contrast correction.
pub(crate) fn caution_mark(cx: &App) -> Hsla {
    let theme = cx.theme();
    isonomic_ui::component::look::mix(theme.warning, theme.yellow, 0.3)
}

/// Shadow of a surface resting on the page: the library's raised surface,
/// a hairline ring and a soft drop.
pub fn resting_shadow(cx: &App) -> Vec<BoxShadow> {
    isonomic_ui::component::look::surface::resting(cx)
}

/// Shadow of a surface lifted under the pointer: the raised surface's hover
/// state.
pub fn lifted_shadow(cx: &App) -> Vec<BoxShadow> {
    isonomic_ui::component::look::surface::resting_hover(cx)
}

/// How far a [`shell`]'s content sits in from its padding edge.
const TRAY_PAD: f32 = 2.;
/// The width of a [`shell`]'s hairline edge, drawn inside its bounds.
const TRAY_EDGE: f32 = 0.5;

/// The corner radius of a tray around a card of radius `inner`: the card
/// sits in by the edge and the padding, so the tray's corners grow by both
/// and the two curves stay parallel.
pub fn tray_radius(inner: Pixels) -> Pixels {
    outer_radius(inner, px(TRAY_PAD), px(TRAY_EDGE))
}

fn outer_radius(inner: Pixels, padding: Pixels, edge: Pixels) -> Pixels {
    inner + padding + edge
}

/// Outer frame of a component built from layers: a quiet tray with a
/// hairline edge, its corners parallel to the card inside (see
/// [`tray_radius`]). Headers and footers sit in the shell's padding,
/// content sits in a [`panel`]. Its corners follow the theme's large radius.
pub fn shell(cx: &App) -> Div {
    tray(cx, px(TRAY_PAD), px(TRAY_EDGE))
}

/// A roomier shell for grouped controls. Keep the outside corners parallel
/// with the panel even when an application changes its spacing scale.
pub(crate) fn inset_shell(cx: &App) -> Div {
    tray(cx, cx.theme().spacing_tokens().sm, px(1.))
}

fn tray(cx: &App, padding: Pixels, edge: Pixels) -> Div {
    let theme = cx.theme();
    div()
        .w_full()
        .p(padding)
        .rounded(outer_radius(theme.radius_lg, padding, edge))
        .border(edge)
        .border_color(look::ink::hairline(cx))
        .bg(look::ink::tray(cx))
}

/// Main content area inside a [`shell`]: a card at the theme's large radius,
/// raised with the resting shadow.
pub fn panel(cx: &App) -> Div {
    div()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().background)
        .shadow(look::surface::resting(cx))
}

/// A [`panel`] split in two: a figure on the left (a small tag, the value and
/// a quiet note) and the chart it sums up on the right. When these
/// columns do not fit, let each use the whole row. The chart needs room
/// for a fortnight of dots or six time labels, including its padding.
pub fn figure_beside(
    tag: impl Into<SharedString>,
    tag_value: Option<(SharedString, Hsla)>,
    value: impl IntoElement,
    note: impl IntoElement,
    chart: impl IntoElement,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    panel(cx).child(
        div()
            .flex()
            .flex_wrap()
            .items_stretch()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_basis(px(164.))
                    .flex_grow(1.)
                    .min_w_0()
                    .justify_center()
                    .items_start()
                    .gap_1()
                    .px_4()
                    .py_4()
                    .border_r_1()
                    .border_color(look::ink::hairline(cx))
                    .child(
                        h_flex()
                            .gap_1()
                            .mb_1()
                            .h(px(22.))
                            .px_2()
                            .rounded(corner::md(cx))
                            .border_1()
                            .border_color(look::ink::hairline(cx))
                            .bg(theme.background)
                            .text_eyebrow()
                            .child(tag.into())
                            .children(tag_value.map(|(value, color)| {
                                h_flex()
                                    .gap_1()
                                    .child(div().text_color(theme.muted_foreground).child("\u{b7}"))
                                    .child(div().text_color(color).child(value))
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(18.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .child(value),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(theme.muted_foreground)
                            .child(note),
                    ),
            )
            .child(
                div()
                    .flex_basis(px(300.))
                    .flex_grow(4.)
                    .min_w_0()
                    .p_4()
                    .child(chart),
            ),
    )
}

/// One level deeper than a [`panel`]: code, payloads, details.
pub fn inset(cx: &App) -> Div {
    div()
        .rounded(cx.theme().radius)
        .bg(look::ink::wash_strong(cx))
}

/// An icon in a tinted square, 28px with a 16px icon.
pub fn icon_tile(icon: impl Into<Icon>, cx: &App) -> Div {
    let icon: Icon = icon.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(cx.theme().radius + px(2.))
        .bg(look::ink::wash_strong(cx))
        .text_color(look::ink::icon(cx))
        .child(icon.size(px(16.)))
}

/// An [`icon_tile`] raised on the card colour, for a header that sits on a
/// tray, so the mark stands up off it.
pub fn raised_icon_tile(icon: impl Into<Icon>, cx: &App) -> Div {
    icon_tile(icon, cx)
        .bg(cx.theme().background)
        .shadow(look::surface::resting(cx))
}

/// Data headers pair a compact title with a trailing action. Use the
/// same type scale even when the action is absent.
pub(crate) fn shell_action_title(title: SharedString) -> Div {
    div().text_action_title().truncate().child(title)
}

/// The trailing navigation action used by data cards. Keep the label,
/// target height and arrow together regardless of the chart in the body.
pub(crate) fn shell_action(
    id: ElementId,
    label: SharedString,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> isonomic_ui::component::button::Button {
    isonomic_ui::component::button::Button::new(id)
        .outline()
        .label(label)
        .on_click(move |_, window, cx| action(window, cx))
        .child(Icon::new(isonomic_ui::assets::IconName::ArrowRight).size(px(14.)))
}

/// Header row of a [`shell`]: an optional icon tile, a title over a quieter
/// line, and whatever belongs at the far end.
pub fn shell_header(
    icon: Option<Icon>,
    title: impl IntoElement,
    subtitle: Option<AnyElement>,
    aside: Option<AnyElement>,
    cx: &App,
) -> Div {
    shell_header_with_tile(
        icon.map(|icon| icon_tile(icon, cx)),
        title,
        subtitle,
        aside,
        cx,
    )
}

/// A [`shell_header`] that leads with a tile of its own, such as a
/// [`raised_icon_tile`].
pub fn shell_header_with_tile(
    tile: Option<Div>,
    title: impl IntoElement,
    subtitle: Option<AnyElement>,
    aside: Option<AnyElement>,
    cx: &App,
) -> Div {
    let quiet = cx.theme().muted_foreground;
    let no_icon = tile.is_none();
    h_flex()
        .gap_3()
        .pl(px(10.))
        .pr(px(18.))
        .pt(px(10.))
        .pb_3()
        .when_some(tile, |this, tile| this.child(tile))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(no_icon, |this| this.pl_2())
                .child(div().truncate().text_title().child(title))
                .when_some(subtitle, |this, subtitle| {
                    this.child(
                        div()
                            .truncate()
                            .text_body()
                            .text_color(quiet)
                            .child(subtitle),
                    )
                }),
        )
        .when_some(aside, |this, aside| {
            this.child(h_flex().flex_none().gap_2().child(aside))
        })
}

/// The reference's ease-out for heights, turns and strokes.
pub fn ease_out() -> Easing {
    Easing::cubic_bezier(0.22, 1.0, 0.36, 1.0).unwrap_or(Easing::Linear)
}

/// The plain `ease` curve fills, fades and hovers ride on.
pub fn ease() -> Easing {
    Easing::cubic_bezier(0.25, 0.1, 0.25, 1.0).unwrap_or(Easing::Linear)
}

pub fn over(ms: u64, easing: Easing) -> Transition {
    Transition::new(Duration::from_millis(ms)).easing(easing)
}

/// The tick in a 20px box, drawn up to `drawn` (0 to 1) of its length.
pub fn paint_tick(bounds: Bounds<Pixels>, drawn: f32, color: Hsla, window: &mut Window) {
    if drawn <= 0.01 {
        return;
    }
    let unit = bounds.size.width / 20.;
    let at = |x: f32, y: f32| point(bounds.origin.x + unit * x, bounds.origin.y + unit * y);
    let (a, b, c): ((f32, f32), (f32, f32), (f32, f32)) = ((5.5, 10.5), (8.5, 13.5), (14.5, 6.5));
    let first = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let second = ((c.0 - b.0).powi(2) + (c.1 - b.1).powi(2)).sqrt();
    let length = (first + second) * drawn.clamp(0., 1.);
    let mut line = PathBuilder::stroke(unit * 1.75);
    line.move_to(at(a.0, a.1));
    if length <= first {
        let t = length / first;
        line.line_to(at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
    } else {
        let t = (length - first) / second;
        line.line_to(at(b.0, b.1));
        line.line_to(at(b.0 + (c.0 - b.0) * t, b.1 + (c.1 - b.1) * t));
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}

/// Makes a plain part a Tab stop with the library's 2px focus ring, shown for
/// keyboard focus only. Enter and Space then press it as a click would.
pub trait KeyStopExt: InteractiveElement + StatefulInteractiveElement + Styled + Sized {
    /// The ring sits just outside the part: for a free-standing chip or card.
    fn key_stop(self, cx: &App) -> Self {
        let ring = focus_ring_shadow(false, cx);
        self.tab_index(0)
            .focus_visible(move |style| style.shadow(vec![ring]))
    }

    /// The ring sits inside the part: for a row, or a part whose parent clips.
    fn key_stop_inside(self, cx: &App) -> Self {
        let ring = focus_ring_shadow(true, cx);
        self.tab_index(0)
            .focus_visible(move |style| style.shadow(vec![ring]))
    }

    /// Inset focus on a filled control. Keep the ring visible against the
    /// control's own surface, which may be lighter or darker than the panel.
    fn key_stop_inside_on(self, surface: Hsla, cx: &App) -> Self {
        let mut ring = focus_ring_shadow(true, cx);
        ring.color = readable(ring.color, surface, cx);
        self.tab_index(0)
            .focus_visible(move |style| style.shadow(vec![ring]))
    }
}

impl<T: InteractiveElement + StatefulInteractiveElement + Styled> KeyStopExt for T {}

/// The focus ring as a shadow, so showing it never moves the content.
pub fn focus_ring_shadow(inside: bool, cx: &App) -> BoxShadow {
    BoxShadow {
        color: cx.theme().ring,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: inside,
    }
}

/// Whether the pointer is over `id`, kept between frames.
pub fn hover_state(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<bool> {
    window.use_keyed_state(id, cx, |_, _| false)
}

pub fn track_hover(state: Entity<bool>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    move |hovered, window, cx| {
        let hovered = *hovered;
        state.update(cx, |state, cx| {
            if *state != hovered {
                *state = hovered;
                cx.notify();
            }
        });
        window.refresh();
    }
}

/// The hover wash at `fade` of its strength, for a quiet row, chip or icon
/// button whose hover is eased with `look::tracked_hover` instead of
/// snapping. Set it before any selected fill, so the selected fill wins.
pub fn hover_wash(fade: f32, cx: &App) -> Hsla {
    faded(look::ink::wash(cx), fade)
}

/// The stronger hover wash at `fade` of its strength, for a row on a plain
/// surface, where the light wash is too faint to see.
pub fn hover_wash_strong(fade: f32, cx: &App) -> Hsla {
    faded(look::ink::wash_strong(cx), fade)
}

/// `color` let in by an eased hover: clear at 0, itself at 1.
pub fn faded(color: Hsla, fade: f32) -> Hsla {
    color.alpha(color.a * fade.clamp(0., 1.))
}

/// Eased hovers for a run of parts of `id` (rows, chips, segments), one per
/// item of `enabled`, named `<part>-<index>`. Take each with `Option::take`
/// while building the part. Call before borrowing the theme.
pub fn tracked_hovers(
    id: &ElementId,
    part: &str,
    enabled: impl IntoIterator<Item = bool>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Option<(f32, look::HoverListener)>> {
    enabled
        .into_iter()
        .enumerate()
        .map(|(ix, enabled)| {
            Some(look::tracked_hover(
                ElementId::NamedChild(id.clone().into(), format!("{part}-{ix}").into()),
                enabled,
                window,
                cx,
            ))
        })
        .collect()
}

/// A progress ring: a faint track with an arc drawn over it for `share`
/// (0 to 1), clockwise from twelve o'clock.
pub fn paint_progress_ring(
    bounds: Bounds<Pixels>,
    share: f32,
    width: f32,
    track: Hsla,
    color: Hsla,
    window: &mut Window,
) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let radius = (bounds.size.width.min(bounds.size.height).to_f64() as f32 - width) / 2.;
    let (x, y) = (
        bounds.center().x.to_f64() as f32,
        bounds.center().y.to_f64() as f32,
    );
    let mut arc = |share: f32, color: Hsla| {
        let steps = ((share * 64.).ceil() as usize).max(2);
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|step| {
                let angle = share * TAU * step as f32 / steps as f32 - FRAC_PI_2;
                (x + radius * angle.cos(), y + radius * angle.sin())
            })
            .collect();
        wire_stroke(&points, width, color, window);
    };
    arc(1., track);
    let share = share.clamp(0., 1.);
    if share > 0. {
        arc(share, color);
    }
}

/// A small progress ring: a thin edge with a wedge filled up to `share`
/// (0 to 1), starting at twelve o'clock.
pub fn paint_share_ring(bounds: Bounds<Pixels>, share: f32, color: Hsla, window: &mut Window) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let d = bounds.size.width.min(bounds.size.height);
    let center = bounds.center();
    let at = |r: Pixels, angle: f32| point(center.x + r * angle.cos(), center.y + r * angle.sin());
    let edge_width = d * 0.15;
    let outer = d / 2. - edge_width / 2.;
    let mut edge = PathBuilder::stroke(edge_width);
    edge.move_to(at(outer, 0.));
    for step in 1..=48 {
        edge.line_to(at(outer, step as f32 / 48. * TAU));
    }
    if let Ok(path) = edge.build() {
        window.paint_path(path, color);
    }
    let share = share.clamp(0., 1.);
    if share <= 0. {
        return;
    }
    let inner = d / 2. - edge_width * 1.8;
    let steps = ((share * 48.).ceil() as usize).max(2);
    let mut points = vec![center];
    for step in 0..=steps {
        points.push(at(
            inner,
            -FRAC_PI_2 + share * TAU * step as f32 / steps as f32,
        ));
    }
    let mut wedge = PathBuilder::fill();
    wedge.add_polygon(&points, true);
    if let Ok(path) = wedge.build() {
        window.paint_path(path, color);
    }
}

/// Which of an agent's nine pixels are lit. Always at least four, and always
/// the same for the same name.
pub fn pixel_pattern(name: &str) -> [bool; 9] {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    let mut bits = (hash ^ (hash >> 9) ^ (hash >> 18)) & 0x1ff;
    if bits.count_ones() < 4 {
        bits |= 0b010_111_010;
    }
    std::array::from_fn(|i| bits & (1 << i) != 0)
}

/// An agent's mark: nine pixels in its colour, lit in the pattern its name
/// gives. While it works the lit pixels twinkle in turn and the unlit ones
/// show faintly; reduced motion (`still`) keeps them steady. `cell` is the
/// size of one pixel; the gap is half of it.
pub fn pixel_mark(
    id: ElementId,
    name: &str,
    color: Hsla,
    busy: bool,
    still: bool,
    cell: f32,
) -> AnyElement {
    let pattern = pixel_pattern(name);
    let cells = pattern
        .iter()
        .enumerate()
        .map(|(i, on)| {
            let dot = div()
                .size(px(cell))
                .rounded(px(cell / 4.))
                .bg(color)
                .opacity(match (on, busy) {
                    (true, _) => 1.,
                    (false, true) => 0.16,
                    (false, false) => 0.,
                });
            if *on && busy && !still {
                // A diagonal wave: each pixel starts at its own point.
                let phase = ((i % 3 + i / 3) as f32) / 6.;
                dot.with_animation(
                    ElementId::NamedInteger(format!("{id:?}-px").into(), i as u64),
                    Animation::new(Duration::from_millis(1200)).repeat(),
                    move |this, t| {
                        let t = (t + phase).fract();
                        let wave = 0.5 + 0.5 * (t * std::f32::consts::TAU).cos();
                        this.opacity(0.2 + 0.8 * wave)
                    },
                )
                .into_any_element()
            } else {
                dot.into_any_element()
            }
        })
        .collect::<Vec<_>>();
    nine_cells(cells, cell)
}

/// A plain mark of nine round dots in `color`, every one lit: the badge a
/// product or a run shows before its name. `cell` is one dot's size.
pub fn dot_grid_mark(color: Hsla, cell: f32, cx: &App) -> AnyElement {
    let cells = (0..9)
        .map(|_| {
            div()
                .size(px(cell))
                .rounded_full_style(cx)
                .bg(color)
                .into_any_element()
        })
        .collect();
    nine_cells(cells, cell)
}

/// Lay nine cells out three by three, half a cell apart.
fn nine_cells(cells: Vec<AnyElement>, cell: f32) -> AnyElement {
    let gap = cell / 2.;
    let mut cells = cells.into_iter();
    let side = cell * 3. + gap * 2.;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .size(px(side + cell * 4. / 3.))
        .items_center()
        .justify_center()
        .gap(px(gap))
        .children((0..3).map(|_| {
            h_flex()
                .gap(px(gap))
                .children(cells.by_ref().take(3).collect::<Vec<_>>())
        }))
        .into_any_element()
}

// Connectors: soft lines between cards, with a hollow dot at each end and a
// light that runs along the one in use.

/// Replace each corner of a line with a quarter-round of radius `r`.
pub fn round_corners(points: &[(f32, f32)], r: f32) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for w in points.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let len = |p: (f32, f32), q: (f32, f32)| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt();
        let (l1, l2) = (len(a, b), len(b, c));
        let r = r.min(l1 / 2.).min(l2 / 2.);
        if r <= 0.01 {
            out.push(b);
            continue;
        }
        let toward = |p: (f32, f32), q: (f32, f32), d: f32, l: f32| {
            (p.0 + (q.0 - p.0) * d / l, p.1 + (q.1 - p.1) * d / l)
        };
        let start = toward(b, a, r, l1);
        let end = toward(b, c, r, l2);
        // A quadratic curve through the corner reads as a quarter-round.
        for i in 0..=6 {
            let t = i as f32 / 6.;
            let u = 1. - t;
            out.push((
                u * u * start.0 + 2. * u * t * b.0 + t * t * end.0,
                u * u * start.1 + 2. * u * t * b.1 + t * t * end.1,
            ));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// The stretch of a line between two shares of its length.
pub fn stretch(points: &[(f32, f32)], from: f32, to: f32) -> Vec<(f32, f32)> {
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|p| ((p[1].0 - p[0].0).powi(2) + (p[1].1 - p[0].1).powi(2)).sqrt())
        .collect();
    let total: f32 = lengths.iter().sum();
    if total <= 0. || points.len() < 2 {
        return Vec::new();
    }
    let (from, to) = (from.clamp(0., 1.) * total, to.clamp(0., 1.) * total);
    if to <= from {
        return Vec::new();
    }
    let at = |d: f32| {
        let mut left = d;
        for (i, l) in lengths.iter().enumerate() {
            if left <= *l || i == lengths.len() - 1 {
                let t = if *l > 0. { (left / l).min(1.) } else { 0. };
                let (a, b) = (points[i], points[i + 1]);
                return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            }
            left -= l;
        }
        points[points.len() - 1]
    };
    let mut out = vec![at(from)];
    let mut walked = 0.;
    for (i, l) in lengths.iter().enumerate() {
        walked += l;
        if walked > from && walked < to {
            out.push(points[i + 1]);
        }
    }
    out.push(at(to));
    out
}

/// Paint a line through these points.
pub fn wire_stroke(points: &[(f32, f32)], width: f32, color: Hsla, window: &mut Window) {
    if points.len() < 2 {
        return;
    }
    let at = |(x, y): (f32, f32)| point(px(x), px(y));
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(points[0]));
    for p in &points[1..] {
        path.line_to(at(*p));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Paint a dashed line through these points: `dash` drawn, then `gap`
/// left out, all the way along, carrying the pattern round the corners.
pub fn dashed_wire(
    points: &[(f32, f32)],
    width: f32,
    (dash, gap): (f32, f32),
    color: Hsla,
    window: &mut Window,
) {
    let total: f32 = points
        .windows(2)
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .sum();
    if points.len() < 2 || total <= 0. || dash <= 0. {
        return;
    }
    let mut walked = 0.;
    while walked < total {
        let piece = stretch(points, walked / total, (walked + dash).min(total) / total);
        wire_stroke(&piece, width, color, window);
        walked += dash + gap.max(0.);
    }
}

/// Smooth a run of chart points into `path` with cubic curves that pass
/// through every point. Each control point keeps its y between its two
/// neighbours, so the curve never overshoots a peak or dips below a floor.
/// The path must already have moved to the first point.
pub fn smooth_through(points: &[(f32, f32)], origin: Point<Pixels>, path: &mut PathBuilder) {
    let at = |(x, y): (f32, f32)| origin + point(px(x), px(y));
    for i in 1..points.len() {
        let (p0, p1) = (points[i - 1], points[i]);
        let before = if i >= 2 { points[i - 2] } else { p0 };
        let after = points.get(i + 1).copied().unwrap_or(p1);
        let lo = p0.1.min(p1.1);
        let hi = p0.1.max(p1.1);
        let c1 = (
            p0.0 + (p1.0 - before.0) / 6.,
            (p0.1 + (p1.1 - before.1) / 6.).clamp(lo, hi),
        );
        let c2 = (
            p1.0 - (after.0 - p0.0) / 6.,
            (p1.1 - (after.1 - p0.1) / 6.).clamp(lo, hi),
        );
        path.cubic_bezier_to(at(p1), at(c1), at(c2));
    }
}

/// A dashed straight line from `from` to `to`, in local coordinates off
/// `origin`.
pub fn dashed_line(
    origin: Point<Pixels>,
    from: (f32, f32),
    to: (f32, f32),
    color: Hsla,
    window: &mut Window,
) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= 0. {
        return;
    }
    let mut walked = 0.;
    while walked < length {
        let end = (walked + 3.).min(length);
        let a = (from.0 + dx * walked / length, from.1 + dy * walked / length);
        let b = (from.0 + dx * end / length, from.1 + dy * end / length);
        let mut dash = PathBuilder::stroke(px(1.));
        dash.move_to(origin + point(px(a.0), px(a.1)));
        dash.line_to(origin + point(px(b.0), px(b.1)));
        if let Ok(path) = dash.build() {
            window.paint_path(path, color);
        }
        walked += 6.;
    }
}

/// A hollow dot at the end of a connector.
pub fn wire_port((x, y): (f32, f32), fill: Hsla, ring: Hsla, window: &mut Window) {
    use std::f32::consts::TAU;
    let around = |r: f32, s: usize| {
        let a = s as f32 / 24. * TAU;
        point(px(x + r * a.cos()), px(y + r * a.sin()))
    };
    let mut dot = PathBuilder::fill();
    dot.add_polygon(&(0..24).map(|s| around(3.5, s)).collect::<Vec<_>>(), true);
    if let Ok(path) = dot.build() {
        window.paint_path(path, fill);
    }
    let mut edge = PathBuilder::stroke(px(1.5));
    edge.move_to(around(3., 0));
    for s in 1..=24 {
        edge.line_to(around(3., s));
    }
    if let Ok(path) = edge.build() {
        window.paint_path(path, ring);
    }
}

/// How much of a connector the light's tail covers.
const TAIL: f32 = 0.38;

/// The light running along a connector at `t` of its run (0 to 1): full at
/// its front, fading to nothing behind.
pub fn wire_light(points: &[(f32, f32)], t: f32, color: Hsla, window: &mut Window) {
    let head = t * (1. + TAIL);
    let parts = 10;
    for i in 0..parts {
        let a = head - TAIL + TAIL * i as f32 / parts as f32;
        let b = head - TAIL + TAIL * (i + 1) as f32 / parts as f32;
        let seg = stretch(points, a, b);
        let strength = (i + 1) as f32 / parts as f32;
        wire_stroke(&seg, 5., color.opacity(0.18 * strength), window);
        wire_stroke(&seg, 2., color.opacity(strength), window);
    }
}

/// Why an ask card takes no answer any more.
///
/// Lives here, in `isonomic_ui_extra::common`, for every card that asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// The person pressed Skip.
    Skipped,
    /// The person sent a new message instead of answering.
    MovedOn,
    /// Nobody answered before the request's deadline.
    Expired,
    /// The request was taken back before anyone answered, as when its run
    /// was stopped.
    Withdrawn,
}

impl Unanswered {
    /// What moving on does to a card in this state: a skipped card stays
    /// skipped; anything else is moved on from.
    pub fn moved_on(current: Option<Unanswered>, moved_on: bool) -> Option<Unanswered> {
        match (current, moved_on) {
            (Some(Unanswered::Skipped), _) => Some(Unanswered::Skipped),
            (_, true) => Some(Unanswered::MovedOn),
            (_, false) => None,
        }
    }

    /// What the card says in place of its answers.
    pub fn words(self) -> &'static str {
        match self {
            Unanswered::Skipped => "Skipped",
            Unanswered::MovedOn => "Not answered \u{2013} the conversation moved on",
            Unanswered::Expired => "Not answered \u{2013} the time ran out",
            Unanswered::Withdrawn => "Withdrawn \u{2013} the run was stopped",
        }
    }

    /// One word for a heading or a folded row.
    pub fn label(self) -> &'static str {
        match self {
            Unanswered::Skipped => "Skipped",
            Unanswered::MovedOn => "Not answered",
            Unanswered::Expired => "Expired",
            Unanswered::Withdrawn => "Withdrawn",
        }
    }

    /// The icon beside the words. None of them reads as a refusal: only a
    /// person can refuse.
    pub fn icon(self) -> isonomic_ui::assets::IconName {
        use isonomic_ui::assets::IconName;
        match self {
            Unanswered::Skipped | Unanswered::MovedOn => IconName::SkipForward,
            Unanswered::Expired => IconName::Hourglass,
            Unanswered::Withdrawn => IconName::StopOutline,
        }
    }
}

/// The quiet line an ask card shows in place of its answers once it takes
/// none any more.
pub fn unanswered_note(why: Unanswered, cx: &App) -> Div {
    h_flex()
        .gap_1p5()
        .text_caption()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(why.icon()).size(px(14.)).flex_none())
        .child(why.words())
}

/// A line of text in a component drawn while its input is still arriving.
///
/// Known text shows as it is. Text not known yet (`writing` with an empty
/// `text`) is a bar exactly one line of the text style in effect tall, and
/// `share` of the width across, so the component keeps the size it will
/// have once the text lands.
pub fn pending_line(text: impl Into<SharedString>, writing: bool, share: f32) -> AnyElement {
    let text = text.into();
    if !writing || !text.is_empty() {
        return text.into_any_element();
    }
    div()
        .relative()
        .w(isonomic_ui::relative(share.clamp(0.05, 1.)))
        .min_w(px(24.))
        .flex_none()
        // A no-break space gives the bar the line's own height.
        .child("\u{a0}")
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .items_center()
                .child(Skeleton::new().h(isonomic_ui::relative(0.55))),
        )
        .into_any_element()
}

/// The quiet line a frozen ask card shows for the answer it was given: a
/// tick and the answer, read-only.
pub fn answered_note(answer: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .gap_1p5()
        .text_caption()
        .text_color(cx.theme().muted_foreground)
        .child(
            Icon::new(isonomic_ui::assets::IconName::CheckmarkFilled)
                .size(px(14.))
                .flex_none()
                .text_color(cx.theme().success),
        )
        .child(div().min_w_0().child(answer.into()))
}

#[cfg(test)]
mod tests {
    use super::{Tone, reveal_offset, round_corners, stretch, tray_radius};
    use isonomic_ui::px;

    #[test]
    fn reveals_both_edges_without_moving_visible_nodes() {
        assert_eq!(reveal_offset(0., 300., 520., 680.), -380.);
        assert_eq!(reveal_offset(-380., 300., 400., 560.), -380.);
        assert_eq!(reveal_offset(-380., 300., 0., 160.), 0.);
        assert_eq!(reveal_offset(0., 900., 520., 680.), 0.);
    }

    #[test]
    fn a_tray_rounds_parallel_to_the_card_inside() {
        // The card sits 2px in from the padding and 0.5px in from the edge.
        assert_eq!(tray_radius(px(12.)), px(14.5));
        assert_eq!(tray_radius(px(0.)), px(2.5));
    }

    #[test]
    fn tone_defaults_to_neutral() {
        assert_eq!(Tone::default(), Tone::Neutral);
    }

    #[test]
    fn corners_round_and_lines_cut() {
        let line = round_corners(&[(0., 0.), (0., 20.), (20., 20.)], 10.);
        assert_eq!(line.first(), Some(&(0., 0.)));
        assert_eq!(line.last(), Some(&(20., 20.)));
        assert!(line.contains(&(0., 10.)) && line.contains(&(10., 20.)));
        let half = stretch(&[(0., 0.), (0., 10.), (10., 10.)], 0., 0.5);
        assert_eq!(half, vec![(0., 0.), (0., 10.)]);
        let middle = stretch(&[(0., 0.), (20., 0.)], 0.25, 0.75);
        assert_eq!(middle, vec![(5., 0.), (15., 0.)]);
        assert!(stretch(&[(0., 0.), (20., 0.)], -0.4, 0.).is_empty());
    }
}

/// Escape that nothing inside a component took lets go of focus, so the
/// focus ring goes and the next Tab starts again from the top. Put it on the
/// component's outer element, after any Escape handler of its own there: a
/// part that closes, clears or reverts something on Escape stops the key
/// first. It does not stop the key itself,
/// so a dialog or popover around the component still closes.
pub trait EscapeLetsGoExt: InteractiveElement + Sized {
    /// Let go of focus on an Escape that reaches this element.
    fn escape_lets_go(self) -> Self {
        self.on_key_down(|event: &isonomic_ui::KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                window.blur(cx);
            }
        })
    }
}

impl<T: InteractiveElement> EscapeLetsGoExt for T {}

/// The fill of a text field's well. A field shows its hover only as a ring
/// outside its edge, so a field set into a row, a toolbar or a form tints its
/// well as a pressable surface does: the hover tint under the pointer, and
/// the held fill while it has the caret, since pressing a field gives it the
/// caret. `rest` is the well's own fill, clear for a bare field.
pub trait FieldWellExt: StatefulInteractiveElement + Styled + Sized {
    fn field_well(self, rest: Hsla, focused: bool, cx: &App) -> Self {
        use isonomic_ui::component::PressTintExt as _;
        let fill = if focused {
            isonomic_ui::component::press_fills(rest, cx).1
        } else {
            rest
        };
        self.bg(fill).press_tint_on(fill, cx)
    }
}

impl<T: StatefulInteractiveElement + Styled> FieldWellExt for T {}

/// Whether the pointer is held down on an element, kept between frames. Use
/// it where `.active()` cannot show: a focusable control or container takes
/// the press for itself, so the press style of a part inside it never fires.
/// Feed it with [`TrackPressExt::track_press`].
pub fn press_state(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<bool> {
    window.use_keyed_state(id, cx, |_, _| false)
}

/// Keeps a [`press_state`] up to date.
pub trait TrackPressExt: InteractiveElement + Sized {
    fn track_press(self, state: Entity<bool>) -> Self {
        use isonomic_ui::MouseButton::Left;
        self.on_mouse_down(Left, set_press(state.clone(), true))
            .on_mouse_up(Left, set_press(state.clone(), false))
            .on_mouse_up_out(Left, set_press(state, false))
    }
}

impl<T: InteractiveElement> TrackPressExt for T {}

fn set_press<E>(state: Entity<bool>, held: bool) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    move |_, _, cx| {
        state.update(cx, |state, cx| {
            if *state != held {
                *state = held;
                cx.notify();
            }
        })
    }
}

/// Horizontal panning shared by diagrams with keyboard navigation.
#[derive(Default)]
pub(crate) struct DiagramViewport {
    pub scroll: isonomic_ui::ScrollHandle,
    last: std::cell::Cell<Option<(usize, f32, f32, f32)>>,
}

impl DiagramViewport {
    pub fn width(&self) -> f32 {
        self.scroll.bounds().size.width.to_f64() as f32
    }

    /// Recompute geometry after layout, including when animations are disabled.
    pub fn measure(&self) -> impl IntoElement + use<> {
        let scroll = self.scroll.clone();
        let width = self.width();
        isonomic_ui::canvas(
            move |_, window, _| {
                if scroll.bounds().size.width != px(width) {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub fn reveal(&self, target: Option<(usize, f32, f32)>) {
        let width = self.width();
        let next = target.map(|(index, left, right)| (index, left, right, width));
        // Leave manual panning alone between focus or geometry changes.
        if self.last.replace(next) == next {
            return;
        }
        if let Some((_, left, right)) = target
            && width > 0.
        {
            let mut offset = self.scroll.offset();
            offset.x = px(reveal_offset(offset.x.to_f64() as f32, width, left, right));
            self.scroll.set_offset(offset);
        }
    }
}

fn reveal_offset(offset: f32, width: f32, left: f32, right: f32) -> f32 {
    offset.min(width - right).max(-left).min(0.)
}

#[cfg(test)]
mod shell_actions {
    use super::*;
    use isonomic_ui::{Context, Render, test::TestWindowExt as _};
    use std::{cell::Cell, rc::Rc};

    #[isonomic_ui::test]
    fn the_header_action_keeps_its_name_height_and_callback(cx: &mut isonomic_ui::TestAppContext) {
        struct Host(Rc<Cell<usize>>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let calls = self.0.clone();
                h_flex().child(shell_action(
                    "details".into(),
                    "Show details".into(),
                    move |_, _| calls.set(calls.get() + 1),
                ))
            }
        }
        cx.update(isonomic_ui::init);
        let calls = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| Host(calls.clone()));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let button = window.find("details");
            assert_eq!(button.bounds().size.height, px(28.));
            assert_eq!(button.label(), Some("Show details"));
            window.focus_next(cx);
            window.press("enter", cx);
            assert_eq!(calls.get(), 1);
            window.click("details", cx);
            assert_eq!(calls.get(), 2);
        });
    }
}

#[cfg(test)]
mod label_contrast {
    use super::*;
    use crate::contrast_color_picker::contrast_ratio;
    use isonomic_ui::component::{Theme, ThemeMode};

    #[isonomic_ui::test]
    fn caution_badge_keeps_the_fill_and_a_readable_caption(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let theme = cx.theme();
                let (fill, ink) = caution_badge(cx);
                assert_eq!(fill, theme.yellow.opacity(0.2));
                let surface = theme.background.blend(fill);
                let ratio = |color| {
                    contrast_ratio(display_color(surface.blend(color)), display_color(surface))
                };
                assert!(ratio(ink) >= 4.5, "{mode:?} caution badge");
                let original = look::mix(theme.warning, theme.yellow, 0.3);
                assert_eq!(caution_mark(cx), original);
                if ratio(original) >= 4.5 {
                    assert_eq!(ink, original);
                }
            });
        }
    }

    #[isonomic_ui::test]
    fn tinted_labels_read_in_both_themes(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let theme = cx.theme();
                let page = theme.background;
                let row = page.blend(look::ink::wash(cx));
                let tray = page.blend(look::ink::tray(cx));
                let quiet = theme.muted_foreground;
                let alert = theme.warning;
                let (_, held) = isonomic_ui::component::press_fills(look::ink::wash(cx), cx);
                for (ink, fill) in [
                    (theme.info, theme.info.opacity(0.16)),
                    (theme.success, theme.success.opacity(0.16)),
                    (theme.yellow, theme.yellow.opacity(0.1)),
                    (theme.blue, page),
                    (alert, page.blend(held).blend(alert.opacity(0.12))),
                    (alert, row.blend(alert.opacity(0.16))),
                    (quiet, row.blend(look::ink::wash_strong(cx))),
                    (quiet, tray.blend(alert.opacity(0.1))),
                    (alert, tray.blend(alert.opacity(0.15))),
                    (theme.foreground, page),
                ] {
                    let surface = page.blend(fill);
                    let ratio = |ink| {
                        contrast_ratio(display_color(surface.blend(ink)), display_color(surface))
                    };
                    let label = readable(ink, fill, cx);
                    assert!(ratio(label) >= 4.5, "{mode:?} {ink:?} on {surface:?}");
                    if ratio(ink) >= 4.5 {
                        assert_eq!(label, ink);
                    }
                }
            });
        }
    }

    #[isonomic_ui::test]
    fn a_row_label_reads_at_rest_and_through_a_press(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let theme = cx.theme();
                let page = theme.background;
                let clear = cx.theme().transparent;
                let wash = look::ink::wash_strong(cx);
                let quiet = control_label(theme.muted_foreground, cx);
                for resting in [clear, wash] {
                    let (hover, held) = isonomic_ui::component::press_fills(resting, cx);
                    for fill in [resting, hover, held] {
                        let bg = page.blend(fill);
                        assert!(
                            contrast_ratio(display_color(bg.blend(quiet)), display_color(bg))
                                >= 4.5
                        );
                    }
                }
                for (ink, resting, tint) in [
                    (theme.info, page, theme.info.opacity(0.16)),
                    (theme.chart_1, clear, theme.chart_1.opacity(0.12)),
                    (theme.chart_2, clear, theme.chart_2.opacity(0.12)),
                    (theme.chart_3, clear, theme.chart_3.opacity(0.12)),
                    (
                        theme.warning,
                        look::ink::wash(cx),
                        theme.warning.opacity(0.12),
                    ),
                    (theme.chart_2, theme.muted, clear),
                    (theme.chart_2, theme.muted, theme.chart_2.opacity(0.22)),
                ] {
                    let row = held_surface(page, resting, cx);
                    let label = readable(ink, row.blend(tint), cx);
                    let (hover, held) = isonomic_ui::component::press_fills(resting, cx);
                    for fill in [resting, hover, held] {
                        let bg = page.blend(fill).blend(tint);
                        let ratio =
                            contrast_ratio(display_color(bg.blend(label)), display_color(bg));
                        assert!(
                            ratio >= 4.5,
                            "{mode:?} {ink:?} on {bg:?} reads at {ratio:.3}"
                        );
                    }
                }
            });
        }
    }

    #[isonomic_ui::test]
    fn a_mid_tone_uses_the_more_legible_end_of_the_scale(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::component::init);
        cx.update(|cx| {
            for value in 0..=255 {
                let surface = isonomic_ui::hsla(0., 0., value as f32 / 255., 1.);
                let faint = cx.theme().foreground.opacity(0.3);
                let ink = readable(faint, surface, cx);
                let ratio = contrast_ratio(display_color(surface.blend(ink)), surface);
                assert!(ratio >= 4.5, "gray {value} reads at {ratio:.3}");
            }
        });
    }
}
