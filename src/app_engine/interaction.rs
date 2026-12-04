use super::AppEngine;
use crate::{
    AppSignal, Mode, ScrollAction, TextAction,
    action::{
        WordPicker, get_dictionary_attributed_string, screen_shot, text_from_clipboard,
        text_to_clipboard,
    },
    ax_element::{ElementOfInterest, GetAttribute, SetAttribute},
    config::RoleOfInterest,
    os_util::pointer_position,
    util::{TextEdit, text_edits},
};
use accessibility::{AXUIElement, AXUIElementActions, AXUIElementAttributes};
use accessibility_sys::{
    kAXErrorAttributeUnsupported, kAXErrorCannotComplete, kAXFocusedAttribute,
};
use core_foundation::{base::TCFType, boolean::CFBoolean, number::CFNumber, string::CFString};
use log::Level;
use monio::{Button, Event, Key, ScrollDirection};
use std::{borrow::Cow, thread::sleep, time::Duration};

const SCALE_FACTOR: f64 = 1.5;
/// How far each move of a synthetic drag travels
const DRAG_STEP_IN_PX: f64 = 20.0;
/// How long to pause between those moves, in milliseconds.
const DRAG_STEP_IN_MS: u64 = 8;
/// NOTE: How long to let the cleared overlay reach the display before it is captured,
/// in milliseconds. Hiding a layer only commits the change; ScreenCaptureKit
/// captures the last presented frame, which is still the one with the menu drawn.
const OVERLAY_CLEAR_SETTLE_IN_MS: u64 = 50;

/// Either ranged primitive can acknowledge a write without editing anything.
#[derive(Clone, Copy)]
enum TextChannel {
    SelectedText,
    ReplaceRange,
}

impl TextChannel {
    fn other(self) -> Self {
        match self {
            Self::SelectedText => Self::ReplaceRange,
            Self::ReplaceRange => Self::SelectedText,
        }
    }

    fn write(self, ele: &AXUIElement, edit: &TextEdit) {
        match self {
            Self::SelectedText => {
                ele.set_selected_range(edit.location, edit.length);
                ele.set_selected_text(&edit.replacement);
            }
            Self::ReplaceRange => {
                ele.replace_text_in_range(edit.location, edit.length, &edit.replacement);
            }
        }
    }
}

impl AppEngine {
    pub(super) const KEY_OP_INTERVAL_IN_MS: u64 = 20;
    /// Move the mouse to `(end_x, end_y)` with a fading triangle cursor trail animation.
    pub(super) fn move_mouse_with_trail(&self, end_x: f64, end_y: f64) {
        // Both ends in AX coordinates, so `draw_trail` calibrates them alike.
        if self.config.theme.enable_animation
            && let Some((start_x, start_y)) = pointer_position()
        {
            self.drawer.draw_trail(
                start_x,
                start_y,
                end_x,
                end_y,
                &self.config.theme.hint_bg_color,
            );
        }
        if let Err(e) = monio::mouse_move(end_x, end_y) {
            log::error!("Failed to move mouse to ({end_x}, {end_y}): {e}");
        }
    }

    /// Move the cursor and click, with a ripple at the click point.
    pub(super) fn simulate_click(&self, x: f64, y: f64, button: Button) {
        self.simulate_click_holding(x, y, button, &[]);
    }

    /// [`Self::simulate_click`] with the sticky click modifiers held, which are
    /// released afterwards.
    pub(super) fn simulate_click_with_modifiers(&mut self, x: f64, y: f64, button: Button) {
        let modifiers = self.click_modifiers.keys();
        self.simulate_click_holding(x, y, button, &modifiers);
        self.click_modifiers.reset();
    }

    /// [`Self::simulate_click`] with `keys` held down for the click itself.
    ///
    /// Left click deliberately picks an out-of-range colour index, so it falls
    /// back to the hint background colour.
    pub(super) fn simulate_click_holding(&self, x: f64, y: f64, button: Button, keys: &[Key]) {
        self.move_mouse_with_trail(x, y);

        if self.config.theme.enable_animation {
            let frame_colors = &self.config.theme.frame_colors;
            let default_color = &self.config.theme.hint_bg_color;
            let color_idx = match button {
                Button::Left => frame_colors.len(),
                Button::Right => 0,
                Button::Middle => 1,
                _ => 2,
            };
            let color = frame_colors.get(color_idx).unwrap_or(default_color);
            self.drawer.draw_ripple(x, y, color);
        }
        if let Err(e) = self.holding(keys, || monio::mouse_click(button)) {
            log::error!("Failed to click mouse button {button:?}: {e}");
        }
    }

