mod frame;
mod os;
mod search;
mod text;
mod text_edit;
mod text_selection;

pub use frame::Frame;
pub use os::{
    AppWindowInfo, check_accessibility_permissions, element_at_point, get_focused_window,
    move_pointer, open_app, open_url, pointer_position,
};

pub(crate) use search::{SEARCH_TERM_SEPARATOR, lower_ascii, search_regex};
pub(crate) use text::{
    apply_line_spacing, estimate_frame_for_text, format_fixed_width, shrink_font_size,
};
pub(crate) use text_edit::{TextEdit, text_edits};
pub(crate) use text_selection::select_text_range;
