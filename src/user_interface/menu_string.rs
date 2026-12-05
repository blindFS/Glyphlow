//! The text a menu shows, and the styles its spans are painted in.
//!
//! Spans are UTF-16 ranges, the unit `NSAttributedString` counts in, so a row
//! carrying non-BMP glyphs styles the characters it means.

use crate::config::{GlyphlowTheme, cgcolor_to_rgba};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGColor;
use std::ops::Range;

/// How a span of text stands out from the rest of the string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuStyle {
    Key,
    Text,
    Header,
    Error,
    Dim,
}

/// How far [`MenuStyle::Dim`] fades the menu's foreground colour.
const DIM_ALPHA_DIVISOR: u8 = 3;

/// `color` faded to a fraction of its alpha, for text that should recede.
pub(super) fn dimmed(color: &CFRetained<CGColor>) -> CFRetained<CGColor> {
    let (r, g, b, a) = cgcolor_to_rgba(color).unwrap_or((255, 255, 255, 255));
    let channel = |c: u8| c as f64 / 255.0;
    CGColor::new_generic_rgb(
        channel(r),
        channel(g),
        channel(b),
        channel(a / DIM_ALPHA_DIVISOR),
    )
}

impl MenuStyle {
    /// The foreground colour to paint a span with.
    ///
    /// `dim` is passed in rather than stored in the theme, so it is built once
    /// per string instead of once per span.
    pub(super) fn colors<'a>(
        self,
        theme: &'a GlyphlowTheme,
        dim: &'a CFRetained<CGColor>,
    ) -> &'a CFRetained<CGColor> {
        match self {
            Self::Key => &theme.menu_hl_color,
            Self::Text => &theme.menu_text_hl_color,
            Self::Header => &theme.menu_header_hl_color,
            Self::Error => &theme.menu_error_hl_color,
            Self::Dim => dim,
        }
    }
}

/// The text of a menu, plus the spans to draw in an accent colour.
///
/// A span is a range in UTF-16 code units, the unit `NSAttributedString` counts
/// in, so a row carrying non-BMP glyphs styles the characters it means.
pub struct MenuString {
    pub text: String,
    pub(super) spans: Vec<(Range<usize>, MenuStyle)>,
    /// UTF-16 length of `text`, the offset the next span starts at.
    utf16_len: usize,
}

impl MenuString {
    /// Append `text` in the menu's foreground colour.
    pub fn push(&mut self, text: &str) -> &mut Self {
        self.text.push_str(text);
        self.utf16_len += text.encode_utf16().count();
        self
    }

    /// Append `text` in `style`'s colour.
    pub fn push_styled(&mut self, text: &str, style: MenuStyle) -> &mut Self {
        let start = self.utf16_len;
        self.push(text);
        if self.utf16_len > start {
            self.spans.push((start..self.utf16_len, style));
        }
        self
    }

    /// A message that is exactly `text`, in `style`.
    pub fn styled(text: &str, style: MenuStyle) -> Self {
        let mut msg = Self::from("");
        msg.push_styled(text, style);
        msg
    }

    /// Append a `(key) display` row on its own line, highlighting the key: padded
    /// to `key_width`, with the `prefix_len` characters already typed dimmed.
    pub fn push_key_map_entry(
        &mut self,
        key: &str,
        display: &str,
        prefix_len: usize,
        key_width: usize,
    ) -> &mut Self {
        let padding = " ".repeat(key_width - key.chars().count());
        let rest = key
            .char_indices()
            .nth(prefix_len)
            .map_or(key.len(), |(byte, _)| byte);
        self.push("\n")
            .push(&padding)
            .push_styled("(", MenuStyle::Dim)
            .push_styled(&"_".repeat(prefix_len), MenuStyle::Dim)
            .push_styled(&key[rest..], MenuStyle::Key)
            .push_styled(")", MenuStyle::Dim)
            .push(" ")
            .push(display)
    }
}

impl From<&str> for MenuString {
    fn from(text: &str) -> Self {
        let mut msg = Self {
            text: String::new(),
            spans: Vec::new(),
            utf16_len: 0,
        };
        msg.push(text);
        msg
    }
}