    /// Drag from where the pointer is to `(x, y)` with the sticky click
    /// modifiers held, which are released afterwards.
    pub(super) fn simulate_drag_with_modifiers(&mut self, x: f64, y: f64, button: Button) {
        let modifiers = self.click_modifiers.keys();
        self.simulate_drag_holding(x, y, button, &modifiers);
        self.click_modifiers.reset();
    }

    /// Press `button` (with `keys` held), walk the pointer to `(x, y)` in small
    /// steps, then release.
    ///
    /// The trailing pause lets the drop target see the last move before the
    /// button comes up.
    pub(super) fn simulate_drag_holding(&self, x: f64, y: f64, button: Button, keys: &[Key]) {
        self.holding(keys, || {
            if let Err(e) = monio::mouse_press(button) {
                log::error!("Failed to press mouse button {button:?} for drag: {e}");
                return;
            }
            self.drag_pointer_to(x, y);
            sleep(Duration::from_millis(Self::KEY_OP_INTERVAL_IN_MS));
            if let Err(e) = monio::mouse_release(button) {
                log::error!("Failed to release mouse button {button:?} after drag: {e}");
            }
        });
    }

    /// Move the pointer to `(x, y)` one small move at a time, so the app under
    /// the press sees a drag rather than a teleport.
    fn drag_pointer_to(&self, x: f64, y: f64) {
        let Some((start_x, start_y)) = pointer_position() else {
            if let Err(e) = monio::mouse_move(x, y) {
                log::error!("Failed to move mouse during drag: {e}");
            }
            return;
        };

        let (dx, dy) = (x - start_x, y - start_y);
        let steps = (dx.hypot(dy) / DRAG_STEP_IN_PX).ceil().max(1.0);
        for step in 1..=steps as usize {
            let t = step as f64 / steps;
            if let Err(e) = monio::mouse_move(start_x + dx * t, start_y + dy * t) {
                log::error!("Failed to move mouse during drag: {e}");
                return;
            }
            sleep(Duration::from_millis(DRAG_STEP_IN_MS));
        }
    }

    /// Press `keys`, run `action`, then release them in reverse.
    ///
    /// The presses are marked as simulated so the event tap passes them on
    /// instead of reading them back as user input. The action waits a beat, so
    /// the cursor and the held keys have both settled by the time it runs.
    fn holding<T>(&self, keys: &[Key], action: impl FnOnce() -> T) -> T {
        self.set_simulating_key(true);
        for key in keys {
            let _ = monio::key_press(*key);
        }
        sleep(Duration::from_millis(Self::KEY_OP_INTERVAL_IN_MS));

        let result = action();

        for key in keys.iter().rev() {
            let _ = monio::key_release(*key);
        }
        self.set_simulating_key(false);

        result
    }

    pub(super) fn focus_on_element(&self, element: &AXUIElement) {
        element.set_attribute_by_name(kAXFocusedAttribute, CFBoolean::true_value().as_CFType());
    }

    /// Focus the element and press it, falling back to a synthetic click for
    /// Electron apps and for cells.
    pub(super) fn press_on_element(
        &self,
        element: &AXUIElement,
        role: &RoleOfInterest,
        center: (f64, f64),
    ) {
        let (x, y) = center;
        self.focus_on_element(element);

        if self.last_app_window_info.is_electron
            || *role == RoleOfInterest::Cell
            || self.click_modifiers.is_active()
        {
            // An accessibility press cannot hold a modifier, so a sticky one sends
            // the pick through a synthetic click instead.
            let modifiers = self.click_modifiers.keys();
            self.simulate_click_holding(x, y, self.click_modifiers.button(), &modifiers);
        } else if let Err(e) = element.press() {
            log::warn!("Failed to do UI press on element: {e}");
            if !is_false_alarm(&e) {
                log::info!("Simulating mouse click instead...");
                self.simulate_click(x, y, Button::Left);
            }
        };
    }

    fn scroll_to_value(&self, element: &AXUIElement, val: f64) {
        if let Err(e) = element.set_value(CFNumber::from(val.clamp(0.0, 1.0)).as_CFType()) {
            log::warn!("Failed to set value to the selected scroll bar: {e}.");
        };
    }

