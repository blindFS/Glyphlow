//! Reading the accessibility tree: what an element is, which ones matter, and
//! how to walk them.
//!
//! - [`attribute`] — the raw AX attribute reads and writes.
//! - [`target`] — matching an element against a configured target.
//! - [`element`] — the elements of interest, and the per-traversal cache.
//! - [`traverse`] — the depth-first walk that produces them.

mod attribute;
mod element;
mod target;
mod traverse;

pub use attribute::{GetAttribute, SetAttribute};
pub use element::{ElementCache, ElementKind, ElementOfInterest, ThreadSafeElement};
pub use target::CompiledTarget;
pub use traverse::traverse;

use serde::{Deserialize, Serialize};

pub enum ElementSignal {
    ElementFound(Option<ElementOfInterest>),
    TraversalFinished(Target),
}
#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
pub enum Target {
    #[default]
    Clickable,
    Image,
    /// Run OCR on the picked image instead of pressing it.
    ImageOCR,
    /// Focus the picked input.
    Editable,
    /// Open the picked input's text in the external editor. Note this is not the
    /// same as [`Target::Editable`].
    Edit,
    Text,
    /// The element explorer: walk the raw tree, keeping duplicates.
    ChildElement,
    Scrollable,
    /// Elements matching a compiled [`CustomTarget`] search.
    Custom(Box<CompiledTarget>),
}
