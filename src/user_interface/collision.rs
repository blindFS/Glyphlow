//! Keeping hint boxes off each other, and finding frames that overlap.
//!
//! Resolution is a spatial grid plus a work queue: a box pushed into a new
//! collision is queued again, and the operation budget bounds the work.

use super::HintBox;
use crate::os_util::move_pointer;
use crate::util::Frame;
use rstar::{AABB, RTree, RTreeObject};
use std::collections::{HashMap, VecDeque};

pub const MAX_COLLISION_OPS: usize = 150;
/// Nudge overlapping boxes apart, with the pointer taking part as one more box.
///
/// The thresholds are estimated from the font rather than measured, because this
/// also runs before the boxes are laid out.
pub fn resolve_collisions(boxes: &mut Vec<HintBox>, digits: u32, margin_size: f64, font_size: f64) {
    let x_thres = font_size * digits as f64 * 0.8 + 2.0 * margin_size;
    let y_thres = font_size * 1.5 + 2.0 * margin_size;
    // A test has no pointer worth respecting, and reading the real one would make
    // the layout depend on where the mouse happens to be.
    #[cfg(not(test))]
    let pointer = crate::os_util::pointer_position();
    #[cfg(test)]
    let pointer: Option<(f64, f64)> = None;

    if let Some((x, y)) = pointer {
        boxes.push(HintBox::pseudo(x, y));
    }

    resolve_collisions_reactive(boxes, x_thres, y_thres, MAX_COLLISION_OPS);

    // The pointer cannot be hidden — a background process may not change the
    // cursor's visibility — so it is solved as one more box and then moved to
    // wherever the solve put it. Either way it leaves the list again.
    if let Some(before) = pointer
        && let Some(after) = boxes.pop()
        && (after.x, after.y) != before
    {
        move_pointer(after.x, after.y);
    }
}
/// The reactive part: a spatial grid to find neighbours cheaply, and a work
/// queue so a box pushed into a new collision is checked again.
fn resolve_collisions_reactive(boxes: &mut [HintBox], x_thres: f64, y_thres: f64, max_ops: usize) {
    if boxes.is_empty() {
        return;
    }

    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(boxes.len());
    let mut cell_coords = vec![(0, 0); boxes.len()];
    let mut queue = VecDeque::with_capacity(boxes.len());
    let mut in_queue = vec![true; boxes.len()];

    for (i, hb) in boxes.iter().enumerate() {
        if hb.disabled {
            continue;
        }
        let coords = (
            (hb.x / x_thres).floor() as i32,
            (hb.y / y_thres).floor() as i32,
        );
        cell_coords[i] = coords;
        grid.entry(coords).or_default().push(i);
        queue.push_back(i);
    }

    let mut ops_count = 0;

    while let Some(i) = queue.pop_front() {
        in_queue[i] = false;
        ops_count += 1;
        // Initial checking for each element doesn't count
        if ops_count > max_ops + boxes.len() {
            break;
        }

        let (cx, cy) = cell_coords[i];

        'outer: for dx in -1..=1 {
            for dy in -1..=1 {
                let target_cell = (cx + dx, cy + dy);

                let Some(neighbors) = grid.get(&target_cell) else {
                    continue;
                };
                for &j in neighbors {
                    if i == j {
                        continue;
                    }

                    let diff_x = boxes[i].x - boxes[j].x;
                    let diff_y = boxes[i].y - boxes[j].y;
                    let abs_dx = diff_x.abs();
                    let abs_dy = diff_y.abs();

                    if abs_dx < x_thres && abs_dy < y_thres {
                        let (shift_x, shift_y) = (x_thres - abs_dx, y_thres - abs_dy);

                        // Move in a less crowded direction
                        let x_m_count = grid.get(&(cx - 1, cy)).map(|v| v.len()).unwrap_or(0);
                        let x_p_count = grid.get(&(cx + 1, cy)).map(|v| v.len()).unwrap_or(0);
                        let y_m_count = grid.get(&(cx, cy - 1)).map(|v| v.len()).unwrap_or(0);
                        let y_p_count = grid.get(&(cx, cy + 1)).map(|v| v.len()).unwrap_or(0);

                        if x_m_count + x_p_count <= y_m_count + y_p_count {
                            let move_dist =
                                (shift_x / 2.0) * (if diff_x >= 0.0 { 1.0 } else { -1.0 });
                            boxes[i].x += move_dist;
                            boxes[i].delta.0 += move_dist;
                            boxes[j].x -= move_dist;
                            boxes[j].delta.0 -= move_dist;
                        } else {
                            let move_dist =
                                (shift_y / 2.0) * (if diff_y >= 0.0 { 1.0 } else { -1.0 });
                            boxes[i].y += move_dist;
                            boxes[i].delta.1 += move_dist;
                            boxes[j].y -= move_dist;
                            boxes[j].delta.1 -= move_dist;
                        }

                        update_and_requeue(
                            i,
                            boxes,
                            &mut cell_coords,
                            &mut grid,
                            &mut queue,
                            &mut in_queue,
                            (x_thres, y_thres),
                        );
                        update_and_requeue(
                            j,
                            boxes,
                            &mut cell_coords,
                            &mut grid,
                            &mut queue,
                            &mut in_queue,
                            (x_thres, y_thres),
                        );

                        // After moving i, we should re-fetch its new neighbors
                        // breaking here allows the next loop to handle i's new position
                        break 'outer;
                    }
                }
            }
        }
    }
}
/// Move `idx` to its new grid cell and queue it for another collision check.
fn update_and_requeue(
    idx: usize,
    boxes: &[HintBox],
    cell_coords: &mut [(i32, i32)],
    grid: &mut HashMap<(i32, i32), Vec<usize>>,
    queue: &mut VecDeque<usize>,
    in_queue: &mut [bool],
    thres: (f64, f64),
) {
    let old_c = cell_coords[idx];
    let (xt, yt) = thres;
    let new_c = (
        (boxes[idx].x / xt).floor() as i32,
        (boxes[idx].y / yt).floor() as i32,
    );

    if old_c != new_c {
        if let Some(list) = grid.get_mut(&old_c)
            && let Some(pos) = list.iter().position(|&x| x == idx)
        {
            list.swap_remove(pos);
        }
        grid.entry(new_c).or_default().push(idx);
        cell_coords[idx] = new_c;
    }

    if !in_queue[idx] {
        queue.push_back(idx);
        in_queue[idx] = true;
    }
}
/// A wrapper to link a Frame reference to its original index in the slice
struct IndexedFrame {
    idx: usize,
    frame: Frame,
}

