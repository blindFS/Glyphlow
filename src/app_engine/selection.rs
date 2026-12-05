//! What the user has picked so far, and how the next click should land.
//!
//! Both are small pieces of state the engine holds between keys: the two ends of
//! a multi-selection, and the modifier taps that turn a pick into a modified
//! click. Keeping them here leaves [`super`] with the engine itself.

use crate::ModifierKey;
use crate::config::RoleOfInterest;
use monio::{Button, Key};

/// Tracks the two ends of a multi-selection: the first picked hint, and the role
/// of the elements picked so far, which keeps both ends the same kind.
#[derive(Debug, Default)]
pub(crate) struct MultiSelectionState {
    pub(crate) is_on: bool,
    pub(crate) one_side_idx: Option<usize>,
    pub(crate) role: Option<RoleOfInterest>,
}

impl MultiSelectionState {
    pub(crate) fn toggle(&mut self) {
        self.is_on = !self.is_on;
        self.one_side_idx = None;
        self.role = None;
    }

    pub(crate) fn reset(&mut self) {
        self.is_on = false;
        self.one_side_idx = None;
        self.role = None;
    }

    pub(crate) fn clear_one_side(&mut self) {
        self.one_side_idx = None;
    }

    pub(crate) fn set_one_side(&mut self, other: usize) -> Option<(usize, usize)> {
        if let Some(one) = self.one_side_idx {
            Some((one, other))
        } else {
            self.one_side_idx = Some(other);
            None
        }
    }
}

/// The modifier keys the user has tapped while filtering/grid-moving.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ClickModifiers {
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
    tab: bool,
}

impl ClickModifiers {
    /// Flip `key`, the way tapping it a second time does.
    pub(crate) fn toggle(&mut self, key: ModifierKey) {
        let slot = match key {
            ModifierKey::Shift => &mut self.shift,
            ModifierKey::Ctrl => &mut self.ctrl,
            ModifierKey::Alt => &mut self.alt,
            ModifierKey::Meta => &mut self.meta,
            ModifierKey::Tab => &mut self.tab,
        };
        *slot = !*slot;
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn is_active(&self) -> bool {
        self.shift || self.ctrl || self.alt || self.meta || self.tab
    }

    /// The held modifiers, in the order they are written.
    fn held(&self) -> impl Iterator<Item = ModifierKey> + '_ {
        [
            (self.shift, ModifierKey::Shift),
            (self.ctrl, ModifierKey::Ctrl),
            (self.alt, ModifierKey::Alt),
            (self.meta, ModifierKey::Meta),
        ]
        .into_iter()
        .filter_map(|(held, key)| held.then_some(key))
    }

    /// The keys to hold down around a click.
    pub(crate) fn keys(&self) -> Vec<Key> {
        self.held().map(ModifierKey::key).collect()
    }

    pub(crate) fn click_type(&self) -> &'static str {
        if self.tab { "Right" } else { "Left" }
    }

    pub(crate) fn button(&self) -> Button {
        if self.tab {
            Button::Right
        } else {
            Button::Left
        }
    }

    /// The combination as it is written, or `None` when nothing is held.
    pub(crate) fn label(&self) -> String {
        let held: Vec<&str> = self.held().map(ModifierKey::label).collect();

        if held.is_empty() {
            "None".into()
        } else {
            held.join("+")
        }
    }
}
