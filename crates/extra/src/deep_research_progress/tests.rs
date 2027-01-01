use super::*;

fn found() -> Vec<ResearchSource> {
    vec![
        ResearchSource::new("a", "Seat prices", "alpha.test")
            .status(SourceStatus::Read)
            .feeds(&["one"]),
        ResearchSource::new("b", "Credit plans", "beta.test")
            .status(SourceStatus::Reading)
            .feeds(&["one", "two"]),
        ResearchSource::new("c", "Old blog post", "gamma.test").status(SourceStatus::Skipped),
    ]
}

fn report() -> Vec<ResearchSection> {
    vec![
        ResearchSection::new("one", "How teams pay")
            .status(SectionStatus::Done)
            .words(420)
            .cites(&["a", "b"]),
        ResearchSection::new("two", "What it costs")
            .status(SectionStatus::Writing)
            .words(80)
            .cites(&["b"]),
        ResearchSection::new("three", "What to do"),
    ]
}

#[test]
fn the_line_goes_to_the_first_section_still_open() {
    let (sources, sections) = (found(), report());
    assert_eq!(reading(&sources), Some(1));
    assert_eq!(fed_section(&sources, &sections), Some(1));
}

#[test]
fn the_footer_adds_it_all_up() {
    assert_eq!(tally(&found(), &report()), [1, 3, 3, 500, 1]);
    assert_eq!(clock(65), "1:05");
    assert_eq!(clock(5), "0:05");
    assert_eq!(grouped(1100), "1,100");
}

#[test]
fn sources_and_progress_read_in_words() {
    let sources = found();
    assert_eq!(
        spoken_source(&sources[2]),
        "Old blog post, gamma.test, skipped"
    );
    assert_eq!(
        now_line(&sources, &report(), ResearchStatus::Running).as_deref(),
        Some("Reading Credit plans")
    );
    assert_eq!(
        now_line(&sources, &report(), ResearchStatus::Done).as_deref(),
        Some("The report is ready")
    );
    assert_eq!(letter("www.example.test"), "W");
    assert_eq!(letter("9lives.test"), "9");
}

#[isonomic_ui::test]
fn queued_section_text_stays_readable_on_pick_hover_and_press(
    cx: &mut isonomic_ui::TestAppContext,
) {
    use crate::contrast_color_picker::contrast_ratio;
    use isonomic_ui::component::{Theme, ThemeMode, press_fills};

    cx.update(isonomic_ui::component::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| {
            Theme::change(mode, None, cx);
            let theme = cx.theme();
            let mut column = render_sections::section_text(SectionStatus::Queued, cx);
            let style = column.style();
            let opacity = style.opacity.unwrap_or(1.);
            let title = style.text.color.unwrap_or(theme.foreground);
            let muted = look::ink::muted(cx);
            let picked = look::mix(theme.background, theme.info, 0.08);
            for rest in [isonomic_ui::transparent_black(), picked] {
                let (hover, held) = press_fills(rest, cx);
                for fill in [rest, hover, held] {
                    let surface = theme.background.blend(fill);
                    for ink in [muted, title] {
                        let ratio = contrast_ratio(surface.blend(ink.opacity(opacity)), surface);
                        assert!(ratio >= 4.5, "{mode:?} section text reads at {ratio:.3}");
                    }
                }
            }
            assert_eq!(title, muted);
            for status in [SectionStatus::Writing, SectionStatus::Done] {
                let mut column = render_sections::section_text(status, cx);
                assert_eq!(column.style().text.color, Some(theme.foreground));
            }
        });
    }
}
