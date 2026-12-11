use super::{AppEngine, delay};
use crate::{
    AppSignal, FilterMode, Mode, ModifierKey,
    action::{OCRResult, perform_ocr},
    ax_element::{ElementOfInterest, Target},
    config::{BACKSPACE_CHAR, RoleOfInterest},
    user_interface::{HintBox, MenuString, MenuStyle, hint_boxes_from_frames},
    util::{Frame, lower_ascii, select_text_range},
};
use log::Level;

const DEBOUNCE_TIMEOUT: u64 = 150;

impl AppEngine {
    /// Take the picked range as the selection and offer the text menu for it.
    fn commit_range(&mut self, text: String, frame: Frame) {
        self.select(ElementOfInterest::pseudo(None, frame));
        self.clear_hints();
        self.update_selected_text_and_show_menu(text);
    }

    /// The only visible hint, when the typed prefix is complete enough to act
    /// on it.
    fn sole_hint(&self, visible: &[usize]) -> Option<usize> {
        (self.ready_for_unique() && visible.len() == 1).then(|| visible[0])
    }

    /// The OCR result, complaining when a hint path asks for one that was never
    /// loaded.
    fn ocr_result(&self) -> Option<&OCRResult> {
        let ocr_res = self.ocr_cache.as_ref();
        if ocr_res.is_none() {
            log::warn!("build_ocr_hints called but OCR cache is not set.");
        }
        ocr_res
    }

