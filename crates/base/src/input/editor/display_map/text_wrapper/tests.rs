use super::*;
use std::rc::Rc;

#[cfg(target_os = "linux")]
use gpui::TestAppContext;
use gpui::{Boundary, FontFeatures, FontStyle, FontWeight, px};

#[cfg(target_os = "linux")]
fn shaped_width(text: &str, font: &Font, font_size: Pixels, cx: &App) -> Pixels {
    gpui::WindowTextSystem::new(cx.text_system().clone())
        .layout_line(
            text,
            font_size,
            &[gpui::TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }],
            None,
        )
        .width
}

// Linux exposes its native text engine without creating a desktop window.
// macOS platform creation requires the main thread, and Windows headless
// mode uses NoopTextSystem rather than native shaping.
#[cfg(target_os = "linux")]
fn shaping_test_context() -> TestAppContext {
    let platform = gpui_platform::current_platform(true);
    TestAppContext::build_with_text_system(
        gpui::TestDispatcher::new(0),
        None,
        platform.text_system(),
    )
}

fn test_font() -> gpui::Font {
    gpui::Font {
        family: "Arial".into(),
        weight: FontWeight::default(),
        style: FontStyle::Normal,
        features: FontFeatures::default(),
        fallbacks: None,
    }
}

/// A layout context whose only load-bearing field is the line height.
fn test_last_layout(line_height: Pixels) -> LastLayout {
    LastLayout {
        visible_range: 0..1,
        visible_buffer_lines: vec![0],
        visible_line_byte_offsets: vec![0],
        visible_top: px(0.),
        visible_range_offset: 0..0,
        lines: Rc::new(vec![]),
        line_height,
        wrap_width: None,
        wrapping_indent: WrappingIndent::default(),
        line_number_width: px(0.),
        line_number_gap: px(0.),
        space_width: px(0.),
        cursor_bounds: None,
        text_align: TextAlign::Left,
        content_width: px(0.),
    }
}

mod cases;
mod layout;
