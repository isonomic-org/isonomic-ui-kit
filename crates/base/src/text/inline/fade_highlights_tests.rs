use super::*;
use gpui::Styled as _;

#[test]
fn fades_text_and_background_only_inside_the_range() {
    let code = InlineHighlight::from(HighlightStyle {
        background_color: Some(gpui::red()),
        ..Default::default()
    });
    let combined = fade_highlights(vec![(0..4, code)], &[(2..6, 0.5)]);

    let ranges: Vec<_> = combined.iter().map(|(range, _)| range.clone()).collect();
    assert_eq!(ranges, vec![0..2, 2..4, 4..6]);

    let (_, untouched) = &combined[0];
    assert_eq!(untouched.style.fade_out, None);
    assert_eq!(untouched.style.background_color.unwrap().a, 1.0);

    let (_, faded_code) = &combined[1];
    assert_eq!(faded_code.style.fade_out, Some(0.5));
    assert_eq!(faded_code.style.background_color.unwrap().a, 0.5);

    let (_, faded_text) = &combined[2];
    assert_eq!(faded_text.style.fade_out, Some(0.5));
    assert!(faded_text.style.background_color.is_none());
}

#[test]
fn fades_explicit_decoration_colors_with_the_text() {
    let link = InlineHighlight::from(HighlightStyle {
        underline: Some(gpui::UnderlineStyle {
            color: Some(gpui::blue()),
            ..Default::default()
        }),
        strikethrough: Some(gpui::StrikethroughStyle {
            color: Some(gpui::red()),
            ..Default::default()
        }),
        ..Default::default()
    });
    let combined = fade_highlights(vec![(0..4, link)], &[(0..4, 0.75)]);

    let (_, faded) = &combined[0];
    assert_eq!(faded.style.underline.unwrap().color.unwrap().a, 0.25);
    assert_eq!(faded.style.strikethrough.unwrap().color.unwrap().a, 0.25);
}

#[test]
fn fades_inline_code_style_background_and_border() {
    let code = InlineHighlight {
        code_style: Some(
            StyleRefinement::default()
                .bg(gpui::red())
                .border_color(gpui::blue()),
        ),
        ..InlineHighlight::from(HighlightStyle {
            background_color: Some(gpui::red()),
            ..Default::default()
        })
    };
    let combined = fade_highlights(vec![(0..4, code)], &[(0..4, 0.75)]);

    let (_, faded) = &combined[0];
    assert_eq!(faded.style.background_color.unwrap().a, 0.25);
    assert_eq!(
        faded
            .code_style
            .as_ref()
            .unwrap()
            .background
            .as_ref()
            .unwrap()
            .color()
            .unwrap()
            .as_solid()
            .unwrap()
            .a,
        0.25
    );
    assert_eq!(
        faded.code_style.as_ref().unwrap().border_color.unwrap().a,
        0.25
    );
}

#[test]
fn no_fades_leave_highlights_untouched() {
    let bold = InlineHighlight::from(HighlightStyle {
        font_weight: Some(gpui::FontWeight::BOLD),
        ..Default::default()
    });
    let highlights = vec![(1..3, bold)];
    assert_eq!(fade_highlights(highlights.clone(), &[]), highlights);
}
