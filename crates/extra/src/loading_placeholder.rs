// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading placeholder: grey shapes that stand in for content while it loads, shaped like the lines, rows, cards or table it will become.
//!
//! Pick a shape close to what will arrive so the page doesn't jump when it
//! does. A highlight crosses the shapes, stopping when the system asks for
//! less motion. A screen reader hears one "Loading" label, not the shapes.
//!
//! Besides lines, rows, a card and a table there are shapes for an
//! assistant's answer (a mark beside paragraphs of uneven lines), a plain
//! list (icon, title and trailing meta between hairlines) and a row of
//! cards.

use std::time::Duration;

use isonomic_ui::component::{ActiveTheme as _, StyledExt as _, h_flex, look::corner, v_flex};
use isonomic_ui::{
    AnyElement, App, Background, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px, relative,
};

/// What the content will look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderShape {
    /// A paragraph of this many lines.
    Lines(usize),
    /// A round picture beside a title and a line, as in a list of people.
    MediaRow,
    /// A picture above a title and two lines.
    Card,
    /// A table with this many rows and columns.
    Table {
        /// Rows under the header.
        rows: usize,
        /// Columns across.
        columns: usize,
    },
    /// An assistant's answer: a small mark beside this many paragraphs.
    Answer(usize),
    /// A list of this many rows: a small icon, a title over a shorter
    /// line and a trailing meta, divided by hairlines.
    List(usize),
    /// Cards side by side, this many across.
    Cards(usize),
}

/// Widths for an answer's paragraphs, as shares of the full width. Each
/// paragraph runs three or four lines and ends short; the last paragraph is
/// the shortest, as a closing sentence would be.
pub fn answer_line_widths(paragraphs: usize) -> Vec<Vec<f32>> {
    (0..paragraphs)
        .map(|p| {
            let lines = if p + 1 == paragraphs && paragraphs > 1 {
                2
            } else {
                3 + p % 2
            };
            let mut widths = line_widths(lines);
            if let Some(last) = widths.last_mut()
                && lines > 1
            {
                *last = [0.72, 0.58, 0.66][p % 3];
            }
            widths
        })
        .collect()
}

/// Widths for a list row's title and trailing meta, as shares of the row,
/// varied by row so a list doesn't read as a grid.
pub fn list_row_widths(ix: usize) -> (f32, f32) {
    ([0.42, 0.56, 0.36, 0.5][ix % 4], [0.12, 0.08, 0.1][ix % 3])
}

/// Widths for a paragraph's lines, as shares of the full width: uneven, with a short last line.
pub fn line_widths(count: usize) -> Vec<f32> {
    (0..count)
        .map(|ix| {
            if count > 1 && ix + 1 == count {
                0.6
            } else {
                [1.0, 0.94, 0.97, 0.9][ix % 4]
            }
        })
        .collect()
}

/// The original pulse curve for callers animating their own shapes.
pub fn pulse_opacity(delta: f32) -> f32 {
    let wave = 1.0 - (2.0 * delta.clamp(0.0, 1.0) - 1.0).abs();
    0.55 + 0.45 * wave
}

/// Shapes standing in for content.
#[derive(IntoElement)]
pub struct LoadingPlaceholder {
    id: ElementId,
    style: StyleRefinement,
    shape: PlaceholderShape,
    repeat: usize,
    label: SharedString,
    row_inset: Pixels,
}

impl LoadingPlaceholder {
    /// Create a placeholder of one shape.
    pub fn new(id: impl Into<ElementId>, shape: PlaceholderShape) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            shape,
            repeat: 1,
            label: "Loading".into(),
            row_inset: px(0.),
        }
    }

    /// Stack the shape this many times, as for a list.
    pub fn repeat(mut self, count: usize) -> Self {
        self.repeat = count.max(1);
        self
    }

    /// Pad a list's rows on both sides by this much, so its hairlines can
    /// run edge to edge across a card while the shapes stay inset.
    pub fn row_inset(mut self, inset: impl Into<Pixels>) -> Self {
        self.row_inset = inset.into();
        self
    }

    /// Say what is loading, such as "Loading invoices".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
}

impl Styled for LoadingPlaceholder {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

// The loading delay is paid once. The highlight travels one shape width
// on either side of centre during the first 60% of each cycle.
fn motion(elapsed: Duration, still: bool) -> (f32, Option<f32>) {
    if still {
        return (1., None);
    }
    let ms = elapsed.as_millis();
    let fade = (ms.saturating_sub(150).min(300) as f32) / 300.;
    let phase = (ms % 1600) as f32 / 960.;
    let center = (phase < 1.).then(|| 2. * crate::common::ease_out().sample(phase) - 0.5);
    (crate::common::ease().sample(fade), center)
}

// Resolve the paint once per frame for the whole group. Each gradient
// has two stops. Where both sides of the highlight are visible, the
// second layer fades the peak back to the base colour.
struct Sweep<'a> {
    cx: &'a App,
    fill: Background,
    fall: Option<Background>,
}

