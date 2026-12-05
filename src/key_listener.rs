//! Turns physical keys into [`AppSignal`]s.
//!
//! Nothing here knows about menus: a menu key is forwarded unresolved, because
//! which row it completes depends on the selection, which only the engine has.

use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard},
};

use monio::Key;
use tokio::sync::mpsc::Sender;

use crate::{
    config::{AlphabeticKey, GlyphlowConfig, KeyBinding},
    signal::{AppSignal, FilterMode, MenuScope, Mode, ModifierKey},
    util::SEARCH_TERM_SEPARATOR,
};

#[derive(Debug)]
pub struct KeyListener {
    sender: Sender<AppSignal>,
    global_key_binding: KeyBinding,
}

impl KeyListener {
    pub fn new(sender: Sender<AppSignal>, config: &GlyphlowConfig) -> KeyListener {
        KeyListener {
            sender,
            global_key_binding: config.global_trigger_key.clone(),
        }
    }

    fn send(&self, signal: AppSignal) {
        if let Err(e) = self.sender.blocking_send(signal) {
            log::error!("Error sending signal: {}", e);
        }
    }

    fn handle_menu_key(&self, key: &Key, state: &mut Mode) -> bool {
        match key {
            Key::Escape | Key::Space => {
                self.send(AppSignal::DeActivate);
                *state = Mode::Idle;
            }
            Key::Backspace | Key::Delete => self.send(AppSignal::MenuBackspace),
            _ => {
                // Keys that type nothing cannot complete a row. A bare Shift is
                // not one of them: it is the `󰘶` in `󰘶G`.
                let key_char = key.to_char();
                if key_char != ' ' {
                    self.send(AppSignal::MenuKey(key_char));
                }
            }
        }
        true
    }

    fn handle_filter_key(
        &self,
        key: &Key,
        mut state: MutexGuard<'_, Mode>,
        mode: FilterMode,
    ) -> bool {
        // Modifiers never type anything, so they are claimed before the
        // catch-all below can read them as a space and deactivate.
        if let Some(modifier) = ModifierKey::of(key) {
            self.send(AppSignal::ToggleModifier(modifier));
            return true;
        }

        match key {
            Key::Slash => {
                self.send(AppSignal::StartSearch);
                *state = Mode::Searching(mode)
            }
            Key::Enter if mode == FilterMode::Generic => self.send(AppSignal::ActOnEnter),
            Key::Enter => (),
            _ => {
                let key_char = key.to_char();
                if key_char == ' ' {
                    self.send(AppSignal::DeActivate);
                } else {
                    self.send(AppSignal::HintFilter(key_char, mode));
                }
            }
        }
        true
    }

    /// Returns true if key is effective, and should be swallowed by this app
    pub fn key_down(&self, key: Key, state: &Mutex<Mode>, key_state: &KeyState) -> bool {
        let Ok(mut state) = state.try_lock() else {
            return false;
        };

        match *state {
            Mode::Idle => {
                if self.global_key_binding.keys.iter().all(|k| {
                    k == &key
                        || key_state.pressed_keys.contains(k)
                        || k.right_alternative()
                            .is_some_and(|r| *k == r || key_state.pressed_keys.contains(&r))
                }) {
                    self.send(AppSignal::OpenDashboard);
                    // `draw_dashboard` sets this on the signal, but the keys
                    // that arrive before the engine handles it have to be eaten
                    // as menu keys already, so the scope is claimed here too.
                    *state = Mode::Menu(MenuScope::Dashboard);
                    true
                } else {
                    false
                }
            }
            Mode::Menu(_) | Mode::DictionaryScrolling => self.handle_menu_key(&key, &mut state),
            Mode::WordPicking => self.handle_filter_key(&key, state, FilterMode::WordPicking),
            Mode::Filtering => self.handle_filter_key(&key, state, FilterMode::Generic),
            Mode::OCRResultFiltering => self.handle_filter_key(&key, state, FilterMode::OCR),
            Mode::Searching(mode) => {
                match key {
                    Key::Enter => self.send(AppSignal::FinishSearch(mode)),
                    Key::ShiftLeft | Key::ShiftRight => (),
                    Key::Escape => {
                        self.send(AppSignal::DeActivate);
                        *state = Mode::Idle
                    }
                    _ => {
                        let key_char = if key_state.pressed_keys.contains(&Key::ShiftLeft)
                            || key_state.pressed_keys.contains(&Key::ShiftRight)
                        {
                            key.shifted_char()
                        } else {
                            key.to_char()
                        };
                        let key_char = if key_char == ' ' {
                            SEARCH_TERM_SEPARATOR
                        } else {
                            key_char
                        };
                        self.send(AppSignal::SearchFilter(key_char, mode));
                    }
                };
                true
            }
            Mode::Grid => {
                if let Some(modifier) = ModifierKey::of(&key) {
                    self.send(AppSignal::ToggleModifier(modifier));
                    return true;
                }
                match key {
                    Key::Enter => self.send(AppSignal::GridAccept),
                    Key::Backspace | Key::Delete => self.send(AppSignal::GridBack),
                    Key::Escape => {
                        self.send(AppSignal::DeActivate);
                        *state = Mode::Idle;
                    }
                    _ => {
                        // Keys that type nothing cannot label a cell, so they
                        // are ignored rather than closing the grid.
                        let key_char = key.to_char();
                        if key_char != ' ' {
                            self.send(AppSignal::GridKey(key_char));
                        }
                    }
                }
                true
            }
            Mode::WaitAndDeactivate => {
                self.send(AppSignal::DeActivate);
                *state = Mode::Idle;
                true
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct KeyState {
    pub pressed_keys: HashSet<Key>,
    /// Set while Glyphlow is synthesizing keys itself, so the event tap does not
    /// feed its own events back in.
    pub is_simulating: bool,
}

impl KeyState {
    pub fn key_down(&mut self, key: &Key) {
        self.pressed_keys.insert(*key);
    }

    pub fn key_up(&mut self, key: &Key) {
        self.pressed_keys.remove(key);
    }
}
