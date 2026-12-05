//! What the user can do with a picked element or its text.
//!
//! - [`capture`] — a screenshot of a frame, and OCR over it.
//! - [`clipboard`] — the general pasteboard.
//! - [`dictionary`] — a word looked up in the system dictionaries.
//! - [`word_picker`] — splitting text into pickable words.

mod capture;
mod clipboard;
mod dictionary;
mod word_picker;

pub(crate) use capture::*;
pub use clipboard::*;
pub(crate) use dictionary::*;
pub(crate) use word_picker::*;