impl<'a> Sweep<'a> {
    fn new(cx: &'a App, center: Option<f32>) -> Self {
        let theme = cx.theme();
        let base = theme.background.blend(theme.skeleton);
        let Some(x) = center.filter(|x| *x > -0.5 && *x < 1.5) else {
            return Self {
                cx,
                fill: base.into(),
                fall: None,
            };
        };
        let highlight = if theme.is_dark() {
            isonomic_ui::component::look::ink::hairline(cx).alpha(0.05)
        } else {
            theme.background.alpha(0.8)
        };
        let peak = base.blend(highlight);
        let ramp = |from, a, to, b| {
            linear_gradient(90., linear_color_stop(from, a), linear_color_stop(to, b))
        };
        let edge = |distance: f32| base.blend(peak.opacity((1. - 2. * distance).max(0.)));
        let fill = if x <= 0. {
            ramp(edge(-x), 0., base, x + 0.5)
        } else if x >= 1. {
            ramp(base, x - 0.5, edge(x - 1.), 1.)
        } else {
            ramp(edge(x), (x - 0.5).max(0.), peak, x)
        };
        let fall = (x > 0. && x < 1.).then(|| {
            ramp(
                base.opacity(0.),
                x,
                base.opacity((2. * (1. - x)).min(1.)),
                (x + 0.5).min(1.),
            )
        });
        Self { cx, fill, fall }
    }

    fn block(&self, radius: Pixels) -> isonomic_ui::Div {
        div()
            .relative()
            .rounded(radius)
            .bg(self.fill)
            .when_some(self.fall, |block, paint| {
                block.child(div().absolute().inset_0().rounded(radius).bg(paint))
            })
    }
}

fn bar(paint: &Sweep<'_>, width: f32, height: f32) -> isonomic_ui::Div {
    paint
        .block(corner::sm(paint.cx))
        .w(relative(width))
        .h(px(height))
}

fn card(paint: &Sweep<'_>, line: Hsla) -> isonomic_ui::Div {
    v_flex()
        .w_full()
        .gap_2()
        .p_3()
        .rounded(corner::lg(paint.cx))
        .border_1()
        .border_color(line)
        .child(paint.block(corner::md(paint.cx)).w_full().h(px(96.)))
        .child(bar(paint, 0.55, 12.))
        .child(bar(paint, 0.9, 9.))
        .child(bar(paint, 0.7, 9.))
}

fn shape(shape: PlaceholderShape, paint: &Sweep<'_>, line: Hsla, inset: Pixels) -> AnyElement {
    match shape {
        PlaceholderShape::Answer(paragraphs) => {
            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .child(
                    paint
                        .block((corner::md(paint.cx) + corner::lg(paint.cx)) / 2.)
                        .size(px(24.))
                        .flex_none(),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        // The first line sits level with the mark's middle.
                        .pt(px(7.))
                        .gap(px(16.))
                        .children(answer_line_widths(paragraphs.max(1)).into_iter().map(
                            |widths| {
                                v_flex()
                                    .w_full()
                                    .gap(px(10.))
                                    .children(widths.into_iter().map(|w| bar(paint, w, 10.)))
                            },
                        )),
                )
                .into_any_element()
        }
        PlaceholderShape::List(rows) => v_flex()
            .w_full()
            .children((0..rows.max(1)).map(|ix| {
                let (title, meta) = list_row_widths(ix);
                h_flex()
                    .w_full()
                    .h(px(56.))
                    .items_start()
                    .pt(px(16.))
                    .px(inset)
                    .gap_3()
                    .when(ix > 0, |this| this.border_t_1().border_color(line))
                    .child(paint.block(corner::sm(paint.cx)).size(px(16.)).flex_none())
                    .child(
                        v_flex()
                            .flex_1()
                            .pt(px(3.))
                            .gap(px(8.))
                            .child(bar(paint, title, 10.))
                            .child(bar(paint, title * 0.66, 8.)),
                    )
                    .child(
                        div()
                            .w(relative(meta))
                            .max_w(px(20.))
                            .flex_none()
                            .pt(px(4.))
                            .child(bar(paint, 1., 8.)),
                    )
            }))
            .into_any_element(),
        PlaceholderShape::Cards(across) => h_flex()
            .w_full()
            .items_start()
            .gap_3()
            .children((0..across.max(1)).map(|_| div().flex_1().min_w_0().child(card(paint, line))))
            .into_any_element(),
        PlaceholderShape::Lines(count) => v_flex()
            .w_full()
            .gap_2()
            .children(line_widths(count).into_iter().map(|w| bar(paint, w, 10.)))
            .into_any_element(),
        PlaceholderShape::MediaRow => h_flex()
            .w_full()
            .gap_3()
            .child(
                paint
                    .block(corner::full(paint.cx))
                    .size(px(36.))
                    .flex_none(),
            )
            .child(
                v_flex()
                    .flex_1()
                    .gap_2()
                    .child(bar(paint, 0.45, 11.))
                    .child(bar(paint, 0.75, 9.)),
            )
            .into_any_element(),
        PlaceholderShape::Card => card(paint, line).into_any_element(),
        PlaceholderShape::Table { rows, columns } => {
            let columns = columns.max(1);
            let row = |height: f32| {
                h_flex()
                    .w_full()
                    .gap_4()
                    .py_2()
                    .border_b_1()
                    .border_color(line)
                    .children((0..columns).map(move |c| {
                        div()
                            .flex_1()
                            .child(bar(paint, if c == 0 { 0.8 } else { 0.5 }, height))
                    }))
            };
            v_flex()
                .w_full()
                .child(row(8.))
                .children((0..rows).map(|_| row(10.)))
                .into_any_element()
        }
    }
}

