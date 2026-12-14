// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `window` and `shot`: the window's presentation, and pictures of it.

use std::path::Path;

use serde_json::{Value, json};

use super::{request::Request, tree};
use crate::{
    App, Window,
    base::{ReduceMotionPreference, set_reduce_motion_preference},
    component::{ActiveTheme as _, Theme, ThemeMode},
    px, size,
    test::TestWindowExt as _,
};

/// The window's presentation as JSON.
pub(crate) fn info(window: &Window, cx: &App) -> Value {
    let bounds = window.bounds();
    let viewport = window.viewport_size();
    json!({
        "bounds": tree::bounds(bounds),
        "content": { "w": f32::from(viewport.width), "h": f32::from(viewport.height) },
        "scale": window.scale_factor(),
        "theme": if cx.theme().mode.is_dark() { "dark" } else { "light" },
        "text_size": f32::from(cx.theme().font_size),
        "reduce_motion": cx.reduce_motion(),
    })
}

/// `window`: sets what the request names, then answers the presentation.
///
/// `size` is `[width, height]` in logical pixels, `theme` is `light` or
/// `dark`, `text_size` is the base text size in pixels, and `reduce_motion`
/// is true or false. `scale` belongs to the display: a request for the
/// scale the window already has succeeds, any other fails, so a story that
/// needs a scale finds out on the wrong machine instead of passing there.
pub(crate) fn window(
    request: &Request,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, String> {
    if let Some(scale) = request.f32("scale")? {
        let current = window.scale_factor();
        if (scale - current).abs() > 0.001 {
            return Err(format!(
                "the display sets the scale factor ({current}); run on a display at {scale}"
            ));
        }
    }
    if let Some((width, height)) = request.pair("size")? {
        if !(width >= 1. && height >= 1.) {
            return Err("\"size\" must be at least [1, 1]".into());
        }
        window.resize(size(px(width), px(height)));
    }
    if let Some(theme) = request.str("theme")? {
        let mode = match theme {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            other => return Err(format!("unknown theme {other:?}; use light or dark")),
        };
        Theme::change(mode, Some(window), cx);
    }
    if let Some(text_size) = request.f32("text_size")? {
        if !(4. ..=96.).contains(&text_size) {
            return Err("\"text_size\" is between 4 and 96 pixels".into());
        }
        Theme::update(cx, |theme| theme.font_size = px(text_size));
    }
    if let Some(reduce) = request.bool("reduce_motion")? {
        let preference = if reduce {
            ReduceMotionPreference::Reduce
        } else {
            ReduceMotionPreference::Allow
        };
        set_reduce_motion_preference(preference, cx);
    }
    window.refresh();
    window.render_frame(cx);
    Ok(info(window, cx))
}

/// `shot`: the window's last frame as a PNG at `path`, whole or cropped to
/// `target`, at the display's pixel density.
pub(crate) fn shot(request: &Request, window: &mut Window, cx: &mut App) -> Result<Value, String> {
    let path = Path::new(request.require_str("path")?);
    if path.extension().is_none_or(|extension| extension != "png") {
        return Err("\"path\" must end in .png".into());
    }
    window.render_frame(cx);
    let crop = request
        .target("target")?
        .map(|target| tree::find_one(window, &target))
        .transpose()?;
    let image = window
        .render_to_image()
        .map_err(|error| format!("the window could not be drawn to an image: {error}"))?;
    let image = match &crop {
        None => image,
        Some(found) => {
            let scale = window.scale_factor();
            let x = (f32::from(found.bounds.origin.x) * scale).max(0.) as u32;
            let y = (f32::from(found.bounds.origin.y) * scale).max(0.) as u32;
            let w = (f32::from(found.bounds.size.width) * scale).ceil() as u32;
            let h = (f32::from(found.bounds.size.height) * scale).ceil() as u32;
            let w = w.min(image.width().saturating_sub(x));
            let h = h.min(image.height().saturating_sub(y));
            if w == 0 || h == 0 {
                return Err(format!("{} is outside the window", found.path));
            }
            image::imageops::crop_imm(&image, x, y, w, h).to_image()
        }
    };
    image
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(json!({
        "path": path.display().to_string(),
        "width": image.width(),
        "height": image.height(),
        "target": crop.map(|found| found.path),
    }))
}
