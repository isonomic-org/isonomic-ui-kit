use gpui::Hsla;

use super::*;
use crate::Colorize as _;

fn color_style(color: Hsla) -> HighlightStyle {
    let mut style = HighlightStyle::default();
    style.color = Some(color);
    style
}

#[cfg(feature = "tree-sitter-languages")]
fn has_highlight_covering(
    highlights: &[HighlightItem],
    source: &str,
    text: &str,
    highlight_name: &str,
) -> bool {
    let start = source.find(text).expect("text should exist in source");
    let end = start + text.len();
    highlights.iter().any(|item| {
        item.name.as_ref() == highlight_name && item.range.start <= start && item.range.end >= end
    })
}

#[track_caller]
fn assert_unique_styles(
    range: Range<usize>,
    left: Vec<(Range<usize>, HighlightStyle)>,
    right: Vec<(Range<usize>, HighlightStyle)>,
) {
    fn color_name(c: Option<Hsla>) -> String {
        match c {
            Some(c) => {
                if c == gpui::red() {
                    "red".to_string()
                } else if c == gpui::green() {
                    "green".to_string()
                } else if c == gpui::blue() {
                    "blue".to_string()
                } else {
                    c.to_hex()
                }
            }
            None => "clean".to_string(),
        }
    }

    let left = unique_styles(&range, left);
    if left.len() != right.len() {
        println!("\n---------------------------------------------");
        for (range, style) in left.iter() {
            println!("({:?}, {})", range, color_name(style.color));
        }
        println!("---------------------------------------------");
        panic!("left {} styles, right {} styles", left.len(), right.len());
    }
    for (left, right) in left.into_iter().zip(right) {
        if left.1.color != right.1.color || left.0 != right.0 {
            panic!(
                "\n left: ({:?}, {})\nright: ({:?}, {})\n",
                left.0,
                color_name(left.1.color),
                right.0,
                color_name(right.1.color)
            );
        }
    }
}

mod cases;
mod highlight;