impl RTreeObject for IndexedFrame {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners(
            [self.frame.top_left.x, self.frame.top_left.y],
            [self.frame.bottom_right.x, self.frame.bottom_right.y],
        )
    }
}
fn find_overlaps_helper(boxes: Vec<IndexedFrame>, min_size: f64) -> Vec<(usize, usize, Frame)> {
    let mut overlaps = Vec::new();
    if boxes.is_empty() {
        return overlaps;
    }

    // Bulk load the R*-Tree. This runs in O(N log N) and builds
    // a structurally optimized tree with excellent cache locality.
    let tree = RTree::bulk_load(boxes);

    // Query the tree for intersections
    for item in tree.iter() {
        let query = tree.locate_in_envelope_intersecting(item.envelope());

        for other in query {
            // Deduplication
            if item.idx < other.idx
                && let Some(inter_frame) = item.frame.intersect(&other.frame)
                // Only count a real overlap: a sliver of contact thinner than
                // `min_size` on either axis does not count.
                && {
                    let (w, h) = inter_frame.size();
                    w >= min_size && h >= min_size
                }
            {
                overlaps.push((item.idx, other.idx, inter_frame));
            }
        }
    }

    overlaps
}
/// Pairs of hint boxes whose frames overlap by at least `min_size` on both axes,
/// with the overlapping frame.
pub fn find_overlaps(hint_boxes: &[HintBox], min_size: f64) -> Vec<(usize, usize, Frame)> {
    let frames = hint_boxes
        .iter()
        .enumerate()
        .map(|(idx, b)| IndexedFrame {
            idx,
            frame: b.frame,
        })
        .collect();
    find_overlaps_helper(frames, min_size)
}
#[cfg(test)]
mod collision_tests {
    use super::*;
    use rstest::rstest;

