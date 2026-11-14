use core_foundation::{attributed_string::CFAttributedStringRef, base::CFRange};
use core_graphics_types::geometry::CGSize;
use core_text::framesetter::CTFramesetter;
use objc2::rc::{DefaultRetained, Retained};
use objc2_app_kit::{NSMutableParagraphStyle, NSParagraphStyleAttributeName};
use objc2_core_foundation::{CGPoint, CGRect, CGSize as OCGSize};
use objc2_foundation::{NSMutableAttributedString, NSRange};
use regex::Regex;
use std::{
    borrow::Cow,
    cmp::Ordering,
    hash::{Hash, Hasher},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const MIN_HEIGHT_THRESHOLD: f64 = 10.0;

/// Measure `attr_string` within `size`, returning the suggested frame size and
/// the number of characters that fit.
pub fn estimate_frame_for_text(
    attr_string: &Retained<NSMutableAttributedString>,
    size: (f64, f64),
) -> (OCGSize, isize) {
    let cf_attr_string = Retained::as_ptr(attr_string) as CFAttributedStringRef;
    let framesetter = CTFramesetter::new_with_attributed_string(cf_attr_string);
    let (CGSize { width, height }, range) = framesetter.suggest_frame_size_with_constraints(
        CFRange::init(0, 0),
        std::ptr::null(),
        CGSize::new(size.0, size.1),
    );
    (OCGSize::new(width, height), range.length)
}

/// `size` scaled down by `ratio`, but never below `floor`; `None` when the size
/// already fits.
pub fn shrink_font_size(ratio: f64, size: f64, floor: f64) -> Option<f64> {
    (ratio < 1.0).then(|| (size * ratio).max(floor))
}

/// Give `text` the line spacing the app uses everywhere.
///
/// HACK: multilingual text has its height underestimated because of fallback
/// fonts, so the extra spacing compensates.
pub fn apply_line_spacing(text: &NSMutableAttributedString, range: NSRange) {
    let style = NSMutableParagraphStyle::default_retained();
    style.setLineSpacing(1.0);
    unsafe {
        text.addAttribute_value_range(NSParagraphStyleAttributeName, &style, range);
    }
}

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
        CGRect::new(self.top_left, OCGSize::new(w, h))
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

/// A replacement in UTF-16 units, the unit accessibility ranges use.
pub(crate) struct TextEdit {
    pub location: isize,
    pub length: isize,
    pub replacement: String,
}

/// Byte ranges of the changed middle; `prefix_units` is its UTF-16 start.
struct Changed {
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
    prefix_units: usize,
}

fn changed_middle(old: &str, new: &str) -> Changed {
    let mut old_rev = old.char_indices().rev();
    let mut new_rev = new.char_indices().rev();
    let mut suffix_bytes = 0;
    while let (Some((_, oc)), Some((_, nc))) = (old_rev.next(), new_rev.next()) {
        if oc != nc {
            break;
        }
        suffix_bytes += oc.len_utf8();
    }

    // Equal chars have equal UTF-8 lengths, so one byte count serves both
    // sides; clamping it keeps the head and tail from overlapping.
    let limit = old.len().min(new.len()) - suffix_bytes;
    let mut prefix_bytes = 0;
    let mut prefix_units = 0;
    for ((i, oc), (_, nc)) in old.char_indices().zip(new.char_indices()) {
        if oc != nc || i + oc.len_utf8() > limit {
            break;
        }
        prefix_bytes = i + oc.len_utf8();
        prefix_units += oc.len_utf16();
    }

    Changed {
        old_start: prefix_bytes,
        old_end: old.len() - suffix_bytes,
        new_start: prefix_bytes,
        new_end: new.len() - suffix_bytes,
        prefix_units,
    }
}

/// Minimal edits turning `old` into `new`, in ascending UTF-16 offset order.
/// Apply back-to-front so earlier offsets stay valid.
pub(crate) fn text_edits(old: &str, new: &str) -> Vec<TextEdit> {
    let mid = changed_middle(old, new);
    let old_mid = &old[mid.old_start..mid.old_end];
    let new_mid = &new[mid.new_start..mid.new_end];

    if old_mid.is_empty() {
        return if new_mid.is_empty() {
            Vec::new()
        } else {
            vec![TextEdit {
                location: mid.prefix_units as isize,
                length: 0,
                replacement: new_mid.into(),
            }]
        };
    }
    // A pure deletion, or a middle past the diff cap: one replacement of the
    // whole middle, without collecting chars or running Myers.
    if new_mid.is_empty() || old_mid.chars().count() + new_mid.chars().count() > MAX_DIFF_CHARS {
        return vec![TextEdit {
            location: mid.prefix_units as isize,
            length: old_mid.encode_utf16().count() as isize,
            replacement: new_mid.into(),
        }];
    }

    let before: Vec<char> = old_mid.chars().collect();
    let after: Vec<char> = new_mid.chars().collect();
    let mut edits = Vec::new();
    let mut cursor = 0;
    let mut units = mid.prefix_units;
    diff(&before, &after, |(start, end, new_start, new_end)| {
        while cursor < start {
            units += before[cursor].len_utf16();
            cursor += 1;
        }
        let location = units;
        while cursor < end {
            units += before[cursor].len_utf16();
            cursor += 1;
        }
        edits.push(TextEdit {
            location: location as isize,
            length: (units - location) as isize,
            replacement: after[new_start..new_end].iter().collect(),
        });
    });
    edits
}

const MAX_DIFF_CHARS: usize = 8000;
const MAX_DIFF_COST: usize = 256;

type CharEdit = (usize, usize, usize, usize);

#[derive(Clone, Copy)]
enum Step {
    Equal(usize),
    Delete(usize),
    Insert(usize),
}

/// Myers' shortest edit script as `(old_start, old_end, new_start, new_end)`
/// char ranges, or one whole replacement past the cost cap. Ranges arrive in
/// ascending order, so the caller needs no intermediate buffer.
fn diff(a: &[char], b: &[char], mut emit: impl FnMut(CharEdit)) {
    let (n, m) = (a.len(), b.len());
    let full = || (0, n, 0, m);
    let max = (n + m).max(1);
    let offset = max;
    let stride = 2 * max + 1;
    let mut v = vec![0isize; stride];
    // One flat buffer instead of a Vec per edit distance; every row is stride
    // wide, so backtracking only needs `d * stride + offset + k`.
    let mut trace = Vec::new();
    let mut found = false;

    for d in 0..=(n + m).min(MAX_DIFF_COST) {
        trace.extend_from_slice(&v);
        let di = d as isize;
        let mut k = -di;
        while k <= di {
            let idx = (offset as isize + k) as usize;
            let mut x = if k == -di || (k != di && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x as usize == n && y as usize == m {
                found = true;
                break;
            }
            k += 2;
        }
        if found {
            break;
        }
    }
    if !found {
        emit(full());
        return;
    }

    let (mut x, mut y) = (n as isize, m as isize);
    let mut steps = Vec::new();
    let at = |d: usize, k: isize| trace[d * stride + (offset as isize + k) as usize];
    for d in (0..trace.len() / stride).rev() {
        let k = x - y;
        let di = d as isize;
        let insert = k == -di || (k != di && at(d, k - 1) < at(d, k + 1));
        let prev_k = if insert { k + 1 } else { k - 1 };
        let prev_x = at(d, prev_k);
        let prev_y = prev_x - prev_k;
        let snake_x = if d == 0 {
            0
        } else if insert {
            prev_x
        } else {
            prev_x + 1
        };
        if x > snake_x {
            steps.push(Step::Equal((x - snake_x) as usize));
        }
        if d > 0 {
            steps.push(if insert {
                Step::Insert(1)
            } else {
                Step::Delete(1)
            });
        }
        x = prev_x;
        y = prev_y;
    }

    let (mut old_pos, mut new_pos) = (0, 0);
    let (mut pending_old, mut pending_new) = (0, 0);
    for step in steps
        .into_iter()
        .rev()
        .chain(std::iter::once(Step::Equal(0)))
    {
        match step {
            Step::Equal(len) => {
                if pending_old > 0 || pending_new > 0 {
                    emit((
                        old_pos - pending_old,
                        old_pos,
                        new_pos - pending_new,
                        new_pos,
                    ));
                    pending_old = 0;
                    pending_new = 0;
                }
                old_pos += len;
                new_pos += len;
            }
            Step::Delete(len) => {
                pending_old += len;
                old_pos += len;
            }
            Step::Insert(len) => {
                pending_new += len;
                new_pos += len;
            }
        }
    }
}

/// What `Key::Space` becomes while searching, so a typed space separates terms
/// instead of being another character to look for.
pub const SEARCH_TERM_SEPARATOR: char = '󱁐';

/// A "contains" pattern for the typed query, or `None` when the query is empty.
///
/// Terms are matched literally — this is text the user typed, not a pattern —
/// and joined with `.*` so all of them have to appear, in order.
pub fn search_regex(text: &str) -> Option<Regex> {
    if text.is_empty() {
        return None;
    }
    // Escaped on purpose: callers read `None` as "no filter", so an unescaped
    // `(` used to switch filtering off silently instead of searching for it.
    let text_pattern = text
        .split(SEARCH_TERM_SEPARATOR)
        .filter(|s| !s.is_empty())
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(".*");
    Regex::new(&format!(".*{text_pattern}.*")).ok()
}

/// Folds `text` to lowercase ASCII, transliterating anything outside ASCII on
/// the way (`Straße` -> `strasse`, `CAFÉ` -> `cafe`).
///
/// This is how search targets and word-picker words are compared, so it runs
/// once per word while the user types.
pub fn lower_ascii(text: &str) -> String {
    // `any_ascii` pushes ASCII characters through unchanged, so for pure ASCII
    // input it is the identity and only the lowercase pass is left. Most
    // documents are ASCII, and this halves the allocations on that path.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    any_ascii::any_ascii(text).to_ascii_lowercase()
}

/// Truncate `input` to `fixed_length` display columns, keeping the tail and
/// replacing what was dropped with a single `.`.
pub fn format_fixed_width(input: &str, fixed_length: usize) -> Cow<'_, str> {
    if input.width() <= fixed_length {
        return Cow::Borrowed(input);
    }

    if fixed_length == 0 {
        return "".into();
    }

    let mut current_width = 0;
    let mut trunc_byte_idx = input.len();

    for ch in input.chars().rev() {
        let ch_width = ch.width().unwrap_or_default();
        current_width += ch_width;
        if current_width > fixed_length - 1 {
            break;
        }
        trunc_byte_idx -= ch.len_utf8();
    }

    let mut s = ".".to_string();
    s.push_str(&input[trunc_byte_idx..]);
    Cow::Owned(s)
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

#[cfg(test)]
mod format_str_tests {
    use super::format_fixed_width;
    use rstest::rstest;

    /// `format_fixed_width` truncates from the *left*, replacing the dropped
    /// prefix with a single `.`, and it budgets in display columns rather than
    /// bytes — which is what the CJK and emoji cases pin down.
    #[rstest]
    #[case::empty_input("", 5, "")]
    #[case::empty_input_zero_width("", 0, "")]
    // A zero budget drops everything, even for non-empty input.
    #[case::zero_width_drops_everything("hello", 0, "")]
    #[case::exact_fit("hello", 5, "hello")]
    #[case::shorter_than_budget("abc", 5, "abc")]
    // Budget 3 leaves 2 columns for the suffix.
    #[case::ascii_truncated("hello", 3, ".lo")]
    // Budget 1 leaves no room for the suffix, so only the dot survives.
    #[case::budget_of_one("hello", 1, ".")]
    // "こんにちは" is 10 columns wide but 15 bytes.
    #[case::cjk_exact_fit("こんにちは", 10, "こんにちは")]
    #[case::cjk_truncated("こんにちは", 5, ".ちは")]
    // One column of slack, but the next character is 2 wide and cannot fit.
    #[case::cjk_slack_is_not_filled("こんにちは", 6, ".ちは")]
    // "🦀" is 2 columns wide, so three of them fill a budget of 6.
    #[case::emoji_exact_fit("🦀🦀🦀", 6, "🦀🦀🦀")]
    #[case::emoji_truncated("🦀🦀🦀", 5, ".🦀🦀")]
    #[case::mixed_width_keeps_only_the_emoji("Rust🦀", 3, ".🦀")]
    #[case::mixed_width_keeps_ascii_and_emoji("Rust🦀", 5, ".st🦀")]
    // A combining accent is zero-width, so it rides along with the dot.
    #[case::combining_diacritic_stays_attached("xyz\u{301}", 1, ".\u{301}")]
    fn truncates_to_a_fixed_display_width(
        #[case] input: &str,
        #[case] width: usize,
        #[case] expected: &str,
    ) {
        assert_eq!(format_fixed_width(input, width), expected);
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use rstest::rstest;

    /// The query is a "contains" pattern, but `󱁐` — the in-band stand-in the key
    /// listener substitutes for a real space — means "anything in between".
    /// Without it a two-word query would be impossible to express, because the
    /// space key is never delivered as part of a query.
    #[rstest]
    #[case::plain_substring("alpha", "alpha beta", true)]
    #[case::substring_anywhere("pha", "alpha beta", true)]
    #[case::absent("omega", "alpha beta", false)]
    #[case::words_in_order("alpha󱁐beta", "alpha beta", true)]
    #[case::words_with_a_gap("alpha󱁐beta", "alpha and beta", true)]
    #[case::words_out_of_order("beta󱁐alpha", "alpha beta", false)]
    fn matches_a_substring_with_in_band_word_separators(
        #[case] query: &str,
        #[case] haystack: &str,
        #[case] expected: bool,
    ) {
        let re = search_regex(query).expect("a non-empty query always compiles");
        assert_eq!(re.is_match(haystack), expected, "query {query:?}");
    }

    /// An empty query means "no filter", which callers detect as `None` — not as
    /// a pattern that matches nothing.
    #[test]
    fn an_empty_query_is_no_filter() {
        assert!(search_regex("").is_none());
    }

    #[rstest]
    #[case::leading("󱁐alpha", "alpha")]
    #[case::trailing("alpha󱁐", "alpha")]
    #[case::repeated("alpha󱁐󱁐󱁐beta", "alpha󱁐beta")]
    fn stray_separators_collapse(#[case] query: &str, #[case] equivalent: &str) {
        assert_eq!(
            search_regex(query).unwrap().as_str(),
            search_regex(equivalent).unwrap().as_str(),
            "{query:?} must behave exactly like {equivalent:?}"
        );
    }

    /// A query made of separators alone collapses to the empty pattern, which
    /// matches everything — the same effect as an empty query, by a different
    /// route.
    #[test]
    fn a_query_of_separators_alone_matches_everything() {
        let re = search_regex("󱁐").expect("a non-empty query still yields a pattern");

        assert!(re.is_match(""));
        assert!(re.is_match("anything at all"));
    }

    /// Metacharacters are ordinary characters here: a query is text the user
    /// typed, not a pattern. They used to be interpreted, so `(` and `[` made the
    /// pattern uncompilable — which switched filtering off instead of searching —
    /// and `.` matched any character.
    #[rstest]
    #[case::dot("a.b", "xa.by", "xaxby")]
    #[case::unclosed_group("(", "f(x)", "fx")]
    #[case::unclosed_class("[a]", "[a]b", "ab")]
    #[case::plus("C++", "C++ code", "C code")]
    fn metacharacters_are_matched_literally(
        #[case] query: &str,
        #[case] hit: &str,
        #[case] miss: &str,
    ) {
        let re = search_regex(query).expect("a literal query always compiles");
        assert!(re.is_match(hit), "{query:?} should match {hit:?}");
        assert!(!re.is_match(miss), "{query:?} should not match {miss:?}");
    }

    #[rstest]
    fn every_typable_metacharacter_is_literal(
        #[values(
            '(', ')', '[', ']', '{', '}', '*', '+', '?', '|', '^', '$', '\\', '.', '-'
        )]
        c: char,
    ) {
        let query = c.to_string();
        let re = search_regex(&query).expect("a literal query always compiles");
        assert!(re.is_match(&format!("a{c}b")), "{c:?} should match itself");
    }

    #[rstest]
    #[case::uppercase("ALPHA", "alpha")]
    #[case::accented("CAFÉ", "cafe")]
    #[case::sharp_s("Straße", "strasse")]
    #[case::already_folded("alpha", "alpha")]
    #[case::digits_and_punctuation("R2-D2 (v1.5)!", "r2-d2 (v1.5)!")]
    fn lower_ascii_folds_case_and_accents(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(lower_ascii(input), expected);
    }

    /// The ASCII fast path skips transliteration; pin that skipping it is
    /// unobservable, by comparing against `any_ascii` + lowercase.
    #[rstest]
    #[case::empty("")]
    #[case::ascii_lower("alpha")]
    #[case::ascii_upper("ALPHA")]
    #[case::ascii_symbols("R2-D2 (v1.5)! \\[]{}~^")]
    #[case::accented_upper("CAFÉ")]
    #[case::ascii_mixed_with_accents("R2 Straße (CAFÉ)")]
    #[case::cjk("深圳")]
    #[case::greek("άνθρωποι")]
    fn lower_ascii_agrees_with_transliterating_then_lowercasing(#[case] input: &str) {
        let reference = any_ascii::any_ascii(input).to_ascii_lowercase();
        assert_eq!(lower_ascii(input), reference);
    }

    /// The fast path covers *all* of ASCII — `is_ascii` is the whole condition —
    /// so a control character or a symbol has to survive untouched, unlike a
    /// naive `char::to_lowercase` pass.
    #[test]
    fn lower_ascii_is_a_plain_lowercase_pass_for_ascii() {
        let every_ascii = (0u8..=127).map(char::from).collect::<String>();
        assert!(every_ascii.is_ascii());
        assert_eq!(lower_ascii(&every_ascii), every_ascii.to_ascii_lowercase());
        assert!(lower_ascii(&every_ascii).is_ascii());
    }
}

#[cfg(test)]
mod text_edit_tests {
    use super::*;
    use rstest::rstest;

    fn tuples(edits: &[TextEdit]) -> Vec<(isize, isize, &str)> {
        edits
            .iter()
            .map(|e| (e.location, e.length, e.replacement.as_str()))
            .collect()
    }

    /// Mirrors `update_editing_text`: AX ranges are UTF-16 code units and the
    /// edits are applied back-to-front so earlier offsets stay valid.
    fn apply(old: &str, edits: &[TextEdit]) -> String {
        let mut units: Vec<u16> = old.encode_utf16().collect();
        let len = units.len() as isize;
        let mut previous_end = 0;
        for edit in edits {
            assert!(
                edit.location >= previous_end,
                "edits overlap or go backwards"
            );
            assert!(edit.length >= 0);
            assert!(edit.location + edit.length <= len, "edit past the end");
            assert!(
                edit.length > 0 || !edit.replacement.is_empty(),
                "an edit that changes nothing"
            );
            previous_end = edit.location + edit.length;
        }
        for edit in edits.iter().rev() {
            let start = edit.location as usize;
            let end = start + edit.length as usize;
            let replacement: Vec<u16> = edit.replacement.encode_utf16().collect();
            units.splice(start..end, replacement);
        }
        String::from_utf16(&units).expect("edits must not split a surrogate pair")
    }

    fn make(rng: &mut impl FnMut(usize) -> usize, alphabet: &[char], len: usize) -> String {
        (0..len).map(|_| alphabet[rng(alphabet.len())]).collect()
    }

    // Locations and lengths are UTF-16 units.
    #[rstest]
    #[case::unchanged("abc", "abc", vec![])]
    #[case::unchanged_astral("a🦀", "a🦀", vec![])]
    #[case::insert_middle("ac", "abc", vec![(1, 0, "b")])]
    #[case::prepend("ab", "Xab", vec![(0, 0, "X")])]
    #[case::append("ab", "abX", vec![(2, 0, "X")])]
    #[case::delete_middle("abc", "ac", vec![(1, 1, "")])]
    #[case::trailing_delete("abc", "ab", vec![(2, 1, "")])]
    #[case::replace_middle("abc", "aXc", vec![(1, 1, "X")])]
    #[case::trailing_replace("abc", "abX", vec![(2, 1, "X")])]
    #[case::into_empty("abc", "", vec![(0, 3, "")])]
    #[case::from_empty("", "abc", vec![(0, 0, "abc")])]
    // One `char` is two UTF-16 units: locations and lengths must be code units,
    // not chars or bytes.
    #[case::replace_astral("a🦀b", "a🌏b", vec![(1, 2, "🌏")])]
    #[case::delete_astral("a🦀b", "ab", vec![(1, 2, "")])]
    #[case::insert_after_astral("🦀x", "🦀Xx", vec![(2, 0, "X")])]
    fn emits_minimal_edits_in_utf16_units(
        #[case] old: &str,
        #[case] new: &str,
        #[case] expected: Vec<(isize, isize, &str)>,
    ) {
        let edits = text_edits(old, new);
        assert_eq!(tuples(&edits), expected);
        assert_eq!(apply(old, &edits), new);
    }

    #[rstest]
    #[case::cjk("深圳笔记内容", "深圳笔记的新内容")]
    #[case::combining("xyz\u{301} abc", "xyz\u{300} ABCD")]
    #[case::multiline("one\ntwo\nthree", "one\nTWO\nthree\nfour")]
    #[case::emoji_run("🦀🌏𝄞", "🦀𝄞🌏")]
    fn round_trips_realistic_edits(#[case] old: &str, #[case] new: &str) {
        let edits = text_edits(old, new);
        assert!(!edits.is_empty());
        assert_eq!(apply(old, &edits), new);
    }

    #[test]
    fn separate_changes_stay_separate() {
        let old = "the quick brown fox";
        let new = "the Quick brown cat!";
        let edits = text_edits(old, new);
        assert!(edits.len() >= 2, "expected one edit per changed span");
        assert_eq!(apply(old, &edits), new);
    }

    #[test]
    fn over_the_char_cap_collapses_to_one_replacement() {
        let old = "a".repeat(MAX_DIFF_CHARS + 1);
        let new = "b".repeat(MAX_DIFF_CHARS + 1);
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].location, 0);
        assert_eq!(edits[0].length, old.encode_utf16().count() as isize);
        assert_eq!(apply(&old, &edits), new);
    }

    #[test]
    fn over_the_cost_cap_collapses_to_one_replacement() {
        let old = "a".repeat(300);
        let new = "b".repeat(300);
        let edits = text_edits(&old, &new);
        assert_eq!(edits.len(), 1, "600 substitutions exceed MAX_DIFF_COST");
        assert_eq!(apply(&old, &edits), new);
    }

    /// Deterministic stand-in for the ad-hoc harness: mixed-width text and
    /// full rewrites both have to round-trip.
    #[test]
    fn round_trips_a_mixed_corpus() {
        let alphabet: Vec<char> = "ab 12\néß深圳🦀\u{301}".chars().collect();
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut rng = move |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize % bound
        };

        for _ in 0..512 {
            let old_len = rng(24);
            let old = make(&mut rng, &alphabet, old_len);
            let new_len = rng(24);
            let new = make(&mut rng, &alphabet, new_len);
            assert_eq!(apply(&old, &text_edits(&old, &new)), new);
        }
    }
}
