use super::*;

#[test]
fn test_label_below_zero_line() {
    // Bottom-aligned: positive bars grow up, leaving the space below free.
    assert!(label_below_zero_line(5., BarAlignment::Bottom));
    assert!(label_below_zero_line(0., BarAlignment::Bottom));
    assert!(!label_below_zero_line(-5., BarAlignment::Bottom));

    // Top-aligned bars grow the other way, so the sides swap.
    assert!(!label_below_zero_line(5., BarAlignment::Top));
    assert!(!label_below_zero_line(0., BarAlignment::Top));
    assert!(label_below_zero_line(-5., BarAlignment::Top));
}

#[test]
fn test_value_tick_positions() {
    // Both ends are included, so 5 ticks means 4 intervals.
    assert_eq!(
        value_tick_positions(10., 110., 5),
        vec![10., 35., 60., 85., 110.]
    );

    // Top-aligned charts have the baseline before the far edge.
    assert_eq!(value_tick_positions(110., 10., 3), vec![110., 60., 10.]);

    assert_eq!(value_tick_positions(0., 50., 2), vec![0., 50.]);
}

#[test]
fn test_min_length_extends_away_from_zero() {
    // A zero or tiny bar grows the way a positive one would.
    assert_eq!(
        extend_to_min_length(100., 100., false, BarAlignment::Bottom, 2.),
        98.
    );
    assert_eq!(
        extend_to_min_length(10., 10., false, BarAlignment::Top, 2.),
        12.
    );
    assert_eq!(
        extend_to_min_length(10., 10., false, BarAlignment::Left, 2.),
        12.
    );
    assert_eq!(
        extend_to_min_length(90., 90., false, BarAlignment::Right, 2.),
        88.
    );

    // A small negative bar grows to the other side of the zero line.
    assert_eq!(
        extend_to_min_length(50.5, 50., true, BarAlignment::Bottom, 2.),
        52.
    );

    // A bar already long enough is left alone.
    assert_eq!(
        extend_to_min_length(40., 100., false, BarAlignment::Bottom, 2.),
        40.
    );
}

#[test]
fn value_tick_labels_walk_the_domain_from_the_far_end() {
    use super::BarChart;

    let chart = BarChart::new([10., 20.])
        .band(|v| format!("{v}"))
        .value(|v| *v)
        .value_tick_count(3);
    assert_eq!(chart.value_tick_labels(), vec!["20", "10", "0"]);

    let money = chart.value_tick_format(|v| format!("${v:.0}"));
    assert_eq!(money.value_tick_labels(), vec!["$20", "$10", "$0"]);

    // Labels spread over every band, so they stay put as the data grows.
    assert_eq!(money.band_count(12).band_slots(), 12);
}

#[test]
fn a_band_count_keeps_each_bar_in_its_band() {
    use gpui::{Bounds, point, px, size};

    use super::BarChart;
    use crate::plot::{AxisLabelPlacement, scale::Scale};

    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(40.), px(100.)));
    let chart = |data: &[f64], count| {
        BarChart::new(data.to_vec())
            .band(|v| format!("{v}"))
            .value(|v| *v)
            .band_count(count)
    };

    // Two bars laid out for four bands take the first half of the width.
    let wide = chart(&[1., 2.], 2).band_scale(bounds).unwrap();
    let narrow = chart(&[1., 2.], 4).band_scale(bounds).unwrap();
    assert_eq!(narrow.band_width() * 2., wide.band_width());
    assert!(narrow.tick(&"2".to_string()).unwrap() < 20.);

    // A bar keeps its place as the data grows into the empty bands.
    let grown = chart(&[1., 2., 3.], 4).band_scale(bounds).unwrap();
    assert_eq!(grown.tick(&"2".to_string()), narrow.tick(&"2".to_string()));
    assert_eq!(grown.band_width(), narrow.band_width());

    // Labels inside the plot leave the bars their full width.
    let outside = chart(&[1., 2.], 2).value_axis(true);
    let inside = chart(&[1., 2.], 2)
        .value_axis(true)
        .value_axis_label_placement(AxisLabelPlacement::Inside);
    assert_eq!(outside.value_axis_gap(), super::VALUE_AXIS_GAP);
    assert_eq!(inside.value_axis_gap(), 0.);
}

/// A tooltip row shows its bar's color: a solid fill as is, a
/// `fill_gradient` by its first stop, and the default fill otherwise.
#[gpui::test]
fn the_tooltip_swatch_follows_the_bar_color(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let bars = || {
        BarChart::new([1., -2.])
            .band(|d: &f64| SharedString::from(format!("{d}")))
            .value(|d: &f64| *d)
    };
    let frame = Bounds::default();
    let bounds = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(100.)));
    let (default, solid, gradient, stops) = cx.update(|cx| {
        let gain = gpui::green();
        let loss = gpui::red();
        let default = bars().bar_color(&1., frame, bounds, cx);
        let solid = bars()
            .fill(move |d: &f64, _, _, _| if *d >= 0. { gain } else { loss })
            .bar_color(&-2., frame, bounds, cx);
        let gradient = bars()
            .fill(move |_: &f64, _, _, _| {
                linear_gradient(
                    0.,
                    gpui::linear_color_stop(gain, 0.),
                    gpui::linear_color_stop(loss, 1.),
                )
            })
            .bar_color(&1., frame, bounds, cx);
        let stops = bars()
            .fill_gradient(move |_: &f64, _, _| {
                [
                    gpui::linear_color_stop(gain, 0.),
                    gpui::linear_color_stop(loss, 1.),
                ]
            })
            .bar_color(&1., frame, bounds, cx);
        (default, solid, gradient, stops)
    });
    let chart_2 = cx.update(|cx| cx.theme().chart_2);

    assert_eq!(default, chart_2);
    assert_eq!(solid, gpui::red());
    assert_eq!(gradient, chart_2);
    assert_eq!(stops, gpui::green());
}

/// The tooltip reads each bar's frame as `paint` lays it out, so a `fill`
/// that reads the frame colors the swatch as it colors the bar.
#[test]
fn the_tooltip_reads_the_painted_bar_frame() {
    let bars = BarChart::new([1., -2.])
        .band(|d: &f64| SharedString::from(format!("{d}")))
        .value(|d: &f64| *d);
    let bounds = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(100.)));
    let band_scale = bars.band_scale(bounds).expect("bars have a band scale");
    let up = bars.bar_frame(&1., &band_scale, bounds).expect("a frame");
    let down = bars.bar_frame(&-2., &band_scale, bounds).expect("a frame");

    // Both grow from zero: one up, one down twice as far.
    assert_eq!(up.origin.y + up.size.height, down.origin.y);
    assert!((down.size.height - 2. * up.size.height).abs() < 0.01);
    assert!(up.origin.x < down.origin.x);
    assert_eq!(up.size.width, band_scale.band_width());
}