    /// Show the element's context menu, or synthesize a right click for Electron
    /// apps.
    pub(super) fn right_click_menu_on_element(&self, element: &AXUIElement, center: (f64, f64)) {
        let (x, y) = center;

        if self.last_app_window_info.is_electron {
            self.simulate_click(x, y, Button::Right);
        } else if let Err(e) = element.show_menu() {
            log::warn!("Failed to show menu on element: {e}");
            if !is_false_alarm(&e) {
                log::info!("Simulating mouse click instead...");
                self.simulate_click(x, y, Button::Right);
            }
        };
    }

    pub(super) fn select_parent(&mut self) -> bool {
        let Some(parent) = self
            .selected
            .as_ref()
            .and_then(|eoi| eoi.element())
            .and_then(|ele| ele.parent().ok())
        else {
            return false;
        };

        let frame = parent.get_frame(self.overlay_frame);
        self.select(ElementOfInterest::new(
            parent,
            None,
            RoleOfInterest::Generic,
            frame,
        ));
        true
    }

    /// Run a text action, keeping the drawing when the action just built
    /// something deactivating would tear down — the word picker or the
    /// dictionary view.
    pub(super) fn perform_text_action(&mut self, ta: TextAction) {
        let text = self
            .selected
            .as_ref()
            .and_then(|eoi| eoi.context.clone())
            .expect("Internal Error: No selected text in the text action menu.");

        let mut keep_drawing = true;
        // TODO:
        // 1. URL handling
        match ta {
            TextAction::Copy => {
                text_to_clipboard(&text);
                self.resume_or_notify_deactivate("Copied to clipboard.");
            }
            TextAction::Dictionary => {
                log::trace!("Looking up `{text}` in Apple Dictionary.");
                if let Some(attr_string) = get_dictionary_attributed_string(
                    &text,
                    &self.config.dictionaries,
                    &self.config.theme,
                ) {
                    self.drawer
                        .draw_attributed_string(&self.config.theme, attr_string, false);
                    // Whatever its height, the dictionary is what the keys are
                    // about from here. Leaving the text menu in charge would let
                    // a text action fire under it.
                    self.set_mode(Mode::DictionaryScrolling);
                } else {
                    self.notify("No definition found.", Level::Warn);
                }
            }
            TextAction::Split => {
                self.set_mode(Mode::WordPicking);
                self.clear_cache();
                let (w, h) = self.drawer.current_screen_frame.size();
                let screen_ratio = w / (h + 0.01);
                let word_picker = WordPicker::new(
                    text,
                    screen_ratio,
                    &self.overlay_frame,
                    &self.config.theme,
                    &self.config.hint_keys,
                    &self.drawer,
                    self.selected.as_ref(),
                );
                self.hint_width = word_picker.digits;
                let in_place = word_picker.in_place;

                self.word_picker = Some(word_picker);
                if in_place {
                    // The hints take the words' place on screen, so the text
                    // action menu that got us here has nothing left to say.
                    self.drawer.clear_menus();
                    self.start_word_hints();
                }
            }
            TextAction::Editor => {
                self.editing = self.selected.clone();
                if let Err(e) = self.open_editor(&text) {
                    self.notify_then_deactivate(
                        &format!("Failed to open editor: {e}"),
                        Level::Error,
                    );
                } else {
                    keep_drawing = false
                }
            }
            TextAction::UserDefined(idx) => {
                self.take_external_action(idx, &text);
            }
        };

        if !keep_drawing {
            self.resume_or_deactivate();
        }
    }

    fn simulate_scroll(delta: f64) {
        let direction = if delta > 0.0 {
            ScrollDirection::Up
        } else {
            ScrollDirection::Down
        };
        if let Err(e) = monio::simulate(&Event::mouse_wheel(0.0, 0.0, direction, delta)) {
            log::error!("Failed to simulate scroll {delta}: {e}");
        }
    }

    /// Halve or double the scroll distance. `false` means `sa` is some other
    /// scroll action, which the caller still has to handle.
    pub(super) fn scale_scroll_distance(&mut self, sa: ScrollAction) -> bool {
        match sa {
            ScrollAction::IncreaseDistance => self.config.scroll_distance *= SCALE_FACTOR,
            ScrollAction::DecreaseDistance => self.config.scroll_distance /= SCALE_FACTOR,
            _ => return false,
        }
        true
    }