    /// Build hint boxes from the OCR result once, then filter them like any
    /// other hints.
    fn build_ocr_hints(&mut self) {
        if self.hint_boxes.is_empty() {
            let Some(ocr_res) = self.ocr_result() else {
                return;
            };
            let (digits, ocr_hints) = {
                let iter = ocr_res.iter().map(|(_, rect)| Frame::from_cgrect(rect));
                hint_boxes_from_frames(
                    iter,
                    &self.overlay_frame,
                    &self.config.theme,
                    None,
                    &self.config.hint_keys,
                    self.config.colored_frame_min_size as f64,
                )
            };
            self.hint_width = digits;
            self.hint_boxes = ocr_hints;
            self.draw_hints();
        } else {
            let filtered_idx = self.update_hints();

            let Some(hb_idx) = self.sole_hint(&filtered_idx) else {
                return;
            };

            if self.multi_selection.is_on {
                if let Some((idx1, idx2)) = self.multi_selection.set_one_side(hb_idx) {
                    let Some(ocr_res) = self.ocr_result() else {
                        return;
                    };
                    let choices: Vec<(&str, Frame, bool)> = ocr_res
                        .iter()
                        .map(|(s, rect)| (s.as_str(), Frame::from_cgrect(rect), true))
                        .collect();
                    let (text, frame) = select_text_range(&choices, idx1, idx2)
                        .expect("Internal Error: wrong ocr hint indexing.");
                    self.commit_range(text, frame);
                } else {
                    // The first end: its hint is hidden from here on, so its
                    // frame is what keeps it in sight.
                    let frame = self
                        .ocr_result()
                        .and_then(|res| res.get(hb_idx))
                        .map(|(_, rect)| Frame::from_cgrect(rect));
                    if let Some(frame) = frame {
                        self.mark_piece(&frame);
                    }
                    self.hint_prefix.clear();
                    self.search_prefix.clear();
                    self.update_hints();
                }
            } else {
                let Some(ocr_res) = self.ocr_result() else {
                    return;
                };
                let (selected_text, cg_rect) = ocr_res
                    .get(hb_idx)
                    .expect("Internal Error: wrong ocr hint indexing.");
                let selected_text = selected_text.clone();
                let frame = Frame::from_cgrect(cg_rect);
                // Context initialized as None, but updated right after
                self.commit_range(selected_text, frame);
            }
        }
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
                self.ocr_cache = Some(ocr_res);
                self.hint_prefix.clear();
                self.set_mode(Mode::OCRResultFiltering);
                self.build_ocr_hints();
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

    /// Recompute the visible hints and, when exactly one is left, act on it.
    async fn filter_by_key(&mut self) {
        let filtered_indices = self.update_hints();

        if let Some(hb_idx) = self.sole_hint(&filtered_indices)
            && let Some(HintBox { idx, .. }) = self.hint_boxes.get(hb_idx)
            && let Some(eoi) = self.element_cache.cache.get(*idx)
            && let Some(element) = eoi.element()
        {
            if !self.multi_selection.is_on {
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
                Target::Text => {
                    if self.multi_selection.is_on {
                        if let Some((idx1, idx2)) = self.multi_selection.set_one_side(*idx) {
                            // NOTE: Role based filtering only when the roles on both sides match
                            let role_ref = if self
                                .multi_selection
                                .role
                                .as_ref()
                                .is_some_and(|other| role == *other)
                            {
                                Some(&role)
                            } else {
                                None
                            };
                            let (text, frame) = self
                                .element_cache
                                .select_range(idx1, idx2, role_ref)
                                .expect("Internal Error: wrong indexing of hints.");
                            self.commit_range(text, frame);
                        } else {
                            self.multi_selection.role = Some(role);
                            // The first end: its hint is hidden from here on, so
                            // its frame is what keeps it in sight.
                            self.mark_piece(frame);
                            self.hint_prefix.clear();
                            self.search_prefix.clear();
                            self.update_hints();
                        }
                    } else if context.is_some() {
                        self.select(eoi.clone());
                        self.show_element_menu(role);
                    }
                }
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
    pub(super) async fn press_sole_hint(&mut self) {
        if self.element_cache.cache.len() == 1 {
            self.hint_prefix.push(self.config.hint_keys.first());
            self.filter_by_key().await;
        }
    }

    /// Undo one level of filtering: a typed character first, then a multi
    /// selection end, and finally the visibility check itself.
    fn go_back_in_filtering(&mut self, mode: FilterMode) {
        match mode {
            // Go back 1 level in element explorer
            FilterMode::Generic if self.target == Target::ChildElement && self.select_parent() => {
                self.activate(Target::ChildElement);
            }
            FilterMode::WordPicking => {
                if !self.search_prefix.is_empty() {
                    self.search_prefix.clear();
                    self.draw_word_picker();
                } else if !self.multi_selection.is_on || self.multi_selection.one_side_idx.is_none()
                {
                    // Go back to text action menu, taking the in-place hints down
                    // with the picker.
                    self.word_picker = None;
                    self.clear_hints();
                    self.hint_boxes.clear();
                    self.show_element_menu(RoleOfInterest::PseudoText);
                } else {
                    self.clear_one_side();
                    self.draw_word_picker();
                }
            }
            FilterMode::Generic | FilterMode::OCR if !self.search_prefix.is_empty() => {
                self.search_prefix.clear();
                self.update_hints();
            }
            FilterMode::Generic | FilterMode::OCR if self.multi_selection.is_on => {
                self.clear_one_side();
                self.update_hints();
            }
            // Nothing typed to undo: bring back whatever the visibility check
            // hid, so those elements can be picked after all.
            FilterMode::Generic => {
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
    pub(super) async fn filter_by_hint(&mut self, key_char: char, mode: FilterMode) {
        if key_char == BACKSPACE_CHAR {
            if self.hint_prefix.is_empty() {
                self.go_back_in_filtering(mode);
                return;
            }
            self.hint_prefix.pop();
        } else if self.hint_prefix.len() < self.hint_width as usize {
            self.hint_prefix.push(key_char);
        }

        self.check_filtering(mode).await;
    }

    /// Type into the search prefix, debouncing the re-filter that follows.
    pub(super) async fn filter_by_search(&mut self, key_char: char, mode: FilterMode) {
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

    pub(super) async fn check_filtering(&mut self, mode: FilterMode) {
        match mode {
            FilterMode::OCR => {
                self.build_ocr_hints();
            }
            FilterMode::Generic => {
                self.filter_by_key().await;
            }
            FilterMode::WordPicking => {
                // In place, checking redraws the hints as it filters them, so
                // drawing here as well would update twice.
                if !self.word_picking_in_place() {
                    self.draw_word_picker();
                }
                self.check_word_picker();
            }
        }
    }

    /// If the match is unambiguous, update the selected text and show the menu.
    pub(super) fn check_word_picker(&mut self) {
        if self.word_picking_in_place() {
            // Refresh first: a partial prefix still narrows what is visible,
            // even though it cannot act yet.
            let visible = self.update_hints();
            if let Some(hb_idx) = self.sole_hint(&visible)
                && let Some(word_idx) = self.hint_boxes.get(hb_idx).map(|hb| hb.idx)
            {
                self.take_word(word_idx);
            }
            return;
        }

        if !self.ready_for_unique() {
            return;
        }
        let Some(idx) = self
            .word_picker
            .as_ref()
            .and_then(|wp| wp.unambiguous_match(self.multi_selection.is_on))
            .map(|(idx, _)| idx)
        else {
            return;
        };
        self.take_word(idx);
    }

    /// Take the word at `idx`, or start a multi-selection side and redraw the
    /// picker. The picked word keeps its offset in the source element, so
    /// another split of it still knows where its words are.
    fn take_word(&mut self, idx: usize) {
        if self.multi_selection.awaiting_second_end() {
            // The first end: the picker stays up for the second, and the piece's
            // frame takes over from the hint that just hid.
            if let Some(frame) = self.word_picker.as_ref().and_then(|wp| wp.frame(idx)) {
                self.mark_piece(&frame);
            }
            self.multi_selection.set_one_side(idx);
            self.hint_prefix.clear();
            self.search_prefix.clear();
            self.draw_word_picker();
            return;
        }

        let picked = {
            let Some(wp) = self.word_picker.as_ref() else {
                return;
            };
            if self.multi_selection.is_on {
                self.multi_selection
                    .set_one_side(idx)
                    .and_then(|(idx1, idx2)| {
                        wp.select_range(idx1, idx2).map(|(text, offset)| {
                            (text, offset, wp.in_place, wp.range_frame(idx1, idx2))
                        })
                    })
            } else {
                wp.word(idx)
                    .map(|(text, offset)| (text, offset, wp.in_place, None))
            }
        };

        let Some((text, offset, in_place, frame)) = picked else {
            if self.multi_selection.is_on {
                self.hint_prefix.clear();
                self.search_prefix.clear();
                self.draw_word_picker();
            }
            return;
        };

        // Both ends are one range now, and its frame replaces the first end's.
        if let Some(frame) = frame {
            self.mark_piece(&frame);
        }

        self.clear_hints();
        self.hint_boxes.clear();
        self.hint_prefix.clear();
        self.search_prefix.clear();
        self.update_selected_text_at_and_show_menu(text.into(), offset, in_place);
        self.word_picker = None;
    }

    /// A tap is a sticky click modifier in the grid and on a clickable target,
    /// multi-selection wherever there is text to select, and nothing anywhere
    /// else.
    ///
    /// The grid wins over text: it is about clicking cells, and a grid opened
    /// over a text selection still has that text behind it.
    pub(super) fn toggle_modifier(&mut self, key: ModifierKey) {
        if self.mode() == Mode::Grid {
            self.toggle_click_modifier(key);
        } else if self.target == Target::Text || self.word_picker.is_some() {
            // Turning the selection off drops the end it had marked, and gives
            // back the hint that end was hiding.
            if self.multi_selection.one_side_idx.is_some() {
                self.clear_one_side();
                if self.word_picker.is_some() {
                    self.draw_word_picker();
                } else {
                    self.update_hints();
                }
            }
            self.multi_selection.toggle();
            let on_off = if self.multi_selection.is_on {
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