impl RenderOnce for LoadingPlaceholder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let started = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "sweep".into()),
            cx,
            |_, cx| cx.background_executor().now(),
        );
        let elapsed = cx
            .background_executor()
            .now()
            .saturating_duration_since(*started.read(cx));
        let still = cx.reduce_motion();
        let (opacity, center) = motion(elapsed, still);
        if !still {
            window.request_animation_frame();
        }
        let theme = cx.theme();
        let paint = Sweep::new(cx, center);
        v_flex()
            .id(self.id)
            .w_full()
            .gap_4()
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .children(
                (0..self.repeat).map(|_| shape(self.shape, &paint, theme.border, self.row_inset)),
            )
            .refine_style(&self.style)
            .when(opacity < 1., |group| {
                group.opacity(self.style.opacity.unwrap_or(1.) * opacity)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_rests_then_repeats_without_another_fade() {
        let frame = |ms| motion(Duration::from_millis(ms), false);
        assert_eq!(frame(149).0, 0.);
        assert!(frame(300).0 > 0. && frame(300).0 < 1.);
        assert_eq!(frame(450).0, 1.);
        assert!(frame(480).1.is_some());
        assert_eq!(frame(960), (1., None));
        assert_eq!(frame(1599), (1., None));
        assert_eq!(frame(1600), (1., frame(0).1));
    }

    #[test]
    fn the_first_sweep_is_in_phase_with_later_cycles() {
        for ms in [0, 75, 150, 240, 480, 720, 959, 960, 1200] {
            let (_, first) = motion(Duration::from_millis(ms), false);
            let (opacity, second) = motion(Duration::from_millis(ms + 1600), false);
            assert_eq!(first, second);
            assert_eq!(opacity, 1.);
            if ms < 960 {
                let expected = 2. * crate::common::ease_out().sample(ms as f32 / 960.) - 0.5;
                assert!((second.unwrap() - expected).abs() < 1e-5);
            } else {
                assert_eq!(second, None);
            }
        }
    }

    #[test]
    fn reduced_motion_shows_solid_shapes_immediately() {
        for ms in [0, 200, 700, 1600] {
            assert_eq!(motion(Duration::from_millis(ms), true), (1., None));
        }
    }

    #[test]
    fn answers_run_paragraphs_that_end_short() {
        let answer = answer_line_widths(3);
        assert_eq!(answer.len(), 3);
        assert_eq!(answer[0], [1.0, 0.94, 0.72]);
        assert_eq!(answer[1], [1.0, 0.94, 0.97, 0.58]);
        assert_eq!(answer[2], [1.0, 0.66], "the closing paragraph is two lines");
        assert_eq!(answer_line_widths(1), [vec![1.0, 0.94, 0.72]]);
        assert!(answer_line_widths(0).is_empty());
    }

    #[test]
    fn list_rows_vary_their_widths() {
        assert_eq!(list_row_widths(0), (0.42, 0.12));
        assert_eq!(list_row_widths(1), (0.56, 0.08));
        assert_ne!(list_row_widths(2), list_row_widths(3));
    }

    #[test]
    fn lines_end_short_and_pulse_stays_visible() {
        assert_eq!(line_widths(1), [1.0]);
        assert_eq!(line_widths(3), [1.0, 0.94, 0.6]);
        assert_eq!(pulse_opacity(0.0), 0.55);
        assert_eq!(pulse_opacity(0.5), 1.0);
        assert_eq!(pulse_opacity(1.0), 0.55);
    }
}