    /// Scroll a scroll bar by value, or synthesize wheel events for any other
    /// element.
    pub(super) fn perform_scroll_action(&mut self, sa: ScrollAction) {
        let Some(selected) = self.selected.as_ref() else {
            return;
        };
        let Some(element) = selected.element() else {
            return;
        };
        let role = selected.role();
        let frame = selected.frame;

        if role == RoleOfInterest::ScrollBar {
            let Some(old_val) = element
                .value()
                .ok()
                .and_then(|v| v.downcast::<CFNumber>())
                .and_then(|f| f.to_f64())
            else {
                self.notify_then_deactivate("Failed to get scroll bar value.", Level::Error);
                return;
            };

            let scroll_unit = self.config.scroll_distance;
            match sa {
                ScrollAction::DownRight => {
                    self.scroll_to_value(element, old_val + scroll_unit);
                }
                ScrollAction::UpLeft => {
                    self.scroll_to_value(element, old_val - scroll_unit);
                }
                ScrollAction::IncreaseDistance | ScrollAction::DecreaseDistance => {
                    self.scale_scroll_distance(sa);
                }
                ScrollAction::Top => {
                    self.scroll_to_value(element, 0.0);
                    self.show_element_menu(RoleOfInterest::ScrollBar);
                }
                ScrollAction::Bottom => {
                    self.scroll_to_value(element, 1.0);
                    self.show_element_menu(RoleOfInterest::ScrollBar);
                }
            }
        } else {
            let distance = (frame.size().1 * self.config.scroll_distance).max(1.0);
            match sa {
                ScrollAction::DownRight => {
                    Self::simulate_scroll(-distance);
                }
                ScrollAction::UpLeft => {
                    Self::simulate_scroll(distance);
                }
                ScrollAction::IncreaseDistance | ScrollAction::DecreaseDistance => {
                    self.scale_scroll_distance(sa);
                }
                ScrollAction::Top => {
                    Self::simulate_scroll(999999.0);
                    self.show_element_menu(RoleOfInterest::ScrollBar);
                }
                ScrollAction::Bottom => {
                    Self::simulate_scroll(-999999.0);
                    self.show_element_menu(RoleOfInterest::ScrollBar);
                }
            }
        }
    }

    /// Replace the selection's text, keeping where that text starts in the
    /// element: a picked word or range is a slice of what the element holds.
    /// `in_place` carries the picker's state into the new piece, so a later split
    /// stays in the menu when this one was not drawn on screen.
    pub(super) fn update_selected_text_at_and_show_menu(
        &mut self,
        new_text: String,
        offset: usize,
        in_place: bool,
    ) {
        if let Some(selected) = self.selected.as_mut() {
            selected.set_text_piece(new_text, offset, in_place);
        }
        self.show_element_menu(RoleOfInterest::PseudoText);
    }

    /// Replace the selection's text with text that has no place in the element
    /// (clipboard contents, an external action's output).
    pub(super) fn update_selected_text_and_show_menu(&mut self, new_text: String) {
        self.update_selected_text_at_and_show_menu(new_text, 0, false);
    }

    /// Put the clipboard's text up for action, or warn when it is empty.
    pub(super) fn read_clipboard(&mut self) {
        if let Some(text) = text_from_clipboard() {
            self.selected = Some(ElementOfInterest::pseudo(
                None,
                self.last_app_window_info.frame,
            ));
            self.update_selected_text_and_show_menu(text);
        } else {
            self.notify_then_deactivate("No text found in clipboard.", Level::Warn);
        }
    }

    /// Screenshot the selection, or the whole focused window when nothing is
    /// selected, and put it on the clipboard.
    pub(super) fn take_screenshot(&mut self) {
        self.clear_cache();
        self.clear_drawing();
        sleep(Duration::from_millis(OVERLAY_CLEAR_SETTLE_IN_MS));
        let frame = self
            .selected
            .as_ref()
            .map(|eoi| eoi.frame)
            .unwrap_or(self.last_app_window_info.frame);
        if screen_shot(&frame) {
            self.resume_or_notify_deactivate("Screenshot copied to clipboard.");
        } else {
            self.notify_then_deactivate("Failed to take screenshot.", Level::Error);
        }
    }

