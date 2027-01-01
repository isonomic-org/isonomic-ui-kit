use super::*;

fn map() -> (Vec<MetroStation>, Vec<MetroLine>) {
    (
        vec![
            MetroStation::new("brief", "Brief", 0, 1),
            MetroStation::new("split", "Split", 1, 1),
            MetroStation::new("code", "Code", 2, 0),
            MetroStation::new("notes", "Notes", 2, 2),
            MetroStation::new("review", "Review", 3, 1),
            MetroStation::new("review", "Again", 4, 1),
        ],
        vec![
            MetroLine::new("lead", "Lead", ["brief", "split", "review"]).at("review"),
            MetroLine::new("coder", "Coder", ["split", "code", "nowhere", "review"]).at("missing"),
            MetroLine::new("writer", "Writer", ["split", "notes", "review"])
                .status(LineStatus::Done),
            MetroLine::new("idle", "Idle", ["brief"]).status(LineStatus::Idle),
            MetroLine::new("lead", "Twice", ["brief"]),
        ],
    )
}

#[test]
fn cleaning_drops_repeats_and_unknown_stops() {
    let (stations, lines) = map();
    let (kept, routes) = clean(&stations, &lines);
    assert_eq!(kept.len(), 5);
    assert_eq!(routes.len(), 4);
    assert_eq!(routes[0].at, Some(2));
    assert_eq!(routes[1].stops, vec![1, 2, 4]);
    assert_eq!(routes[1].at, Some(0));
    assert_eq!(routes[2].at, Some(2));
    assert_eq!(routes[3].at, None);
}

#[test]
fn paths_bend_at_45_degrees_and_shared_legs_run_apart() {
    assert_eq!(octilinear((0., 0.), (100., 0.)), vec![(0., 0.), (100., 0.)]);
    let bend = octilinear((0., 0.), (100., 40.));
    assert_eq!(bend, vec![(0., 0.), (30., 0.), (70., 40.), (100., 40.)]);
    let moved = offset(&[(0., 0.), (10., 0.)], 5.);
    assert_eq!(moved, vec![(0., 5.), (10., 5.)]);

    let (stations, lines) = map();
    let (kept, routes) = clean(&stations, &lines);
    let geometry = lay_out(&kept, &routes, 900.);
    assert_eq!(geometry.legs.len(), 2 + 2 + 2);
    let pair = [
        MetroLine::new("a", "A", ["brief", "split"]),
        MetroLine::new("b", "B", ["split", "brief"]),
    ];
    let (kept2, routes2) = clean(&kept, &pair);
    let side = lay_out(&kept2, &routes2, 900.);
    let (a, b) = (&side.legs[0].points, &side.legs[1].points);
    assert_eq!((a[0].1 - b[1].1).abs(), SPREAD);
    // Every station has a name that doesn't overlap another.
    for (i, a) in geometry.labels.iter().enumerate() {
        for b in &geometry.labels[i + 1..] {
            let apart = a.left + a.width <= b.left
                || b.left + b.width <= a.left
                || a.top + LABEL_H <= b.top
                || b.top + LABEL_H <= a.top;
            assert!(apart);
        }
    }
}

#[test]
fn keys_walk_to_the_nearest_station() {
    let points = [(0., 50.), (100., 50.), (200., 0.), (200., 100.)];
    assert_eq!(step(0, "right", &points), Some(1));
    assert_eq!(step(1, "up", &points), Some(2));
    assert_eq!(step(1, "down", &points), Some(3));
    assert_eq!(step(0, "left", &points), None);
    assert_eq!(step(2, "home", &points), Some(0));
    assert_eq!(step(0, "end", &points), Some(3));
    assert_eq!(
        join_and(&["A".into(), "B".into(), "C".into()]),
        "A, B and C"
    );
}

#[test]
fn narrow_map_keeps_both_end_stations_inside_the_scrollable_grid() {
    let (stations, lines) = map();
    let (stations, routes) = clean(&stations, &lines);
    let width = minimum_width(&stations);
    assert_eq!(width, 2. * MARGIN_X + 3. * COL_MIN);
    let grid = lay_out(&stations, &routes, width);
    assert_eq!(grid.stations[0].0, MARGIN_X);
    assert_eq!(grid.stations[4].0, width - MARGIN_X);
}

#[test]
fn narrow_release_map_keeps_room_for_each_station_name() {
    let stations = [
        MetroStation::new("brief", "Brief", 0, 1),
        MetroStation::new("split", "Share out", 1, 1),
        MetroStation::new("fix", "Make patch", 2, 0).label_side(LabelSide::Above),
        MetroStation::new("tests", "Tests", 3, 0).label_side(LabelSide::Above),
        MetroStation::new("notes", "Sum it up", 2, 2),
        MetroStation::new("review", "Review", 4, 1),
        MetroStation::new("ship", "Ship", 5, 1).status(StationStatus::Waiting),
    ];
    let lines = [
        MetroLine::new("lead", "Lead", ["brief", "split", "review", "ship"]).at("ship"),
        MetroLine::new("coder", "Coder", ["split", "fix", "tests", "review"]),
        MetroLine::new("writer", "Writer", ["split", "notes", "review"]),
    ];
    let (stations, routes) = clean(&stations, &lines);
    // At 360px the gallery leaves a 286px viewport inside the map panel.
    let grid = lay_out(&stations, &routes, 286.);
    let width = minimum_width(&stations);
    // Rounded-up advances for the full names in the 13px body font.
    let advances = [28., 57., 68., 31., 56., 42., 26.];
    for (ix, label) in grid.labels.iter().enumerate() {
        assert!(label.width >= advances[ix] + 8., "{}", stations[ix].label);
        assert!(label.left >= 0. && label.left + label.width <= width);
        let x = grid.stations[ix].0;
        let left = label.left.min(x - HUB_R - 4.);
        let right = (label.left + label.width).max(x + HUB_R + 4.);
        assert!(right - left <= 286.);
        for other in &grid.labels[ix + 1..] {
            assert!(
                label.left + label.width <= other.left
                    || other.left + other.width <= label.left
                    || (label.top - other.top).abs() >= LABEL_H
            );
        }
    }
}

#[test]
fn edge_labels_stay_on_the_grid_and_use_the_requested_side_when_it_fits() {
    let stations = [
        MetroStation::new("start", "Starting point for the journey", 0, 0)
            .label_side(LabelSide::Left),
        MetroStation::new("end", "Destination of the journey", 1, 0).label_side(LabelSide::Right),
    ];
    let minimum = minimum_width(&stations);
    assert_eq!(minimum, 2. * MARGIN_X + COL_MAX);
    for width in [minimum, 2. * MARGIN_X + COL_MAX, 900.] {
        let grid = lay_out(&stations, &[], width);
        for label in &grid.labels {
            assert!(label.left >= 0. && label.left + label.width <= width);
        }
    }

    let wide = lay_out(&stations, &[], 900.);
    assert!(wide.labels[0].left + wide.labels[0].width < wide.stations[0].0);
    assert!(wide.labels[1].left > wide.stations[1].0);
}

#[test]
fn station_label_fits_the_body_font_in_one_line() {
    let mut label = render::station_label();
    let style = label.style();
    assert_eq!(style.size.height, Some(px(LABEL_H).into()));
    assert_eq!(style.text.line_height, Some(px(LABEL_H).into()));
    assert_eq!(
        style.text.font_size,
        div().text_body().style().text.font_size
    );
}
