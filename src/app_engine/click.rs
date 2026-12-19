use crate::ModifierKey;
use monio::{Button, Key};

/// The modifiers that are held down around a click, in the order they are
/// written. Tab is not one of them: it picks the button instead.
const HELD: [ModifierKey; 4] = [
    ModifierKey::Shift,
    ModifierKey::Ctrl,
    ModifierKey::Alt,
    ModifierKey::Meta,
];

/// The modifier keys the user has tapped while filtering/grid-moving.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ClickModifiers([bool; 5]);

impl ClickModifiers {
    fn is_held(&self, key: ModifierKey) -> bool {
        self.0[key as usize]
    }

    /// Flip `key`, the way tapping it a second time does.
    pub(crate) fn toggle(&mut self, key: ModifierKey) {
        self.0[key as usize] = !self.0[key as usize];
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn is_active(&self) -> bool {
        self.0.contains(&true)
    }

    /// The held modifiers, in the order they are written.
    fn held(&self) -> impl Iterator<Item = ModifierKey> + '_ {
        HELD.into_iter()
            .zip(&self.0)
            .filter_map(|(key, &held)| held.then_some(key))
    }

    /// The keys to hold down around a click.
    pub(crate) fn keys(&self) -> Vec<Key> {
        self.held().map(ModifierKey::key).collect()
    }

    pub(crate) fn click_type(&self) -> &'static str {
        if self.is_held(ModifierKey::Tab) {
            "Right"
        } else {
            "Left"
        }
    }

    pub(crate) fn button(&self) -> Button {
        if self.is_held(ModifierKey::Tab) {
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
