use super::*;

#[test]
fn frame_outline_keeps_horizontal_space_between_the_stroke_and_text() {
    let corners = [Corners {
        top_left: point(px(2.), px(0.)),
        top_right: point(px(20.), px(0.)),
        bottom_left: point(px(2.), px(10.)),
        bottom_right: point(px(20.), px(10.)),
    }];

    assert_eq!(
        pad_frame_corners(&corners, px(1.)),
        vec![Corners {
            top_left: point(px(1.), px(0.)),
            top_right: point(px(21.), px(0.)),
            bottom_left: point(px(1.), px(10.)),
            bottom_right: point(px(21.), px(10.)),
        }]
    );

    let points = frame_outline_points(&corners);
    assert_eq!(points.first(), points.last());
}

#[test]
fn frame_outline_stroke_is_aligned_to_physical_pixels_at_each_scale_factor() {
    let points = vec![point(px(0.2), px(1.8)), point(px(10.7), px(20.3))];

    for (scale_factor, expected_width, expected_points) in [
        (
            1.,
            px(1.),
            vec![point(px(0.5), px(1.5)), point(px(10.5), px(20.5))],
        ),
        (
            1.5,
            px(2. / 3.),
            vec![
                point(px(1. / 3.), px(5. / 3.)),
                point(px(11.), px(61. / 3.)),
            ],
        ),
        (
            2.,
            px(1.),
            vec![point(px(0.), px(2.)), point(px(10.5), px(20.5))],
        ),
    ] {
        let (width, snapped) = snap_frame_outline(&points, px(1.), scale_factor);
        assert_eq!(width, expected_width);
        assert_eq!(snapped, expected_points);
    }
}

#[test]
fn frame_outline_keeps_its_vertical_edges_inside_the_content_mask() {
    let points = vec![
        point(px(9.5), px(2.5)),
        point(px(20.5), px(2.5)),
        point(px(20.5), px(10.5)),
        point(px(9.5), px(10.5)),
        point(px(9.5), px(2.5)),
    ];
    let mask = Bounds::new(point(px(10.), px(0.)), size(px(10.), px(20.)));

    assert_eq!(
        clamp_frame_to_content_mask(points, px(1.), mask),
        vec![
            point(px(10.5), px(2.5)),
            point(px(19.5), px(2.5)),
            point(px(19.5), px(10.5)),
            point(px(10.5), px(10.5)),
            point(px(10.5), px(2.5)),
        ]
    );
}

