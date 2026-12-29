use super::*;

#[test]
fn the_composer_rounds_past_a_card() {
    assert_eq!(composer_radius(px(10.)), px(16.));
}

#[isonomic_ui::test]
fn an_idle_send_lands_on_a_quiet_wash(cx: &mut isonomic_ui::TestAppContext) {
    cx.update(isonomic_ui::init);
    cx.update(|cx| {
        let (fill, ink) = idle_send_colors(cx);
        assert!((fill.a - 0.06).abs() < 1e-6);
        // The wash over the composer's own fill, then the arrow on it.
        let under = cx.theme().background.to_rgb();
        let wash = fill.to_rgb();
        let mix = |a: f32, b: f32| a * (1. - fill.a) + b * fill.a;
        let wash = isonomic_ui::Rgba {
            r: mix(under.r, wash.r),
            g: mix(under.g, wash.g),
            b: mix(under.b, wash.b),
            a: 1.,
        };
        let ratio = crate::contrast_color_picker::contrast_ratio(ink, wash.into());
        assert!(ratio >= 3., "idle send arrow at {ratio}:1");
    });
}

#[test]
fn something_must_be_there_to_send() {
    assert!(!can_send("", &[], false));
    assert!(!can_send("   ", &[], false));
    assert!(can_send("Close March", &[], false));
    assert!(can_send(
        "",
        &[ComposerAttachment::new("a", "march.csv")],
        false
    ));
}

#[test]
fn a_loading_attachment_or_too_much_text_holds_send() {
    let loading = ComposerAttachment::new("a", "march.csv").loading(true);
    assert!(!can_send("Close March", &[loading], false));
    assert!(!can_send("Close March", &[], true));
}

#[test]
fn the_count_shows_near_the_limit() {
    assert_eq!(chars_left("abc", None), None);
    assert_eq!(chars_left("abc", Some(100)), None);
    assert_eq!(chars_left(&"a".repeat(80), Some(100)), Some(20));
    assert_eq!(chars_left(&"a".repeat(103), Some(100)), Some(-3));
}

#[test]
fn triggers_open_only_where_they_belong() {
    assert_eq!(
        open_token("/clo"),
        Some((SuggestTrigger::Slash, 0, "clo".into()))
    );
    assert_eq!(
        open_token("Ask \n/sum"),
        Some((SuggestTrigger::Slash, 5, "sum".into()))
    );
    assert_eq!(open_token("Ask /sum"), None);
    assert_eq!(
        open_token("Ask @Da"),
        Some((SuggestTrigger::Mention, 4, "Da".into()))
    );
    assert_eq!(
        open_token("@"),
        Some((SuggestTrigger::Mention, 0, String::new()))
    );
    assert_eq!(open_token("mail@x"), None);
    assert_eq!(open_token("Ask @Dana "), None);
    assert_eq!(open_token(""), None);
}

#[test]
fn menu_entries_carry_their_note() {
    let model = ComposerChoice::new("fast", "Ledger Fast").note("Quick answers");
    assert_eq!(
        model.menu_label().as_ref(),
        "Ledger Fast  \u{b7}  Quick answers"
    );
    assert_eq!(
        ComposerChoice::new("x", "Plain").menu_label().as_ref(),
        "Plain"
    );
}

#[test]
fn menu_choices_and_path_filters_agree() {
    for files in [false, true] {
        for images in [false, true] {
            let kinds = AttachKinds { files, images };
            assert_eq!(kinds.any(), files || images);
            assert_eq!(kinds.allows(AttachKind::Files), files);
            assert_eq!(kinds.allows(AttachKind::Images), images);
            for name in ["report.pdf", "README", "archive.png.zip"] {
                assert_eq!(kinds.accepts(std::path::Path::new(name)), files);
            }
            for name in ["photo.PNG", "scan.heic", "image.avif"] {
                assert_eq!(kinds.accepts(std::path::Path::new(name)), images);
            }
        }
    }
}
