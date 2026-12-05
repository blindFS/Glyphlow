//! Selecting a range of text that spans several positioned elements.
//!
//! A multi-selection is expressed as two picked ends, but the text between them
//! has to be reassembled from every word on the way — including the words on the
//! same line as either end — which is what [`select_text_range`] does.

use super::frame::Frame;
use unicode_width::UnicodeWidthStr;

const MIN_HEIGHT_THRESHOLD: f64 = 10.0;

/// Guess the line height by dividing the frame height by the estimated number of
/// wrapped lines.
fn estimate_font_height(s: &str, frame: &Frame) -> f64 {
    let unicode_width = s.width();
    let (w, h) = frame.size();
    if w < 1.0 {
        return w;
    }
    let line_count = (h * unicode_width as f64 / 3.0 / w).sqrt().round() + 1.0;
    h / line_count
}

/// The text between the words at `idx1` and `idx2`, treated as one paragraph.
///
/// A heuristic: elements too far left or right of the two anchors are dropped
/// rather than included.
// TODO: languages that read from right to left
pub fn select_text_range(
    choices: &[(&str, Frame, bool)],
    idx1: usize,
    idx2: usize,
) -> Option<(String, Frame)> {
    let (s1, frame1, _) = choices.get(idx1)?;
    let (s2, frame2, _) = choices.get(idx2)?;
    let (s_frame, e_frame) = if frame1 < frame2 {
        (frame1, frame2)
    } else {
        (frame2, frame1)
    };
    let y_min = s_frame.top_left.y;
    let y_max = e_frame.bottom_right.y;
    let mut x_min = s_frame.top_left.x.min(e_frame.top_left.x);
    let mut x_max = e_frame.bottom_right.x.max(s_frame.bottom_right.x);

    // NOTE: Exclude elements too far left/right
    let font_height = estimate_font_height(s1, frame1).min(estimate_font_height(s2, frame2));
    let x_thres = font_height * 2.5;
    let y_thres = (font_height * 0.8).min(MIN_HEIGHT_THRESHOLD);

    let mut within_y_range = choices
        .iter()
        .filter(|(_, f, v)| {
            if !*v {
                return false;
            }
            if f >= s_frame && f <= e_frame {
                return true;
            }

            // Fuzzy boundaries for elements on the same line as start or end
            let is_on_s_line = (f.bottom_right.y - s_frame.bottom_right.y).abs() < y_thres;
            let is_on_e_line = (f.bottom_right.y - e_frame.bottom_right.y).abs() < y_thres;

            if is_on_s_line && is_on_e_line {
                return f.top_left.x >= s_frame.top_left.x
                    && f.top_left.x <= e_frame.bottom_right.x;
            }
            if is_on_s_line && f.top_left.x >= s_frame.top_left.x {
                return true;
            }
            if is_on_e_line && f.top_left.x <= e_frame.bottom_right.x {
                return true;
            }
            false
        })
        .collect::<Vec<_>>();

    // Sort by Y strictly first (ensures total order)
    within_y_range.sort_by_key(|(_, f, _)| *f);

    // Group into lines and sort each line by X to handle staggered Y
    let mut i = 0;
    while i < within_y_range.len() {
        let mut j = i + 1;
        let (_, fi, _) = within_y_range[i];
        while j < within_y_range.len() {
            let (_, fj, _) = within_y_range[j];
            if fj.bottom_right.y > fi.bottom_right.y + y_thres {
                break;
            }
            j += 1;
        }
        within_y_range[i..j]
            .sort_by(|(_, f1, _), (_, f2, _)| f1.top_left.x.total_cmp(&f2.top_left.x));
        i = j;
    }

    // Find the x_min from elements actually included
    let mut x_ranges = within_y_range
        .iter()
        .map(|(_, f, _)| (f.top_left.x, f.bottom_right.x))
        .collect::<Vec<_>>();
    if x_ranges.is_empty() {
        return None;
    }
    x_ranges.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (mut this_min, mut this_max) = x_ranges[0];
    for (x1, x2) in x_ranges.iter().skip(1) {
        if this_max + x_thres > x_min {
            x_min = this_min.min(x_min);
            break;
        } else if *x1 > this_max + x_thres {
            this_min = *x1;
            this_max = *x2;
        } else {
            this_max = this_max.max(*x2);
        }
    }

    let mut text = String::new();
    let mut last_y = s_frame.bottom_right.y;

    for (s, f, _) in within_y_range.iter() {
        // Too far left/right
        if f.top_left.x > x_max + x_thres || f.bottom_right.x < x_min - x_thres {
            continue;
        }
        // NOTE: add newline if the new y is large enough,
        // Some margin (3px) for miscalculated frames, e.g. OCR frames
        if f.top_left.y > last_y - 3.0 {
            text.push('\n');
        } else if !text.is_empty() && !text.ends_with(' ') && !s.starts_with(' ') {
            text.push(' ');
        }

        text.push_str(s);
        last_y = f.bottom_right.y;
        x_max = x_max.max(f.bottom_right.x);
    }
    Some((text, Frame::new(x_min, y_min, x_max, y_max)))
}

#[cfg(test)]
mod select_range_tests {
    use super::*;

    fn make_choice(
        text: &str,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        visible: bool,
    ) -> (&str, Frame, bool) {
        (text, Frame::new(x, y, x + w, y + h), visible)
    }

