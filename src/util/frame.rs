//! The rectangle every layer of Glyphlow agrees on.
//!
//! [`Frame`] is an axis-aligned rectangle in AX screen coordinates (top-left
//! origin). It is the currency between the accessibility tree, the hint layout
//! and the drawing layers, so it gets a file of its own rather than living
//! inside any one of them.

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use std::{
    cmp::Ordering,
    hash::{Hash, Hasher},
};

/// An axis-aligned rectangle in AX screen coordinates (top-left origin). The
/// layer coordinates the UI draws in are bottom-left, and
/// [`crate::user_interface::calibrated_origin`] is the only place that converts.
#[derive(Debug, Clone, PartialEq, Copy, Default)]
pub struct Frame {
    pub top_left: CGPoint,
    pub bottom_right: CGPoint,
}

impl Eq for Frame {}

impl Hash for Frame {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for value in [
            self.top_left.x,
            self.top_left.y,
            self.bottom_right.x,
            self.bottom_right.y,
        ] {
            // `Eq` treats `-0.0` and `0.0` as equal, so they must hash alike.
            if value == 0.0 { 0 } else { value.to_bits() }.hash(state);
        }
    }
}

impl PartialOrd for Frame {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Frame {
    // Compare the bottom left point, y coordinate first, then x
    fn cmp(&self, other: &Self) -> Ordering {
        let y1 = self.bottom_right.y;
        let y2 = other.bottom_right.y;
        let x1 = self.top_left.x;
        let x2 = other.top_left.x;

        y1.total_cmp(&y2).then_with(|| x1.total_cmp(&x2))
    }
}

impl Frame {
    pub fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Frame {
            top_left: CGPoint { x: x1, y: y1 },
            bottom_right: CGPoint { x: x2, y: y2 },
        }
    }

    pub fn size(&self) -> (f64, f64) {
        (
            self.bottom_right.x - self.top_left.x,
            self.bottom_right.y - self.top_left.y,
        )
    }

    pub fn area(&self) -> f64 {
        let (w, h) = self.size();
        w * h
    }

    pub fn to_cgrect(self) -> CGRect {
        let (w, h) = self.size();
        CGRect::new(self.top_left, CGSize::new(w, h))
    }

    pub fn from_cgrect(rect: &CGRect) -> Self {
        let CGRect { origin, size } = rect;
        Self::new(
            origin.x,
            origin.y,
            origin.x + size.width,
            origin.y + size.height,
        )
    }

    pub fn center(&self) -> (f64, f64) {
        (
            (self.top_left.x + self.bottom_right.x) / 2.0,
            (self.top_left.y + self.bottom_right.y) / 2.0,
        )
    }

    /// Calculate the boundaries of the potential intersection
    pub fn intersect(&self, other: &Frame) -> Option<Self> {
        let inter_x1 = self.top_left.x.max(other.top_left.x);
        let inter_y1 = self.top_left.y.max(other.top_left.y);
        let inter_x2 = self.bottom_right.x.min(other.bottom_right.x);
        let inter_y2 = self.bottom_right.y.min(other.bottom_right.y);

        if inter_x1 <= inter_x2 && inter_y1 <= inter_y2 {
            Some(Frame::new(inter_x1, inter_y1, inter_x2, inter_y2))
        } else {
            None
        }
    }

    pub fn union(&self, other: &Frame) -> Self {
        Frame::new(
            self.top_left.x.min(other.top_left.x),
            self.top_left.y.min(other.top_left.y),
            self.bottom_right.x.max(other.bottom_right.x),
            self.bottom_right.y.max(other.bottom_right.y),
        )
    }

    pub fn union_of_frames(frames: &[Frame]) -> Self {
        let mut iter = frames.iter();
        let first = iter.next().copied().unwrap_or_default();
        iter.fold(first, |acc, f| acc.union(f))
    }

