use crate::ModifierKey;
use crate::config::RoleOfInterest;
use crate::util::Frame;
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

    /// Take `idx` as an end of the selection: the first becomes the anchor, the
    /// second makes the range it spans.
    pub(crate) fn pick(&mut self, idx: usize) -> Pick {
        match self.one_side_idx {
            Some(one) => Pick::Range(one, idx),
            None => {
                self.one_side_idx = Some(idx);
                Pick::Anchor
            }
        }
    }
}

/// What picking a hint does.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pick {
    /// Nothing was picked yet: this is the first end.
    Anchor,
    /// The second end: the range from `one` to `idx`.
    Range(usize, usize),
}

/// What the first end of a selection marks, before it is known whether it is an
/// end of a range at all.
#[derive(Debug)]
pub(crate) struct Anchor {
    /// `None` for a word picked from the menu, which is marked by its dimmed
    /// label instead.
    pub(crate) frame: Option<Frame>,
    /// Set by element hints only, whose two ends have to be the same kind.
    pub(crate) role: Option<RoleOfInterest>,
}

/// A piece of text a selection can take: what it says, where it sits, and where
/// it comes from.
#[derive(Debug)]
pub(crate) struct Piece {
    pub(crate) text: String,
    /// `None` for a word picked from the menu: nothing was placed on screen.
    pub(crate) frame: Option<Frame>,
    pub(crate) origin: Origin,
}

impl Piece {
    /// A piece that exists only on screen, kept as a frame-only pseudo element.
    pub(crate) fn framed(text: String, frame: Frame) -> Self {
        Self {
            text,
            frame: Some(frame),
            origin: Origin::Frame,
        }
    }
}

/// Where a piece's text lives, which is what decides how it is committed.
#[derive(Debug)]
pub(crate) enum Origin {
    /// Text that exists only on screen.
    Frame,
    /// A slice of the element already selected: keep the element, so another
    /// split of it still knows where its words are.
    Slice { offset: usize, in_place: bool },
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