#[test]
fn test_runs_for_range() {
    let run = TextRun {
        len: 0,
        font: gpui::font(".SystemUIFont"),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    // use hello this-is-test
    let runs = vec![
        // use
        TextRun {
            len: 3,
            ..run.clone()
        },
        // \s
        TextRun {
            len: 1,
            ..run.clone()
        },
        // hello
        TextRun {
            len: 5,
            ..run.clone()
        },
        // \s
        TextRun {
            len: 1,
            ..run.clone()
        },
        // this-is-test
        TextRun { len: 12, ..run },
    ];

    #[track_caller]
    fn assert_runs(actual: Vec<TextRun>, expected: &[usize]) {
        let left = actual.iter().map(|run| run.len).collect::<Vec<_>>();
        assert_eq!(left, expected);
    }

    assert_runs(runs_for_range(&runs, 0, &(0..0)), &[]);
    assert_runs(runs_for_range(&runs, 0, &(0..100)), &[3, 1, 5, 1, 12]);

    assert_runs(runs_for_range(&runs, 0, &(0..6)), &[3, 1, 2]);
    assert_runs(runs_for_range(&runs, 0, &(1..6)), &[2, 1, 2]);
    assert_runs(runs_for_range(&runs, 0, &(3..10)), &[1, 5, 1]);
    assert_runs(runs_for_range(&runs, 0, &(5..8)), &[3]);
    assert_runs(runs_for_range(&runs, 3, &(0..3)), &[1, 2]);
    assert_runs(runs_for_range(&runs, 3, &(2..10)), &[4, 1, 3]);
    assert_runs(runs_for_range(&runs, 9, &(0..8)), &[1, 7]);
}

#[test]
fn test_placeholder_line_runs() {
    let run = TextRun {
        len: 0,
        font: gpui::font(".SystemUIFont"),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    let runs = vec![
        TextRun {
            len: 2,
            ..run.clone()
        },
        TextRun {
            len: 2,
            ..run.clone()
        },
        TextRun { len: 1, ..run },
    ];

    let placeholder_runs = placeholder_line_runs("ab\n\nc", &runs);

    let lines = placeholder_runs
        .iter()
        .map(|(line, _)| *line)
        .collect::<Vec<_>>();
    assert_eq!(lines, vec!["ab", "", "c"]);

    let run_lengths = placeholder_runs
        .iter()
        .map(|(_, line_runs)| line_runs.iter().map(|run| run.len).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(run_lengths, vec![vec![2], vec![], vec![1]]);
}

#[test]
fn test_clip_styles_to_ranges() {
    let style = HighlightStyle::default();
    let styles = vec![(0..4, style), (4..10, style), (12..20, style)];

    // Ranges with a gap (a folded region) drop the gap coverage and split
    // styles that span a range edge.
    let clipped = clip_styles_to_ranges(styles.clone(), &[2..6, 14..18]);
    assert_eq!(
        clipped
            .iter()
            .map(|(range, _)| range.clone())
            .collect::<Vec<_>>(),
        vec![2..4, 4..6, 14..18]
    );

    // Styles fully inside the ranges are unchanged.
    let clipped = clip_styles_to_ranges(styles.clone(), &[0..20]);
    assert_eq!(
        clipped
            .iter()
            .map(|(range, _)| range.clone())
            .collect::<Vec<_>>(),
        vec![0..4, 4..10, 12..20]
    );

    // A single style spanning several ranges splits into one piece per range.
    let clipped = clip_styles_to_ranges(vec![(0..30, style)], &[5..10, 20..25]);
    assert_eq!(
        clipped
            .iter()
            .map(|(range, _)| range.clone())
            .collect::<Vec<_>>(),
        vec![5..10, 20..25]
    );

    assert!(clip_styles_to_ranges(styles, &[]).is_empty());
}

#[test]
fn test_empty_bottom_height_explicit_row_count() {
    // `Some(n)`: exactly `n` line-heights. Caller fully controls
    // the trailing empty space; viewport size doesn't amplify it.
    let line_height = px(20.);

    for rows in [0_usize, 1, 3, 8, 64] {
        let expected = rows as f32 * line_height;
        assert_eq!(
            empty_bottom_height(true, Some(rows), px(800.), line_height),
            expected,
        );
        // Tiny viewport: still exactly `n × line_height`, no floor
        // applied when caller supplied an explicit count.
        assert_eq!(
            empty_bottom_height(true, Some(rows), px(20.), line_height),
            expected,
        );
    }
}

#[test]
fn row_reveal_contains_the_whole_row_and_has_a_stable_offset() {
    let line_height = px(20.);
    let row_top = px(1000.);
    for viewport_height in [px(20.), px(30.), px(600.)] {
        for auto_grow in [false, true] {
            for surrounding in [None, Some(0), Some(50)] {
                let padding = cursor_surrounding_padding(
                    auto_grow,
                    surrounding,
                    viewport_visible_lines(viewport_height, line_height),
                    line_height,
                );
                for previous in [px(-1500.), px(-1000.), px(0.)] {
                    let offset =
                        reveal_row(previous, row_top, line_height, viewport_height, padding);
                    assert!(row_top + offset >= px(0.));
                    assert!(row_top + offset + line_height <= viewport_height);
                    assert_eq!(
                        reveal_row(offset, row_top, line_height, viewport_height, padding),
                        offset,
                        "unchanged caret must not oscillate",
                    );
                }
            }
        }
    }
}

#[test]
fn undersized_row_reveal_aligns_the_start_without_oscillating() {
    let offset = reveal_row(px(0.), px(80.), px(20.), px(10.), px(60.));
    assert_eq!(px(80.) + offset, px(0.));
    assert_eq!(
        reveal_row(offset, px(80.), px(20.), px(10.), px(60.)),
        offset
    );
}
