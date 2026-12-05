//! The vocabulary the server, the CLI and the engine share.
//!
//! [`AppSignal`] is both the in-process message the engine handles and the JSON
//! payload the CLI sends over the socket, and [`Mode`] is the state machine it
//! drives. Keeping them apart from [`crate::KeyListener`] means a client only
//! ever depends on the protocol, not on how keys are turned into it.

use std::path::PathBuf;

use monio::Key;
use serde::{Deserialize, Serialize};

use crate::ax_element::Target;

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub enum TextAction {
    Copy,
    Dictionary,
    Split,
    Editor,
    /// index of the action in the config
    UserDefined(usize),
}

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum ScrollAction {
    UpLeft,
    DownRight,
    IncreaseDistance,
    DecreaseDistance,
    Top,
    Bottom,
}

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum FilterMode {
    WordPicking,
    Generic,
    OCR,
}

impl FilterMode {
    pub(crate) fn to_app_mode(self) -> Mode {
        match self {
            FilterMode::WordPicking => Mode::WordPicking,
            FilterMode::Generic => Mode::Filtering,
            FilterMode::OCR => Mode::OCRResultFiltering,
        }
    }
}

/// A modifier key Glyphlow can hold down on the user's behalf.
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum ModifierKey {
    Shift,
    Ctrl,
    Alt,
    Meta,
    Tab,
}

impl ModifierKey {
    /// Which modifier a physical key stands for, if it is one at all.
    pub(crate) fn of(key: &Key) -> Option<Self> {
        match key {
            Key::ShiftLeft | Key::ShiftRight => Some(Self::Shift),
            Key::ControlLeft | Key::ControlRight => Some(Self::Ctrl),
            Key::AltLeft | Key::AltRight => Some(Self::Alt),
            Key::MetaLeft | Key::MetaRight => Some(Self::Meta),
            Key::Tab => Some(Self::Tab),
            _ => None,
        }
    }

    /// The key to hold down to produce it.
    pub fn key(self) -> Key {
        match self {
            Self::Shift => Key::ShiftLeft,
            Self::Ctrl => Key::ControlLeft,
            Self::Alt => Key::AltLeft,
            Self::Meta => Key::MetaLeft,
            Self::Tab => Key::Tab,
        }
    }

    /// The name this modifier is written as.
    pub fn label(self) -> &'static str {
        match self {
            Self::Shift => "Shift",
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Meta => "Meta",
            Self::Tab => "Tab",
        }
    }
}

/// Which menu is up, and therefore which rows a key is resolved against.
///
/// The scope is carried by [`Mode::Menu`] rather than derived from the selection
/// on every key: whoever draws a menu records what it drew, so the drawing and
/// the key resolution cannot disagree.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum MenuScope {
    /// Nothing picked yet: targets, and workflows that apply anywhere.
    Dashboard,
    Text,
    Image,
    Scroll,
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub enum AppSignal {
    // State signals
    Activate(Target),
    DeActivate,
    /// A key was typed while filtering hints.
    HintFilter(char, FilterMode),
    /// A key was typed while searching. A space arrives as
    /// `SEARCH_TERM_SEPARATOR`, not as `' '`.
    SearchFilter(char, FilterMode),
    /// A key was typed while the recursive grid was up.
    GridKey(char),
    /// Enter while the recursive grid was up: keep the cell and carry on.
    GridAccept,
    /// Backspace while the recursive grid was up: widen to the level above.
    GridBack,
    /// The global key was pressed: put the dashboard up.
    OpenDashboard,
    /// A character typed while a menu is up. Which row it completes depends on
    /// the selection, so the engine resolves it.
    MenuKey(char),
    /// Backspace or Delete while a menu is up.
    MenuBackspace,
    ActOnEnter,
    // Sub state signals
    FileUpdate(PathBuf),
    ClearNotification(usize),
    /// A modifier key was tapped while filtering hints.
    ToggleModifier(ModifierKey),
    // Menu specific
    TextAction(TextAction),
    ScrollAction(ScrollAction),
    // Generic Actions
    RunWorkFlow(usize),
    /// Run a workflow addressed by (a fragment of) its display name,
    /// resolved against the server side config. Used by the CLI.
    RunWorkFlowByName(String),
    FrameOCR,
    StartSearch,
    FinishSearch(FilterMode),
    /// A debounced search re-check. The id is the counter it was scheduled with,
    /// so a timer that has been superseded can be ignored.
    SearchDebounce(usize, FilterMode),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Mode {
    Filtering,
    Idle,
    /// A keyed menu is up, and `MenuScope` says which rows it offers.
    Menu(MenuScope),
    /// A dictionary is on screen. Not a menu: it is scrolled by the keys
    /// [`MenuScope::Scroll`] resolves.
    DictionaryScrolling,
    WordPicking,
    /// A search is open, started from the given filtering mode.
    Searching(FilterMode),
    OCRResultFiltering,
    /// The recursive grid is up, waiting for a cell key, Enter, Backspace or Esc.
    Grid,
    /// A notification is on screen; any key dismisses everything.
    WaitAndDeactivate,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CLI and the server talk JSON over a Unix socket, so the encoding of
    /// every signal the CLI can emit is part of the protocol. Pin it down so a
    /// future rename cannot silently break the client.
    #[test]
    fn test_cli_signal_wire_format() {
        let cases = [
            (
                AppSignal::Activate(Target::Clickable),
                r#"{"Activate":"Clickable"}"#,
            ),
            (AppSignal::Activate(Target::Text), r#"{"Activate":"Text"}"#),
            (
                AppSignal::Activate(Target::Image),
                r#"{"Activate":"Image"}"#,
            ),
            (
                AppSignal::Activate(Target::Editable),
                r#"{"Activate":"Editable"}"#,
            ),
            (AppSignal::Activate(Target::Edit), r#"{"Activate":"Edit"}"#),
            (
                AppSignal::Activate(Target::ChildElement),
                r#"{"Activate":"ChildElement"}"#,
            ),
            (
                AppSignal::Activate(Target::Scrollable),
                r#"{"Activate":"Scrollable"}"#,
            ),
            (
                AppSignal::RunWorkFlowByName("ProofRead".into()),
                r#"{"RunWorkFlowByName":"ProofRead"}"#,
            ),
        ];

        for (signal, expected) in cases {
            let encoded = serde_json::to_string(&signal).expect("signal should serialize");
            assert_eq!(encoded, expected);
            let decoded: AppSignal =
                serde_json::from_str(&encoded).expect("signal should deserialize");
            assert_eq!(decoded, signal);
        }
    }
}