    pub fn contains(&self, other: &Frame) -> bool {
        self.top_left.x <= other.top_left.x
            && self.top_left.y <= other.top_left.y
            && self.bottom_right.x >= other.bottom_right.x
            && self.bottom_right.y >= other.bottom_right.y
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use rstest::rstest;
    use std::cmp::Ordering;

    /// `Ord` compares `bottom_right.y` first and only falls back to
    /// `top_left.x`, so vertical position always wins. `MIN_HEIGHT_THRESHOLD`
    /// plays no part in ordering — it is only used when guessing font height.
    #[rstest]
    #[case::vertical_priority(
        Frame::new(0.0, 0.0, 10.0, 50.0),
        Frame::new(100.0, 0.0, 110.0, 20.0),
        Ordering::Greater
    )]
    #[case::same_y_falls_back_to_x(
        Frame::new(10.0, 0.0, 20.0, 15.0),
        Frame::new(50.0, 0.0, 60.0, 15.0),
        Ordering::Less
    )]
    #[case::differing_y_ignores_x(
        Frame::new(10.0, 0.0, 20.0, 15.0),
        Frame::new(50.0, 0.0, 60.0, 16.0),
        Ordering::Less
    )]
    fn ordering_is_y_then_x(#[case] a: Frame, #[case] b: Frame, #[case] expected: Ordering) {
        assert_eq!(a.cmp(&b), expected);
        assert_eq!(
            b.cmp(&a),
            expected.reverse(),
            "ordering must be antisymmetric"
        );
    }

    /// The bounds check is inclusive (`<=`), so frames that merely touch —
    /// sharing an edge, or even a single corner — still count as intersecting.
    /// The result is a possibly zero-width or zero-height frame.
    #[rstest]
    #[case::partial_overlap(
        Frame::new(0.0, 0.0, 10.0, 10.0),
        Frame::new(5.0, 5.0, 15.0, 15.0),
        Some(Frame::new(5.0, 5.0, 10.0, 10.0))
    )]
    #[case::disjoint_on_both_axes(
        Frame::new(0.0, 0.0, 5.0, 5.0),
        Frame::new(10.0, 10.0, 15.0, 15.0),
        None
    )]
    #[case::x_overlaps_but_y_is_separated(
        Frame::new(0.0, 0.0, 50.0, 10.0),
        Frame::new(10.0, 20.0, 40.0, 30.0),
        None
    )]
    #[case::sharing_a_vertical_edge(
        Frame::new(0.0, 0.0, 10.0, 10.0),
        Frame::new(10.0, 0.0, 20.0, 10.0),
        Some(Frame::new(10.0, 0.0, 10.0, 10.0))
    )]
    #[case::zero_width_frame_inside(
        Frame::new(0.0, 0.0, 10.0, 10.0),
        Frame::new(5.0, 0.0, 5.0, 10.0),
        Some(Frame::new(5.0, 0.0, 5.0, 10.0))
    )]
    #[case::fully_contained(
        Frame::new(0.0, 0.0, 100.0, 100.0),
        Frame::new(20.0, 20.0, 50.0, 50.0),
        Some(Frame::new(20.0, 20.0, 50.0, 50.0))
    )]
    #[case::identical(
        Frame::new(10.0, 10.0, 20.0, 20.0),
        Frame::new(10.0, 10.0, 20.0, 20.0),
        Some(Frame::new(10.0, 10.0, 20.0, 20.0))
    )]
    #[case::overlapping_strip(
        Frame::new(0.0, 0.0, 20.0, 100.0),
        Frame::new(10.0, 0.0, 30.0, 100.0),
        Some(Frame::new(10.0, 0.0, 20.0, 100.0))
    )]
    #[case::negative_coordinates(
        Frame::new(-50.0, -50.0, -10.0, -10.0),
        Frame::new(-20.0, -20.0, 10.0, 10.0),
        Some(Frame::new(-20.0, -20.0, -10.0, -10.0))
    )]
    fn intersect_is_inclusive_and_commutative(
        #[case] a: Frame,
        #[case] b: Frame,
        #[case] expected: Option<Frame>,
    ) {
        assert_eq!(a.intersect(&b), expected);
        assert_eq!(
            b.intersect(&a),
            expected,
            "intersection must be commutative"
        );
    }

    #[test]
    fn test_sorting() {
        let mut frames = [
            Frame::new(100.0, 0.0, 110.0, 100.0), // Far right, but very high Y (Last)
            Frame::new(10.0, 0.0, 20.0, 10.0),    // Left, low Y (First)
            Frame::new(50.0, 0.0, 60.0, 10.0),    // Right, low Y (Second)
        ];

        frames.sort();

        assert_eq!(frames[0].top_left.x, 10.0);
        assert_eq!(frames[1].top_left.x, 50.0);
        assert_eq!(frames[2].top_left.x, 100.0);
    }

    /// Regression: the comparison was not a total order, so `sort` could panic.
    /// These frames are the counter-example that used to trigger it.
    #[test]
    fn test_total_order_is_consistent_for_sorting() {
        let a = Frame::new(10.0, 80.0, 20.0, 100.0);
        let b = Frame::new(0.0, 100.0, 10.0, 105.0);
        let c = Frame::new(0.0, 90.0, 10.0, 110.0);

        // Transitivity: a < b and b < c must imply a < c.
        assert_eq!(a.cmp(&b), Ordering::Less);
        assert_eq!(b.cmp(&c), Ordering::Less);
        assert_eq!(a.cmp(&c), Ordering::Less);

        let mut frames = [a, b, c];
        frames.sort();
        assert_eq!(frames, [a, b, c]);
    }

    /// `contains` is inclusive on all four edges, matching `intersect`. The
    /// element explorer's early-stop relies on this: a parent whose frame only
    /// *touches* the child's still counts as containing it.
    #[rstest]
    #[case::strictly_inside(true, Frame::new(10.0, 10.0, 20.0, 20.0))]
    #[case::identical(true, Frame::new(0.0, 0.0, 100.0, 100.0))]
    #[case::touching_the_right_edge(true, Frame::new(50.0, 0.0, 100.0, 100.0))]
    #[case::touching_the_bottom_edge(true, Frame::new(0.0, 50.0, 100.0, 100.0))]
    #[case::one_pixel_past_the_right_edge(false, Frame::new(50.0, 0.0, 100.1, 100.0))]
    #[case::one_pixel_past_the_left_edge(false, Frame::new(-0.1, 0.0, 50.0, 100.0))]
    fn containment_is_inclusive_on_every_edge(#[case] expected: bool, #[case] inner: Frame) {
        let outer = Frame::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(outer.contains(&inner), expected);
    }

    /// The overlay frame is the union of every screen, and it is the coordinate
    /// space every hint box, ripple and cursor trail is drawn in — so a wrong
    /// union misplaces all of them.
    #[rstest]
    #[case::single_screen(
        vec![Frame::new(0.0, 0.0, 1920.0, 1080.0)],
        Frame::new(0.0, 0.0, 1920.0, 1080.0)
    )]
    #[case::screens_side_by_side(
        vec![Frame::new(0.0, 0.0, 1920.0, 1080.0), Frame::new(1920.0, 0.0, 3840.0, 1080.0)],
        Frame::new(0.0, 0.0, 3840.0, 1080.0)
    )]
    #[case::screen_to_the_left(
        vec![Frame::new(-1920.0, 0.0, 0.0, 1080.0), Frame::new(0.0, 0.0, 1920.0, 1080.0)],
        Frame::new(-1920.0, 0.0, 1920.0, 1080.0)
    )]
    fn unions_every_screen_into_one_overlay(#[case] screens: Vec<Frame>, #[case] expected: Frame) {
        assert_eq!(Frame::union_of_frames(&screens), expected);
    }
}
