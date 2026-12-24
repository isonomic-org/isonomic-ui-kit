// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawn landscapes that stand in for photos, so the stories about pictures
//! need no network and no files.

use std::sync::Arc;

use isonomic_ui::{Image, ImageFormat, ImageSource};

/// The names of the sample landscapes, in order.
pub const NAMES: [&str; 6] = [
    "Harbour at first light",
    "Dunes in the afternoon",
    "Pines under snow",
    "The bay after rain",
    "Terraces in spring",
    "Ridge at dusk",
];

/// Sky top, sky bottom, sun, then the hills from the farthest to the nearest.
const PALETTES: [[&str; 6]; 6] = [
    [
        "#f7c59f", "#fdeedc", "#fff6e6", "#c98f7a", "#8d5f64", "#4a3b4c",
    ],
    [
        "#9cc4dd", "#f5e3c3", "#fffbe8", "#e3b778", "#c98f4e", "#8f5a30",
    ],
    [
        "#c9d8e6", "#f2f6f9", "#ffffff", "#a9bccb", "#6d8798", "#34495a",
    ],
    [
        "#6f8fa8", "#d5e2e6", "#f4f8f4", "#7fa3a6", "#4d7a80", "#274b55",
    ],
    [
        "#bfe0e8", "#f3f7df", "#fffde0", "#a9c987", "#6f9f5c", "#3d6b40",
    ],
    [
        "#3b3a63", "#e59a7d", "#ffe2bd", "#7d587a", "#4d3b60", "#231f38",
    ],
];

/// A landscape `width` by `height`, one of six by `index`. `ink` leaves the
/// colours out, for a before beside its after.
fn drawing(index: usize, width: u32, height: u32, ink: bool) -> String {
    let [top, bottom, sun, far, middle, near] = if ink {
        [
            "#d9d9d9", "#f4f4f4", "#ffffff", "#b5b5b5", "#7c7c7c", "#3c3c3c",
        ]
    } else {
        PALETTES[index % PALETTES.len()]
    };
    let (w, h) = (width as f32, height as f32);
    let shift = (index % PALETTES.len()) as f32 / PALETTES.len() as f32;
    let hill = |base: f32, rise: f32, phase: f32, colour: &str| {
        let mut path = format!("M0 {h}");
        for step in 0..=48 {
            let t = step as f32 / 48.;
            let y = base
                - rise
                    * (0.6 * (t * 5.1 + phase).sin()
                        + 0.3 * (t * 11.3 + phase * 2.).sin()
                        + 0.1 * (t * 29. + phase * 3.).sin());
            path += &format!(" L{:.1} {:.1}", t * w, y * h);
        }
        format!("<path d='{path} L{w} {h}Z' fill='{colour}'/>")
    };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}'>\
         <defs><linearGradient id='s' x1='0' y1='0' x2='0' y2='1'>\
         <stop offset='0' stop-color='{top}'/><stop offset='1' stop-color='{bottom}'/>\
         </linearGradient></defs><rect width='{w}' height='{h}' fill='url(#s)'/>\
         <circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='{sun}'/>{}{}{}</svg>",
        w * (0.25 + shift * 0.5),
        h * 0.34,
        w.min(h) * 0.07,
        hill(0.62, 0.09, shift * 9., far),
        hill(0.74, 0.08, shift * 9. + 2., middle),
        hill(0.88, 0.07, shift * 9. + 4.4, near),
    )
}

fn source(drawing: String) -> ImageSource {
    Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into_bytes())).into()
}

/// The landscape at `index`, `width` by `height`.
pub fn landscape(index: usize, width: u32, height: u32) -> ImageSource {
    source(drawing(index, width, height, false))
}

/// The same landscape without its colours.
#[allow(dead_code)]
pub fn sketch(index: usize, width: u32, height: u32) -> ImageSource {
    source(drawing(index, width, height, true))
}
