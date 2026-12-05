//! The small pieces everything else is built on: rectangles, text measurement,
//! text selection and search.
//!
//! These used to sit at the crate root as four loose modules. They are grouped
//! here because none of them knows anything about elements, hints or drawing —
//! they only describe geometry and strings. Each sub-module holds one concern,
//! and this module re-exports it, so callers write `util::Frame` rather than
//! reaching into the sub-module.

mod frame;
mod search;
mod text;
mod text_selection;

pub use frame::Frame;

pub(crate) use search::{SEARCH_TERM_SEPARATOR, lower_ascii, search_regex};
pub(crate) use text::{
    apply_line_spacing, estimate_frame_for_text, format_fixed_width, shrink_font_size,
};
pub(crate) use text_selection::select_text_range;
