use super::{AppEngine, delay};
use crate::{
    AppSignal, FilterMode, Mode, ModifierKey,
    action::perform_ocr,
    ax_element::Target,
    config::{BACKSPACE_CHAR, RoleOfInterest},
    user_interface::{MenuString, MenuStyle, hint_boxes_from_frames},
    util::{Frame, lower_ascii},
};
use log::Level;

const DEBOUNCE_TIMEOUT: u64 = 150;

impl AppEngine {
    /// The only visible hint, when the typed prefix is complete enough to act
    /// on it.
    fn sole_hint(&self, visible: &[usize]) -> Option<usize> {
        (self.ready_for_unique() && visible.len() == 1).then(|| visible[0])
    }

    pub(super) fn perform_ocr_on_frame(&mut self, frame: Frame) {
        self.drawer.clear_menus_instant();
        self.clear_cache();
        self.target = Target::Text;
        // NOTE: for images with parts out of sight
        let frame = frame.intersect(&self.overlay_frame).unwrap_or(frame);
        let languages = self.config.ocr_languages.clone();
        match perform_ocr(&frame, languages) {
            Ok(Some(ocr_res)) if !ocr_res.is_empty() => {
                let (digits, hints) = hint_boxes_from_frames(
                    ocr_res.iter().map(|(_, frame)| *frame),
                    &self.overlay_frame,
                    &self.config.theme,
                    None,
                    &self.config.hint_keys,
                    self.config.colored_frame_min_size as f64,
                );
                self.ocr_cache = Some(ocr_res);
                self.hint_width = digits;
                self.hint_boxes = hints;
                self.set_mode(Mode::OCRResultFiltering);
                self.draw_hints();
            }
            Ok(Some(_)) => {
                self.notify_then_deactivate("Empty OCR result.", Level::Warn);
            }
            Ok(None) => {
                self.notify_then_deactivate(
                    "Compiling OCR models for the first time,\ntry again in a few seconds.",
                    Level::Warn,
                );
            }
            Err(e) => {
                self.notify_then_deactivate(&format!("OCR failed: {e:?}"), Level::Error);
            }
        }
    }

