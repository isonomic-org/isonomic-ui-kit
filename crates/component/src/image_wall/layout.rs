// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lays pictures of mixed shapes out in rows that fill the width.

use std::ops::Range;

use gpui::{Bounds, Pixels, Size, point, px, size};

/// The narrowest and widest a tile gets, width over height. A picture beyond
/// them is cropped, so a long strip does not flatten its whole row.
const NARROWEST: f32 = 0.4;
const WIDEST: f32 = 4.;

/// How much taller than asked a row may get to avoid cropping or gaps.
const TALLEST: f32 = 1.5;

/// `ratio` as a tile uses it; square when there is none to go by.
pub(super) fn tile_ratio(ratio: Option<f32>) -> f32 {
    match ratio {
        Some(ratio) if ratio.is_finite() && ratio > 0. => ratio.clamp(NARROWEST, WIDEST),
        _ => 1.,
    }
}

/// The narrowest tile of the highest row, which a picture has to cover to be
/// sharp in any tile.
pub(super) fn largest_tile(target: Pixels) -> Size<Pixels> {
    let height = target * TALLEST;
    size(height * NARROWEST, height)
}

/// One row of tiles, all the same height.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    /// The tiles in it.
    pub(super) tiles: Range<usize>,
    pub(super) top: Pixels,
    pub(super) height: Pixels,
}

impl Row {
    pub(super) fn bottom(&self) -> Pixels {
        self.top + self.height
    }
}

/// Splits tiles into rows `width` wide and close to `target` high.
///
/// The tiles keep their order. Each row is made exactly as wide as the wall by
/// making it a little higher or lower; the last one keeps the height asked for
/// when it is not full.
pub(super) fn rows(ratios: &[f32], width: Pixels, target: Pixels, gap: Pixels) -> Vec<Row> {
    let mut rows = Vec::new();
    if width <= px(0.) || target <= px(0.) {
        return rows;
    }
    let height_of = |tiles: Range<usize>| {
        let gaps = gap * (tiles.len().saturating_sub(1)) as f32;
        let ratio: f32 = ratios[tiles].iter().sum();
        (width - gaps).max(px(1.)) / ratio
    };
    let mut top = px(0.);
    let mut start = 0;
    let mut push = |tiles: Range<usize>, height: f32| {
        let height = px(height.max(1.));
        rows.push(Row { tiles, top, height });
        top += height + gap;
    };
    for end in 1..=ratios.len() {
        if end <= start {
            continue;
        }
        let full = f32::from(height_of(start..end));
        let target = f32::from(target);
        if full > target {
            continue;
        }
        // The row is full. It reads better without its last tile when that
        // leaves it closer to the height asked for.
        let without = (end - start > 1).then(|| f32::from(height_of(start..end - 1)));
        match without {
            Some(higher) if higher <= target * TALLEST && higher - target < target - full => {
                push(start..end - 1, higher);
                start = end - 1;
                // The tile left over may fill a row by itself.
                let alone = f32::from(height_of(start..end));
                if alone <= target {
                    push(start..end, alone);
                    start = end;
                }
            }
            _ => {
                push(start..end, full);
                start = end;
            }
        }
    }
    if start < ratios.len() {
        push(start..ratios.len(), f32::from(target));
    }
    rows
}

/// Where each tile of `row` goes, from the wall's top and leading corner.
pub(super) fn tiles(row: &Row, ratios: &[f32], gap: Pixels) -> Vec<Bounds<Pixels>> {
    let mut left = px(0.);
    ratios[row.tiles.clone()]
        .iter()
        .map(|ratio| {
            let width = row.height * *ratio;
            let bounds = Bounds::new(point(left, row.top), size(width, row.height));
            left += width + gap;
            bounds
        })
        .collect()
}

/// The rows any part of which is between `top` and `bottom`.
pub(super) fn visible(rows: &[Row], top: Pixels, bottom: Pixels) -> Range<usize> {
    let first = rows.partition_point(|row| row.bottom() < top);
    let last = rows.partition_point(|row| row.top <= bottom);
    first..last.max(first)
}

