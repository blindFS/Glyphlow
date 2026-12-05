//! Measuring and formatting text with CoreText.
//!
//! Everything here is about the shape of a string — how large it lays out, how
//! to shrink or truncate it — and knows nothing about elements or hint boxes.

use core_foundation::{attributed_string::CFAttributedStringRef, base::CFRange};
use core_graphics_types::geometry::CGSize;
use core_text::framesetter::CTFramesetter;
use objc2::rc::{DefaultRetained, Retained};
use objc2_app_kit::{NSMutableParagraphStyle, NSParagraphStyleAttributeName};
use objc2_core_foundation::CGSize as OCGSize;
use objc2_foundation::{NSMutableAttributedString, NSRange};
use std::borrow::Cow;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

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
