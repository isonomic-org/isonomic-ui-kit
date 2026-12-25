// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px,
    size, white,
};
use isonomic_ui_base::TestSupportExt as _;
use qrcode::{Color, EcLevel};
use rust_i18n::t;

use crate::{ActiveTheme as _, StyledExt as _};

/// The light border every reader needs round the code, in modules.
const QUIET_ZONE: usize = 4;

/// How much of a code can be damaged or covered and still be read.
///
/// A higher level makes a denser code for the same text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QrErrorCorrection {
    /// About 7% can be lost.
    Low,
    /// About 15% can be lost. The default, and what most wallets show.
    #[default]
    Medium,
    /// About 25% can be lost.
    Quartile,
    /// About 30% can be lost.
    High,
}

impl From<QrErrorCorrection> for EcLevel {
    fn from(level: QrErrorCorrection) -> Self {
        match level {
            QrErrorCorrection::Low => EcLevel::L,
            QrErrorCorrection::Medium => EcLevel::M,
            QrErrorCorrection::Quartile => EcLevel::Q,
            QrErrorCorrection::High => EcLevel::H,
        }
    }
}

/// The squares of a QR code, row by row, without the quiet zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrModules {
    width: usize,
    dark: Vec<bool>,
}

impl QrModules {
    /// Encode `data`, or `None` when it is too long for any QR code at this
    /// level (about 2,300 characters of a link at the medium level).
    pub fn encode(data: &str, level: QrErrorCorrection) -> Option<Self> {
        let code = qrcode::QrCode::with_error_correction_level(data, EcLevel::from(level)).ok()?;
        let width = code.width();
        let dark = code
            .to_colors()
            .into_iter()
            .map(|color| color == Color::Dark)
            .collect();
        Some(Self { width, dark })
    }

    /// How many squares a side has.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Whether the square in `column` of `row` is dark.
    pub fn is_dark(&self, column: usize, row: usize) -> bool {
        column < self.width && row < self.width && self.dark[row * self.width + column]
    }

    /// The dark runs of each row as `(row, first column, length)`, so a
    /// row is painted in a few rectangles rather than one per square.
    fn runs(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        (0..self.width).flat_map(move |row| {
            let line = &self.dark[row * self.width..(row + 1) * self.width];
            let mut runs = Vec::new();
            let mut column = 0;
            while column < line.len() {
                if line[column] {
                    let start = column;
                    while column < line.len() && line[column] {
                        column += 1;
                    }
                    runs.push((row, start, column - start));
                } else {
                    column += 1;
                }
            }
            runs
        })
    }
}

/// A QR code another device scans, such as a phone wallet scanning a
/// pairing link.
///
/// It is always drawn dark on a white tile, in light and dark themes alike,
/// because many readers can't read a code the other way round. Each square
/// is a whole number of device pixels, so the edges stay sharp; the code is
/// centred in the space left over.
///
/// A screen reader hears it as a picture named "QR code". Put the same text
/// beside it as a "Copy link" button for a reader on the same computer: no
/// one can read the code by ear.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use gpui::px;
/// use isonomic_ui::component::qr_code::QrCode;
///
/// let _ = QrCode::new("pairing", "wc:7f6e@2?relay-protocol=irn").size(px(200.));
/// ```
#[derive(IntoElement)]
pub struct QrCode {
    id: ElementId,
    data: SharedString,
    level: QrErrorCorrection,
    size: Pixels,
    accessibility_label: Option<SharedString>,
    cover: Option<AnyElement>,
    style: StyleRefinement,
}

impl QrCode {
    /// A code that holds `data`.
    pub fn new(id: impl Into<ElementId>, data: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            data: data.into(),
            level: QrErrorCorrection::default(),
            size: px(192.),
            accessibility_label: None,
            cover: None,
            style: StyleRefinement::default(),
        }
    }

    /// The side of the white tile, quiet zone included. Defaults to 192 px.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// How much of the code can be lost and still be read. Defaults to
    /// [`QrErrorCorrection::Medium`].
    pub fn error_correction(mut self, level: QrErrorCorrection) -> Self {
        self.level = level;
        self
    }

    /// The name a screen reader announces. Defaults to the localized
    /// "QR code".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Fade the code and show `cover` in its middle on a small card of the
    /// theme's own colours, such as "Code expired" with a button for a new
    /// code. A faded code can't be scanned by mistake. While covered, the
    /// code is a group rather than a picture, so a screen reader reaches the
    /// cover's text and buttons.
    pub fn cover(mut self, cover: impl IntoElement) -> Self {
        self.cover = Some(cover.into_any_element());
        self
    }
}