    fn mock_box(idx: usize, x: f64, y: f64) -> HintBox {
        HintBox::new(
            idx,
            format!("Box{}", idx),
            x,
            y,
            Frame::new(0.0, 0.0, 0.0, 0.0),
            None,
        )
    }

    /// The invariant the resolver exists to establish: every pair ends up
    /// separated by at least the threshold on *some* axis.
    fn assert_no_pair_collides(boxes: &[HintBox], x_thres: f64, y_thres: f64) {
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
                assert!(
                    dx >= x_thres || dy >= y_thres,
                    "boxes {} and {} still collide: dx = {dx}, dy = {dy}",
                    a.idx,
                    b.idx
                );
            }
        }
    }

    /// Every pair must be separated. The cases are the arrangements that matter;
    /// in `straddling_a_grid_cell` the cell boundary must not hide the overlap
    /// from the grid lookup.
    #[rstest]
    #[case::simple_pair(vec![(0, 100.0, 100.0), (1, 105.0, 100.0)], 100)]
    #[case::chain_reaction(vec![(0, 100.0, 100.0), (1, 108.0, 100.0), (2, 116.0, 100.0)], 500)]
    #[case::straddling_a_grid_cell(vec![(0, 9.9, 10.0), (1, 10.1, 10.0)], 100)]
    fn separates_every_overlapping_pair(
        #[case] spec: Vec<(usize, f64, f64)>,
        #[case] max_ops: usize,
    ) {
        let mut boxes: Vec<HintBox> = spec
            .into_iter()
            .map(|(idx, x, y)| mock_box(idx, x, y))
            .collect();

        resolve_collisions_reactive(&mut boxes, 10.0, 10.0, max_ops);

        assert_no_pair_collides(&boxes, 10.0, 10.0);
    }

    /// Two boxes 5px apart are separated along whichever axis needs the smaller
    /// nudge: X needs 5px and Y would need 10px, so Y must be left alone.
    #[test]
    fn separates_along_the_axis_needing_the_smaller_nudge() {
        let mut boxes = vec![mock_box(0, 100.0, 100.0), mock_box(1, 105.0, 100.0)];

        resolve_collisions_reactive(&mut boxes, 10.0, 10.0, 100);

        assert_eq!(boxes[0].y, 100.0, "Y must not move when X is cheaper");
        assert_no_pair_collides(&boxes, 10.0, 10.0);
    }

    #[test]
    fn test_no_collision_stays_put() {
        let mut boxes = vec![mock_box(0, 100.0, 100.0), mock_box(1, 200.0, 200.0)];

        let original_x = boxes[0].x;
        resolve_collisions_reactive(&mut boxes, 10.0, 10.0, 100);

        assert_eq!(
            boxes[0].x, original_x,
            "Box should not move if no collision exists"
        );
    }

    /// Ten boxes stacked on one point can never all be separated, so `max_ops`
    /// has to cut the loop short instead of spinning forever.
    #[test]
    fn max_ops_budget_terminates_deterministically() {
        let stacked = || {
            (0..10)
                .map(|i| mock_box(i, 100.0, 100.0))
                .collect::<Vec<_>>()
        };

        let mut first = stacked();
        resolve_collisions_reactive(&mut first, 10.0, 10.0, 50);

        let mut second = stacked();
        resolve_collisions_reactive(&mut second, 10.0, 10.0, 50);

        assert_eq!(first.len(), 10, "boxes must not be dropped");
        for (a, b) in first.iter().zip(&second) {
            assert_eq!((a.x, a.y), (b.x, b.y), "resolution is not deterministic");
            assert!(
                a.x.is_finite() && a.y.is_finite(),
                "box {} ended up at a non-finite position",
                a.idx
            );
        }
    }
}
#[cfg(test)]
mod find_overlaps_tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    fn assert_frame_eq(
        actual: &Frame,
        expected_x1: f64,
        expected_y1: f64,
        expected_x2: f64,
        expected_y2: f64,
    ) {
        assert!(
            approx_eq(actual.top_left.x, expected_x1),
            "Expected x1: {}, got: {}",
            expected_x1,
            actual.top_left.x
        );
        assert!(
            approx_eq(actual.top_left.y, expected_y1),
            "Expected y1: {}, got: {}",
            expected_y1,
            actual.top_left.y
        );
        assert!(
            approx_eq(actual.bottom_right.x, expected_x2),
            "Expected x2: {}, got: {}",
            expected_x2,
            actual.bottom_right.x
        );
        assert!(
            approx_eq(actual.bottom_right.y, expected_y2),
            "Expected y2: {}, got: {}",
            expected_y2,
            actual.bottom_right.y
        );
    }

    fn to_indexed_frames(frames: &[Frame]) -> Vec<IndexedFrame> {
        frames
            .iter()
            .enumerate()
            .map(|(i, f)| IndexedFrame { idx: i, frame: *f })
            .collect()
    }

    #[test]
    fn test_zero_area_intersections() {
        let boxes = vec![
            Frame::new(0.0, 0.0, 10.0, 10.0),   // Box 0
            Frame::new(10.0, 0.0, 20.0, 10.0), // Box 1: Shares a vertical edge segment with Box 0 at X = 10.0
            Frame::new(10.0, 10.0, 20.0, 20.0), // Box 2: Shares exactly one corner vertex with Box 0 at (10.0, 10.0)
        ];
        let boxes = to_indexed_frames(&boxes);

        let mut results = find_overlaps_helper(boxes, 0.0);
        results.sort_by_key(|(u, v, _)| (*u, *v));

        // Expected overlaps:
        // - Box 0 & Box 1 (Line intersection at X=10 from Y=0 to 10)
        // - Box 0 & Box 2 (Point intersection at X=10, Y=10)
        // - Box 1 & Box 2 (Line intersection at Y=10 from X=10 to 20)
        assert_eq!(results.len(), 3);

        // 0 & 1
        assert_eq!(results[0].0, 0);
        assert_eq!(results[0].1, 1);
        assert_frame_eq(&results[0].2, 10.0, 0.0, 10.0, 10.0);

        // 0 & 2
        assert_eq!(results[1].0, 0);
        assert_eq!(results[1].1, 2);
        assert_frame_eq(&results[1].2, 10.0, 10.0, 10.0, 10.0);

        // 1 & 2
        assert_eq!(results[2].0, 1);
        assert_eq!(results[2].1, 2);
        assert_frame_eq(&results[2].2, 10.0, 10.0, 20.0, 10.0);
    }

    #[test]
    fn test_concentric_nested_boxes() {
        let boxes = vec![
            Frame::new(0.0, 0.0, 100.0, 100.0), // Box 0: Outer
            Frame::new(20.0, 20.0, 80.0, 80.0), // Box 1: Middle
            Frame::new(40.0, 40.0, 60.0, 60.0), // Box 2: Inner
        ];
        let boxes = to_indexed_frames(&boxes);

        let mut results = find_overlaps_helper(boxes, 0.0);
        results.sort_by_key(|(u, v, _)| (*u, *v));

        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_thin_cross_intersection() {
        let boxes = vec![
            Frame::new(0.0, 45.0, 100.0, 55.0), // Box 0: Ultra-wide horizontal strip
            Frame::new(45.0, 0.0, 55.0, 100.0), // Box 1: Ultra-tall vertical strip
        ];
        let boxes = to_indexed_frames(&boxes);

        let results = find_overlaps_helper(boxes, 0.0);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, 0);
        assert_eq!(results[0].1, 1);
        // The intersection must be only the shared center square
        assert_frame_eq(&results[0].2, 45.0, 45.0, 55.0, 55.0);
    }

    #[test]
    fn test_floating_point_epsilon_near_miss() {
        let epsilon = 1e-11;
        let boxes = vec![
            Frame::new(0.0, 0.0, 10.0, 10.0),
            // Starts exactly an epsilon past the right boundary of Box 0
            Frame::new(10.0 + epsilon, 0.0, 20.0, 10.0),
        ];
        let boxes = to_indexed_frames(&boxes);

        let results = find_overlaps_helper(boxes, 0.0);

        // Must be completely empty since they do not touch
        assert!(
            results.is_empty(),
            "Found false positive intersection due to floating point drift."
        );
    }
}