/// The tile above or below `tile` whose middle is closest to its own.
pub(super) fn beside(
    rows: &[Row],
    ratios: &[f32],
    gap: Pixels,
    tile: usize,
    below: bool,
) -> Option<usize> {
    let at = rows.iter().position(|row| row.tiles.contains(&tile))?;
    let other = if below {
        rows.get(at + 1)?
    } else {
        rows.get(at.checked_sub(1)?)?
    };
    let middle = tiles(&rows[at], ratios, gap)[tile - rows[at].tiles.start]
        .center()
        .x;
    let (nearest, _) = tiles(other, ratios, gap)
        .into_iter()
        .map(|bounds| f32::from((bounds.center().x - middle).abs()))
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(other.tiles.start + nearest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: Pixels = px(8.);

    fn right_edge(row: &Row, ratios: &[f32]) -> f32 {
        tiles(row, ratios, GAP).last().unwrap().right().into()
    }

    #[test]
    fn every_tile_is_placed_once_in_order_and_full_rows_reach_the_edge() {
        let ratios: Vec<f32> = (0..97)
            .map(|ix| [1.5, 0.66, 1., 2.4, 0.5, 1.33][ix * 7 % 6])
            .collect();
        for width in [90., 320., 777., 1600.] {
            let rows = rows(&ratios, px(width), px(180.), GAP);
            let order: Vec<usize> = rows.iter().flat_map(|row| row.tiles.clone()).collect();
            assert_eq!(order, (0..97).collect::<Vec<_>>(), "at {width}");
            for (row, next) in rows.iter().zip(&rows[1..]) {
                assert!((right_edge(row, &ratios) - width).abs() < 0.1, "at {width}");
                assert!(row.height <= px(180. * TALLEST));
                assert!((next.top - row.bottom() - GAP).abs() < px(0.01));
            }
            let last = rows.last().unwrap();
            assert!(right_edge(last, &ratios) <= width + 0.1);
        }
    }

    #[test]
    fn a_short_last_row_keeps_its_height() {
        let rows = rows(&[1., 1.], px(1000.), px(200.), GAP);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].height, px(200.));
    }

    #[test]
    fn nothing_to_lay_out_gives_no_rows() {
        assert!(rows(&[], px(500.), px(200.), GAP).is_empty());
        assert!(rows(&[1.], px(0.), px(200.), GAP).is_empty());
        assert!(rows(&[1.], px(500.), px(0.), GAP).is_empty());
    }

    #[test]
    fn odd_shapes_are_kept_within_reason() {
        assert_eq!(tile_ratio(None), 1.);
        assert_eq!(tile_ratio(Some(f32::NAN)), 1.);
        assert_eq!(tile_ratio(Some(0.)), 1.);
        assert_eq!(tile_ratio(Some(40.)), WIDEST);
        assert_eq!(tile_ratio(Some(0.01)), NARROWEST);
        assert_eq!(tile_ratio(Some(1.5)), 1.5);
    }

    #[test]
    fn only_rows_in_view_are_drawn() {
        let rows = rows(&[1.; 40], px(832.), px(202.), GAP);
        assert_eq!(rows.len(), 10);
        assert_eq!(visible(&rows, px(0.), px(300.)), 0..2);
        assert_eq!(visible(&rows, px(430.), px(600.)), 2..3);
        assert_eq!(visible(&rows, px(99_000.), px(99_300.)), 10..10);
    }

    #[test]
    fn up_and_down_go_to_the_nearest_tile() {
        // Two wide tiles over four square ones.
        let ratios = [2., 2., 1., 1., 1., 1.];
        let rows = rows(&ratios, px(824.), px(206.), GAP);
        assert_eq!(rows[0].tiles, 0..2);
        assert_eq!(beside(&rows, &ratios, GAP, 1, true), Some(4));
        assert_eq!(beside(&rows, &ratios, GAP, 2, false), Some(0));
        assert_eq!(beside(&rows, &ratios, GAP, 5, false), Some(1));
        assert_eq!(beside(&rows, &ratios, GAP, 0, false), None);
        assert_eq!(beside(&rows, &ratios, GAP, 5, true), None);
        assert_eq!(beside(&rows, &ratios, GAP, 60, true), None);
    }
}