    /// Rewrite changed spans to keep formatting; Electron gets a whole-value write.
    pub(super) fn update_editing_text(&mut self, new_text: String) {
        let Some(ele) = self.editing.as_ref().and_then(|eoi| eoi.element()).cloned() else {
            return;
        };
        let current = ele.value().ok().and_then(|v| v.downcast::<CFString>());
        if current.as_ref().is_some_and(|s| *s == new_text.as_str()) {
            return;
        }
        // Electron ignores both ranged primitives, so it keeps the old
        // whole-value write; an unreadable AXValue ends up there too.
        let incremental = !self.last_app_window_info.is_electron;
        let Some(current) = current.filter(|_| incremental) else {
            if let Err(e) = ele.set_value(CFString::new(&new_text).as_CFType()) {
                log::warn!("Failed to set the text of focused element: {ele:?}\n Error: {e}");
                self.editing = None;
            }
            return;
        };

        Self::apply_ranged_edits(&ele, current, &new_text);
    }

    /// Try both ranged primitives until one actually changes the text. A
    /// whole-value write here would drop every formatting run.
    fn apply_ranged_edits(ele: &AXUIElement, current: CFString, new_text: &str) {
        // `Cow` borrows the CFString's buffer unless it was UTF-16.
        let edits = text_edits(&Cow::from(&current), new_text);
        // Settability only picks the order; an inconclusive readback must not
        // apply the same edits twice through the other channel.
        let first = if ele.is_selected_text_settable() {
            TextChannel::SelectedText
        } else {
            TextChannel::ReplaceRange
        };
        for channel in [first, first.other()] {
            for edit in edits.iter().rev() {
                channel.write(ele, edit);
            }
            let Some(after) = ele.value().ok().and_then(|v| v.downcast::<CFString>()) else {
                log::warn!("Could not read back the edited text; leaving it as-is.");
                return;
            };
            if after != current {
                return;
            }
        }
        log::warn!("Ranged text edits were not applied; leaving the text untouched.");
    }

    /// Write `text` to the temp file and launch the editor on it.
    ///
    /// `{glyphlow_temp_file}` in the configured args is replaced with that path.
    pub(super) fn open_editor(&self, text: &str) -> Result<(), Box<dyn std::error::Error>> {
        let editor = self
            .config
            .editor
            .as_ref()
            .expect("Internal Error: No editor set.");

        let _ = std::fs::write(&self.temp_file, text);
        let temp_fp = self
            .temp_file
            .to_str()
            .unwrap_or_else(|| panic!("Failed to get temp file path for {:?}.", self.temp_file));

        let args = editor
            .args
            .iter()
            .map(|arg| arg.replace("{glyphlow_temp_file}", temp_fp));
        let mut child = std::process::Command::new(&editor.command)
            .args(args)
            .spawn()?;

        let sender = self.signal_sender.clone();
        std::thread::spawn(move || {
            if let Err(e) = child.wait() {
                log::error!("Editor failed to run: {e}");
            }
            let _ = sender.blocking_send(AppSignal::DeActivate);
        });
        Ok(())
    }

    /// Run a user-defined text action.
    ///
    /// `{glyphlow_text}` in the args is replaced with the selection, and whatever
    /// the command then writes to stdout replaces it in turn.
    fn take_external_action(&mut self, idx: usize, selected_text: &str) {
        let action = self
            .config
            .text_actions
            .get(idx)
            .expect("Internal Error: text action index out of bounds.");
        let args = action
            .args
            .iter()
            .map(|arg| arg.replace("{glyphlow_text}", selected_text));
        let Ok(child) = std::process::Command::new(&action.command)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            self.notify_then_deactivate(
                &format!(
                    "Failed to spawn command: {} {}",
                    action.command,
                    action.args.join(" ")
                ),
                Level::Error,
            );
            return;
        };

        match child.wait_with_output() {
            Ok(o) => {
                if !o.stdout.is_empty() {
                    let new_text = String::from_utf8_lossy(&o.stdout)
                        .trim_end_matches('\n')
                        .to_string();
                    self.update_selected_text_and_show_menu(new_text);
                } else if !o.stderr.is_empty() {
                    self.notify_then_deactivate(
                        &format!("External stderr: {}", String::from_utf8_lossy(&o.stderr)),
                        Level::Error,
                    );
                } else {
                    // Normal exit without new context
                    self.resume_or_deactivate();
                }
            }
            Err(e) => {
                self.notify_then_deactivate(&format!("Failed to run command: {e}"), Level::Error);
            }
        }
    }
}

/// Whether an AX error means the action probably went through, only slower than
/// the API waited for — clicking again would perform it twice.
fn is_false_alarm(e: &accessibility::Error) -> bool {
    matches!(
        e,
        accessibility::Error::Ax(err_num)
            if *err_num == kAXErrorCannotComplete || *err_num == kAXErrorAttributeUnsupported
    )
}