    fn take_element_hint(&mut self, idx: usize) {
        if let Some(eoi) = self.element_cache.cache.get(idx)
            && let Some(element) = eoi.element()
        {
            if self.target != Target::Text {
                self.clear_hints();
            }
            let role = eoi.role();
            let context = &eoi.context;
            let frame = &eoi.frame;
            match self.target {
                Target::Clickable => {
                    let center = frame.center();
                    self.press_on_element(element, &role, center);
                    self.resume_or_deactivate();
                }
                Target::Image => {
                    self.select(eoi.clone());
                    self.show_element_menu(role);
                }
                Target::Custom(_) => {
                    self.select(eoi.clone());
                    self.execute_pending_workflow_actions();
                }
                Target::ImageOCR => self.perform_ocr_on_frame(*frame),
                Target::Text => self.take_text_hint(FilterMode::Generic, idx),
                Target::ChildElement => {
                    self.select(eoi.clone());
                    self.activate(Target::ChildElement);
                    // Quick follow if only 1 element remaining
                    // NOTE: use count to avoid circular pointer
                    let mut count = 0;
                    while self.element_cache.cache.len() == 1 && count < 10 {
                        count += 1;
                        self.select(self.element_cache.cache[0].to_owned());
                        self.activate(Target::ChildElement);
                    }

                    if self.element_cache.cache.is_empty() {
                        let role = self
                            .selected
                            .as_ref()
                            .map(|eoi| eoi.role())
                            .unwrap_or_default();
                        self.show_element_menu(role);
                    }
                }
                Target::Scrollable => {
                    self.select(eoi.clone());
                    self.show_element_menu(RoleOfInterest::ScrollBar);
                }
                Target::Editable => {
                    self.selected = Some(eoi.clone());
                    self.focus_on_element(element);
                    self.resume_or_deactivate();
                }
                Target::Edit => {
                    self.editing = Some(eoi.clone());
                    // Focused before editing to increase the success rate
                    self.focus_on_element(element);
                    let text = context.as_deref().unwrap_or_default();
                    match self.open_editor(text) {
                        Ok(_) => {
                            self.set_mode(Mode::Idle);
                            self.selected = None;
                        }
                        Err(e) => {
                            self.notify_then_deactivate(
                                &format!("Failed to open editor: {e}"),
                                Level::Error,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Press the only hint for the user when the traversal produced a single
    /// element.
    pub(super) fn press_sole_hint(&mut self) {
        if self.element_cache.cache.len() == 1 {
            self.hint_prefix.push(self.config.hint_keys.first());
            self.check_filtering(FilterMode::Generic);
        }
    }

    /// Undo one level of filtering: a typed character first, then a multi
    /// selection end, and finally the visibility check itself.
    fn go_back_in_filtering(&mut self, mode: FilterMode) {
        if mode == FilterMode::Generic
            && self.target == Target::ChildElement
            && self.select_parent()
        {
            self.activate(Target::ChildElement);
            return;
        }
        if !self.search_prefix.is_empty() {
            self.search_prefix.clear();
            self.redraw_filtered_hints();
            return;
        }
        if self.cancel_selection_anchor() {
            return;
        }

        match mode {
            FilterMode::WordPicking => {
                self.clear_cache();
                self.show_element_menu(RoleOfInterest::PseudoText);
            }
            // Nothing typed to undo: bring back whatever the visibility check
            // hid, so those elements can be picked after all.
            FilterMode::Generic if !self.multi_selection.is_enabled() => {
                for hb in self.hint_boxes.iter_mut() {
                    hb.restore();
                }
            }
            _ => (),
        }
    }

    pub(super) fn build_search_targets(&mut self) {
        self.search_targets = if let Some(ocr_cache) = &self.ocr_cache {
            ocr_cache.iter().map(|(s, _)| lower_ascii(s)).collect()
        } else {
            self.element_cache
                .cache
                .iter()
                .map(|eoi| eoi.ascii_search_target())
                .collect()
        };
    }

    /// Type `key_char` into the hint prefix; `BACKSPACE_CHAR` deletes, or goes
    /// back when the prefix is already empty.
    pub(super) fn filter_by_hint(&mut self, key_char: char, mode: FilterMode) {
        if key_char == BACKSPACE_CHAR {
            if self.hint_prefix.is_empty() {
                self.go_back_in_filtering(mode);
                return;
            }
            self.hint_prefix.pop();
        } else if self.hint_prefix.len() < self.hint_width as usize {
            self.hint_prefix.push(key_char);
        }

        self.check_filtering(mode);
    }

    /// Type into the search prefix, debouncing the re-filter that follows.
    pub(super) fn filter_by_search(&mut self, key_char: char, mode: FilterMode) {
        if key_char == BACKSPACE_CHAR {
            if self.search_prefix.is_empty() {
                self.is_searching = false;
                self.set_mode(mode.to_app_mode());
                if self.word_picker.is_some() {
                    self.drawer.hide_search_bar();
                    self.draw_word_picker();
                } else {
                    self.drawer.clear_menus();
                    self.update_hints();
                }
                return;
            }
            self.search_prefix.pop();
        } else {
            self.search_prefix.push(key_char.to_ascii_lowercase());
        }

        self.drawer.draw_search_bar(&self.search_prefix, false);

        // Delay the heavy `check_filtering` call
        self.search_debounce_counter = self.search_debounce_counter.wrapping_add(1);
        let current_id = self.search_debounce_counter;
        let sender = self.signal_sender.clone();
        tokio::spawn(async move {
            delay(
                sender,
                AppSignal::SearchDebounce(current_id, mode),
                DEBOUNCE_TIMEOUT,
            )
            .await
        });
    }

    /// Whether the typed prefix is complete enough for a single match to be
    /// unambiguous: the full hint width is typed, or a search is active with no
    /// hint prefix narrowing it further.
    fn ready_for_unique(&self) -> bool {
        !self.is_searching
            && (self.hint_prefix.len() == self.hint_width as usize
                || (!self.search_prefix.is_empty() && self.hint_prefix.is_empty()))
    }

    /// Update the visible hints and act on an unambiguous match.
    pub(super) fn check_filtering(&mut self, mode: FilterMode) {
        let idx = if mode == FilterMode::WordPicking && !self.word_picking_in_place() {
            self.draw_word_picker();
            self.word_picker
                .as_ref()
                .filter(|_| self.ready_for_unique())
                .and_then(|wp| wp.unambiguous_match(self.multi_selection.is_enabled()))
                .map(|(idx, _)| idx)
        } else {
            let visible = self.update_hints();
            self.sole_hint(&visible)
        };
        if let Some(idx) = idx {
            match mode {
                FilterMode::Generic => self.take_element_hint(idx),
                FilterMode::OCR | FilterMode::WordPicking => self.take_text_hint(mode, idx),
            }
        }
    }

    /// A tap is a sticky click modifier in the grid and on a clickable target,
    /// multi-selection wherever there is text to select, and nothing anywhere
    /// else.
    ///
    /// A grid opened over a text selection handles modifiers for its own click.
    pub(super) fn toggle_modifier(&mut self, key: ModifierKey) {
        if self.mode() == Mode::Grid {
            self.toggle_click_modifier(key);
        } else if self.target == Target::Text || self.word_picker.is_some() {
            self.toggle_multi_selection();
            let on_off = if self.multi_selection.is_enabled() {
                "on"
            } else {
                "off"
            };
            let mut msg = MenuString::from("Multi-selection is now ");
            msg.push_styled(on_off, MenuStyle::Key).push(".");
            self.notify_styled(msg, Level::Info);
        } else if self.target == Target::Clickable {
            self.toggle_click_modifier(key);
        }
    }

    /// Toggle `key` in the sticky click modifiers and say what is held now.
    fn toggle_click_modifier(&mut self, key: ModifierKey) {
        self.click_modifiers.toggle(key);
        let mut msg = MenuString::styled(self.click_modifiers.click_type(), MenuStyle::Header);
        msg.push(" click modifiers: ");
        msg.push_styled(&self.click_modifiers.label(), MenuStyle::Key);
        self.notify_styled(msg, Level::Info);
    }
}