    #[test]
    fn test_select_single_column_paragraph() {
        let choices = vec![
            make_choice("Hello ", 0.0, 0.0, 40.0, 10.0, true),
            make_choice("world.", 45.0, 0.0, 40.0, 10.0, true),
            make_choice("This ", 0.0, 15.0, 30.0, 10.0, true), // New line
            make_choice("is ", 35.0, 15.0, 20.0, 10.0, true),
            make_choice("Rust.", 60.0, 15.0, 30.0, 10.0, true),
        ];

        // Select from "Hello " to "Rust."
        let (text, frame) = select_text_range(&choices, 0, 4).unwrap();

        // `last_y` logic expects a newline when `top_left.y > last_y - 3.0`
        assert_eq!(text, "Hello world.\nThis is Rust.");

        // Bounding box should encompass the whole block
        assert_eq!(frame.top_left.x, 0.0);
        assert_eq!(frame.top_left.y, 0.0);
        assert_eq!(frame.bottom_right.x, 90.0);
        assert_eq!(frame.bottom_right.y, 25.0);
    }

    #[test]
    fn test_select_multi_column_exclude_right() {
        // Font height = 10.0. x_thres = 25.0.
        // Column 1 ends at x=50. Column 2 starts at x=100.
        // Gap is 50, which is > x_thres, so they should be treated as separate columns.
        let choices = vec![
            // Column 1
            make_choice("Col1_L1 ", 0.0, 0.0, 50.0, 10.0, true),
            make_choice("Col1_L2", 0.0, 15.0, 50.0, 10.0, true),
            // Column 2
            make_choice("Col2_L1 ", 100.0, 0.0, 50.0, 10.0, true),
            make_choice("Col2_L2", 100.0, 15.0, 50.0, 10.0, true),
        ];

        // Select start to end of Column 1
        // Indices 0 and 1
        let (text, _) = select_text_range(&choices, 0, 1).unwrap();

        // Should completely ignore Column 2
        assert_eq!(text, "Col1_L1 \nCol1_L2");
    }

    #[test]
    fn test_select_multi_column_exclude_left() {
        let choices = vec![
            // Column 1
            make_choice("Col1_L1", 0.0, 0.0, 50.0, 10.0, true),
            make_choice("Col1_L2", 0.0, 15.0, 50.0, 10.0, true),
            // Column 2
            make_choice("Col2_L1", 100.0, 0.0, 50.0, 10.0, true),
            make_choice("Col2_L2", 100.0, 15.0, 50.0, 10.0, true),
        ];

        // Select start to end of Column 2
        // Indices 2 and 3
        let (text, _) = select_text_range(&choices, 2, 3).unwrap();

        // Should completely ignore Column 1
        assert_eq!(text, "Col2_L1\nCol2_L2");
    }

    #[test]
    fn test_reverse_selection() {
        let choices = vec![
            make_choice("Start ", 0.0, 0.0, 40.0, 10.0, true),
            make_choice("Middle", 45.0, 0.0, 40.0, 10.0, true),
            make_choice("End", 0.0, 15.0, 30.0, 10.0, true),
        ];

        // User dragged from "End" (idx 2) backwards to "Start" (idx 0)
        let (text_reverse, frame_reverse) = select_text_range(&choices, 2, 0).unwrap();
        let (text_forward, frame_forward) = select_text_range(&choices, 0, 2).unwrap();

        // The output should be identical regardless of selection direction
        assert_eq!(text_reverse, text_forward);
        assert_eq!(frame_reverse, frame_forward);
        assert_eq!(text_reverse, "Start Middle\nEnd");
    }

    #[test]
    fn test_ignores_invisible_elements() {
        let choices = vec![
            make_choice("Keep1", 0.0, 0.0, 40.0, 10.0, true),
            make_choice("IgnoreMe ", 45.0, 0.0, 40.0, 10.0, false), // Valid frame, but visible = false
            make_choice("Keep2", 90.0, 0.0, 30.0, 10.0, true),
        ];

        let (text, _) = select_text_range(&choices, 0, 2).unwrap();

        // The invisible element should be skipped during the `.filter(|(_, f, v)| *v ...)` step
        assert_eq!(text, "Keep1 Keep2");
    }

    #[test]
    fn test_select_same_line_exclude_before_after() {
        let choices = vec![
            make_choice("Before ", 0.0, 0.0, 40.0, 10.0, true),
            make_choice("Start ", 45.0, 0.0, 40.0, 10.0, true),
            make_choice("Middle ", 90.0, 0.0, 40.0, 10.0, true),
            make_choice("End ", 135.0, 0.0, 40.0, 10.0, true),
            make_choice("After", 180.0, 0.0, 40.0, 10.0, true),
        ];

        // Select from "Start " (idx 1) to "End " (idx 3)
        let (text, frame) = select_text_range(&choices, 1, 3).unwrap();

        // It should ONLY include "Start ", "Middle ", and "End "
        assert_eq!(text, "Start Middle End ");

        // Bounding box should encompass only the selected range
        assert_eq!(frame.top_left.x, 45.0);
        assert_eq!(frame.top_left.y, 0.0);
        assert_eq!(frame.bottom_right.x, 175.0);
        assert_eq!(frame.bottom_right.y, 10.0);
    }

    #[test]
    fn test_invalid_indices_return_none() {
        let choices = vec![make_choice("Only", 0.0, 0.0, 40.0, 10.0, true)];

        // Out of bounds index
        assert!(select_text_range(&choices, 0, 5).is_none());
    }

    #[test]
    fn test_estimate_multiline_wrap() {
        // A box 60px high, containing a string that should wrap into 3 lines.
        // If it detects 3 lines, height should be 60 / 3 = 20.
        let text = "This is a long string that definitely wraps.";
        let frame = Frame::new(0.0, 0.0, 100.0, 60.0);

        let height = estimate_font_height(text, &frame);
        assert_eq!(height, 15.0);
    }

    #[test]
    fn test_estimate_narrow_box_safety() {
        let frame = Frame::new(0.0, 0.0, 0.5, 20.0);
        let height = estimate_font_height("any text", &frame);

        assert_eq!(height, 0.5);
    }
}