impl Styled for QrCode {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The side of one square in device-independent pixels: as many whole
/// device pixels as fit `modules` squares in `side`, and at least one.
fn module_side(side: Pixels, modules: usize, scale: f32) -> Pixels {
    let device = (f32::from(side) * scale / modules.max(1) as f32).floor();
    px(device.max(1.) / scale)
}

fn paint_code(bounds: Bounds<Pixels>, code: &QrModules, ink: Hsla, window: &mut Window) {
    let modules = code.width() + QUIET_ZONE * 2;
    let side = bounds.size.width.min(bounds.size.height);
    let module = module_side(side, modules, window.scale_factor());
    let drawn = module * modules as f32;
    let scale = window.scale_factor();
    let snap = |value: Pixels| px((f32::from(value) * scale).round() / scale);
    let origin = point(
        snap(bounds.origin.x + (bounds.size.width - drawn) / 2.),
        snap(bounds.origin.y + (bounds.size.height - drawn) / 2.),
    );
    for (row, column, length) in code.runs() {
        let at = point(
            origin.x + module * (column + QUIET_ZONE) as f32,
            origin.y + module * (row + QUIET_ZONE) as f32,
        );
        window.paint_quad(fill(
            Bounds::new(at, size(module * length as f32, module)),
            ink,
        ));
    }
}

impl RenderOnce for QrCode {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let code = QrModules::encode(&self.data, self.level);
        let name = self
            .accessibility_label
            .unwrap_or_else(|| t!("QrCode.label").to_string().into());
        let covered = self.cover.is_some();
        // A code too long to draw is named by what the tile says instead.
        let name: SharedString = if code.is_some() {
            name
        } else {
            t!("QrCode.too_long").to_string().into()
        };
        // Ink and tile stay fixed whatever the theme, for the reader's sake.
        let ink = gpui::black();
        let side = self.size;
        let theme = cx.theme();
        let (radius, border) = (theme.radius, theme.border);
        let (surface, text, card_radius) = (theme.background, theme.foreground, theme.radius_lg);
        div()
            .id(self.id)
            // A covered code is a group, so a screen reader reaches what
            // covers it; a picture's children are hidden from it.
            .role(if covered { Role::Group } else { Role::Image })
            .aria_label(name)
            .test_support()
            .relative()
            .flex_none()
            .size(side)
            .rounded(radius)
            .bg(white())
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .refine_style(&self.style)
            .map(|this| match code {
                Some(code) => this.child(
                    div()
                        .debug_selector(|| "qr-code-modules".into())
                        .absolute()
                        .inset_0()
                        .when(covered, |this| this.opacity(0.12))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| paint_code(bounds, &code, ink, window),
                            )
                            .size_full(),
                        ),
                ),
                None => this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_4()
                        .text_sm()
                        .text_center()
                        .text_color(gpui::black().opacity(0.6))
                        .child(t!("QrCode.too_long").to_string()),
                ),
            })
            .when_some(self.cover, |this, cover| {
                // The cover has a surface of the theme's own, so its text and
                // buttons read in a dark theme too, over the white tile.
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .rounded(card_radius)
                                .bg(surface)
                                .text_color(text)
                                .border_1()
                                .border_color(border)
                                .shadow_md()
                                .child(cover),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_encodes_and_has_finder_squares() {
        let code = QrModules::encode("wc:7f6e@2?relay-protocol=irn", QrErrorCorrection::Medium)
            .expect("short text fits");
        assert!(code.width() >= 21);
        // The three finder patterns: dark corners top left, top right and
        // bottom left, with a light ring one square in.
        let last = code.width() - 1;
        for (column, row) in [(0, 0), (last, 0), (0, last)] {
            assert!(code.is_dark(column, row));
        }
        assert!(!code.is_dark(1, 1));
        assert!(!code.is_dark(last, 7));
    }

    #[test]
    fn runs_cover_exactly_the_dark_squares() {
        let code = QrModules::encode("Isonomic", QrErrorCorrection::High).expect("fits");
        let mut painted = vec![false; code.width() * code.width()];
        for (row, column, length) in code.runs() {
            for column in column..column + length {
                assert!(!painted[row * code.width() + column], "painted twice");
                painted[row * code.width() + column] = true;
            }
        }
        assert_eq!(painted, code.dark);
    }

    #[test]
    fn too_much_text_does_not_encode() {
        let long = "x".repeat(8_000);
        assert_eq!(QrModules::encode(&long, QrErrorCorrection::Low), None);
    }

    #[test]
    fn squares_are_whole_device_pixels() {
        // 29 squares plus the quiet zone in 192 px at 2x: 10 device pixels.
        assert_eq!(module_side(px(192.), 37, 2.), px(5.));
        assert_eq!(module_side(px(192.), 37, 1.), px(5.));
        assert_eq!(module_side(px(10.), 37, 1.), px(1.));
    }
}
