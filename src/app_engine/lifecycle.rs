use super::{AppEngine, MultiSelection, delay};
use crate::{
    AppSignal, FilterMode, Mode,
    ax_element::{
        ElementOfInterest, ElementSignal, GetAttribute, Target, ThreadSafeElement, traverse,
    },
    config::{GlyphlowConfig, RoleOfInterest, VisibilityCheckingLevel},
    user_interface::{
        HintBox, MenuString, MenuStyle, find_overlaps, frame_color, resolve_collisions,
    },
    util::{AppWindowInfo, element_at_point, get_focused_window},
};
use accessibility::{AXUIElement, AXUIElementAttributes};
use accessibility_sys::AXUIElementRef;
use core_foundation::base::TCFType;
use log::Level;
use objc2::rc::autoreleasepool;
use objc2_quartz_core::CATransaction;
use std::{path::PathBuf, sync::mpsc::Receiver};

/// How long a notification stays on screen, in milliseconds.
const SHORT_TIMEOUT_MS: u64 = 1_000;
const DEBUG_TIMEOUT_MS: u64 = 5_000;
const LONG_TIMEOUT_MS: u64 = 2_000;

impl AppEngine {
    pub(super) fn set_mode(&self, mode: Mode) {
        log::trace!("Set mode: {mode:?}");
        if let Ok(mut state) = self.state.lock() {
            *state = mode;
        }
    }

    pub(super) fn set_simulating_key(&self, flag: bool) {
        if let Ok(mut ks) = self.key_state.lock() {
            ks.is_simulating = flag;
        }
    }

    pub(super) fn check_mode(&self, mode: Mode) -> bool {
        self.state.try_lock().is_ok_and(|s| *s == mode)
    }

    pub(super) fn mode(&self) -> Mode {
        self.state.lock().map_or(Mode::Idle, |s| *s)
    }

    pub(super) fn deactivate(&mut self) {
        self.clear_cache();
        self.clear_drawing();
        self.selected = None;
        self.hint_width = 0;
        self.end_workflow();
        self.set_mode(Mode::Idle);
    }

    pub(super) fn clear_cache(&mut self) {
        self.word_picker = None;
        self.ocr_cache = None;
        self.clear_hints();
        self.element_cache.clear();
        self.hint_prefix.clear();
        self.search_prefix.clear();
        self.search_targets.clear();
        self.search_debounce_counter = 0;
        self.is_searching = false;
        self.multi_selection = MultiSelection::Off;
        self.drawer.show_selection_anchor(None);
        self.click_modifiers.reset();
        self.menu_prefix.clear();
    }

    pub(super) fn notify_then_deactivate(&mut self, text: &str, log_level: Level) {
        self.end_workflow();
        self.set_mode(Mode::WaitAndDeactivate);
        self.notify(text, log_level);
    }

    pub(super) fn notify(&mut self, text: &str, log_level: Level) {
        let msg = match log_level {
            Level::Error => MenuString::styled(text, MenuStyle::Error),
            Level::Warn => MenuString::styled(text, MenuStyle::Header),
            _ => MenuString::from(text),
        };
        self.notify_styled(msg, log_level);
    }

    pub(super) fn notify_styled(&mut self, msg: MenuString, log_level: Level) {
        let timeout_millis = match log_level {
            Level::Trace | Level::Info => SHORT_TIMEOUT_MS,
            Level::Debug => DEBUG_TIMEOUT_MS,
            _ => LONG_TIMEOUT_MS,
        };
        log::log!(log_level, "{}", msg.text);
        let id = self.drawer.notify(&self.config.theme, &msg);
        let sender = self.signal_sender.clone();
        tokio::spawn(async move {
            delay(sender, AppSignal::ClearNotification(id), timeout_millis).await
        });
    }

    /// Refresh the focused window and put its frame on screen.
    ///
    /// Returns `false` when the focused window could not be determined, leaving
    /// `last_app_window_info` untouched — possibly still the sentinel default,
    /// whose window is the *system-wide* element. Callers deriving a selection
    /// from it must check this.
    pub fn refresh_front_window(&mut self) -> bool {
        self.refresh_front_window_inner(true)
    }

    /// Refresh the focused window without moving the selection frame on screen.
    pub(super) fn refresh_front_window_silent(&mut self) -> bool {
        self.refresh_front_window_inner(false)
    }

    fn refresh_front_window_inner(&mut self, draw_frame: bool) -> bool {
        let Some(app_win_info) = get_focused_window(
            self.overlay_frame,
            &self.last_app_window_info,
            self.config.electron_initial_wait_ms,
        ) else {
            return false;
        };

        self.drawer.select_screen_frame(&app_win_info.frame);
        if draw_frame {
            self.drawer.draw_frame(&app_win_info.frame);
        }
        // Only an app change can alter the overrides; this runs on every refresh.
        let app_changed = app_win_info.bundle_id != self.last_app_window_info.bundle_id;
        self.last_app_window_info = app_win_info;
        if app_changed {
            self.apply_app_override();
        }
        true
    }

    /// Point the live config at the focused app, undoing the previous one first.
    pub(super) fn apply_app_override(&mut self) {
        self.clear_app_override();

        let overrides = self
            .config
            .apps
            .get(&self.last_app_window_info.bundle_id)
            .cloned();
        let displaced = overrides.map(|over| self.config.apply_overrides(&over));
        self.config_displaced = displaced;

        self.element_cache.reload_config(&self.config);
        self.drawer.reload_theme(&self.config.theme);
    }

    /// Put the global values back, undoing whatever the focused app displaced.
    pub(super) fn clear_app_override(&mut self) {
        if let Some(displaced) = self.config_displaced.take() {
            self.config.apply_overrides(&displaced);
        }
    }

    /// Select the focused window as the default element of interest, so that
    /// element-relative workflows (press, menu) have something to act on.
    ///
    /// Callers must have called [`Self::refresh_front_window`] first **and
    /// checked that it returned `true`**: otherwise this selects the sentinel
    /// system-wide element, and a generic workflow would act on the middle of the
    /// screen.
    pub fn select_focused_window(&mut self) {
        let AppWindowInfo { window, frame, .. } = &self.last_app_window_info;
        self.selected = Some(ElementOfInterest::new(
            window.clone(),
            None,
            RoleOfInterest::Window,
            *frame,
        ));
    }

    /// Start a traversal for `target` and hand back the channel its results
    /// arrive on.
    pub(super) fn ui_element_traverse_on_activation(
        &mut self,
        target: Target,
    ) -> Receiver<ElementSignal> {
        // HACK: abuse self.target to mark whether to call external editor
        self.target = target.clone();
        let target = match target {
            Target::Edit => Target::Editable,
            _ => target,
        };

        let window = self.last_app_window_info.window.clone();
        let window_frame = self.last_app_window_info.frame;
        // The menu `ShowMenu` opens is a window of its own.
        let app_wide = matches!(target, Target::Custom(_));
        let (scope_root, vis_frame, vis_level) = if app_wide {
            let app = window.parent().unwrap_or(window);
            (app, self.overlay_frame, VisibilityCheckingLevel::Loosest)
        } else {
            (window, window_frame, self.config.visibility_checking_level)
        };

        if self.selected.is_none() {
            self.selected = Some(ElementOfInterest::new(
                scope_root.clone(),
                None,
                RoleOfInterest::Generic,
                window_frame,
            ));
        }

        let (root, parent_frame) = self
            .selected
            .as_ref()
            .filter(|_| !app_wide)
            .and_then(|sel| sel.element().map(|e| (e.clone(), sel.frame)))
            .unwrap_or((scope_root, window_frame));

        let (result_tx, result_rx) = std::sync::mpsc::channel();
        let safe_root = ThreadSafeElement(root);
        let _ = std::thread::spawn(move || {
            traverse(
                safe_root,
                parent_frame,
                vis_frame,
                target,
                vis_level,
                &result_tx,
            );
        });

        result_rx
    }

    const HINTBOX_FLUSH_BATCH_SIZE: usize = 5;

    /// Clear the previous state, traverse for `target`, and draw hint boxes as
    /// the results stream in.
    pub(super) fn activate(&mut self, target: Target) {
        // NOTE: make sure filtering mode is set for all kinds of activations
        self.set_mode(Mode::Filtering(FilterMode::Generic));

        log::debug!("Start traversing, target: {target:?}");
        self.run_traversal(target, true);
        log::debug!("Finish traversing");
    }

    /// Traverse for `target` and draw what it finds, returning whether anything
    /// matched. A silent run skips the empty-result notification for pollers.
    pub(super) fn run_traversal(&mut self, target: Target, notify_empty: bool) -> bool {
        self.clear_cache();
        self.drawer.clear_menus();
        let result_rx = self.ui_element_traverse_on_activation(target);

        let mut color_idx = 0;
        autoreleasepool(|_| {
            for (idx, signal) in result_rx.iter().enumerate() {
                match signal {
                    ElementSignal::ElementFound(ele) => {
                        let need_flush = (idx + 1) % Self::HINTBOX_FLUSH_BATCH_SIZE == 0;
                        self.handle_element_found(ele, &mut color_idx, need_flush);
                    }
                    ElementSignal::TraversalFinished(target) => {
                        self.handle_traversal_finished(target, notify_empty);
                    }
                }
            }
        });
        !self.element_cache.cache.is_empty()
    }

    const TEXT_VIS_CHECK_DEPTH: u8 = 2;

    fn hint_visibility_check(&self, idx: usize, system_wide: AXUIElementRef) -> bool {
        let (x_i, y_i) = self.hint_boxes[idx].frame.center();
        let ele_i = unsafe { element_at_point(system_wide, x_i, y_i) };
        let Some(mut ele_i) = ele_i else {
            return false;
        };
        let cached_ele_i = &self.element_cache.cache[idx];
        cached_ele_i.equals_element(&ele_i)
            // HACK: element at the center of a multi-line static text
            // could be something else
            || (cached_ele_i.role() == RoleOfInterest::StaticText
                && cached_ele_i.element().is_some_and(|e| e.same_sub_tree(&ele_i, Self::TEXT_VIS_CHECK_DEPTH)))
            || cached_ele_i.is_ancestor_of(&mut ele_i)
    }

    /// Take hint `idx` as really being on top, or fade it out when something
    /// else covers it. Returns `true` when it was faded, which settles the pair.
    ///
    /// The check by the element at the centre is not reliable for electron apps,
    /// so those are taken on trust.
    fn confirm_or_fade(
        &mut self,
        idx: usize,
        base: AXUIElementRef,
        confirmed: &mut [bool],
    ) -> bool {
        if self.last_app_window_info.is_electron || confirmed[idx] || self.hint_boxes[idx].disabled
        {
            return false;
        }

        if self.hint_visibility_check(idx, base) {
            confirmed[idx] = true;
            return false;
        }

        self.hint_boxes[idx].fade_out(true);
        self.hint_boxes[idx].disabled = true;
        true
    }

    /// Fade out hint boxes whose centre is covered by a different element.
    fn resolve_overlapping(&mut self) {
        let system_wide = AXUIElement::system_wide();
        let base = system_wide.as_concrete_TypeRef();
        let mut confirmed_visible = vec![false; self.hint_boxes.len()];

        for (i, j, i_f) in find_overlaps(&self.hint_boxes, 3.0) {
            if self.confirm_or_fade(i, base, &mut confirmed_visible)
                || self.confirm_or_fade(j, base, &mut confirmed_visible)
            {
                continue;
            }

            if self.hint_boxes[i].disabled || self.hint_boxes[j].disabled {
                continue;
            }

            // NOTE: One contains the other
            if i_f == self.hint_boxes[i].frame || i_f == self.hint_boxes[j].frame {
                continue;
            }

            // NOTE: Both are visible on their own, check the center of the overlap
            let (x, y) = i_f.center();
            let mut target = unsafe { element_at_point(base, x, y) };
            while let Some(el) = target {
                let covered = [(i, j), (j, i)].into_iter().find_map(|(front, back)| {
                    self.element_cache.cache[front]
                        .equals_element(&el)
                        .then_some(back)
                });
                if let Some(idx) = covered {
                    self.hint_boxes[idx].fade_out(false);
                    break;
                }
                target = el.parent().ok();
            }
        }
    }

    fn handle_element_found(
        &mut self,
        ele: ElementOfInterest,
        color_idx: &mut usize,
        need_flush: bool,
    ) {
        // New element added (not a duplicate)
        if let Some(idx) = self.element_cache.add_by_target(ele, &self.target) {
            let eoi = &self.element_cache.cache[idx];

            let screen_frame = self.overlay_frame;
            let frame = eoi.frame.intersect(&screen_frame).unwrap_or(screen_frame);

            let (x, y) = frame.center();
            let color = frame_color(
                &self.config.theme,
                color_idx,
                frame.size(),
                self.config.colored_frame_min_size as f64,
            );

            let label = self.config.hint_keys.label_for_index(idx, None);
            let hb = HintBox::new(idx, label, x, y, eoi.frame, color);

            hb.draw(
                &self.drawer.root,
                &self.config.theme,
                &self.config.theme.hint_font,
                &self.overlay_frame,
            );
            if need_flush {
                CATransaction::flush();
            }

            self.hint_boxes.push(hb);
            // A wider label is applied by `relabel_hints` once traversal ends, so
            // that the resize shares a transaction with the final positions.
            self.hint_width = self.config.hint_keys.digits_for_len(self.hint_boxes.len());
        }
    }

    /// Decide what a finished traversal leaves on screen: laid-out hints, a
    /// fallback element, or a notification.
    fn handle_traversal_finished(&mut self, target: Target, notify_empty: bool) {
        let need_help_msg = target == Target::ChildElement && self.selected.is_none();

        if !self.hint_boxes.is_empty() {
            if self.config.hide_covered_elements
                && matches!(target, Target::Clickable | Target::Text)
            {
                self.resolve_overlapping();
            }
            resolve_collisions(
                &mut self.hint_boxes,
                self.hint_width,
                self.config.theme.hint_margin_size.into(),
                self.config.theme.hint_font.pointSize(),
            );
            // Positions are final now, so relabelling here resizes and repositions
            // in one transaction instead of animating the box twice.
            self.relabel_hints();
            // Update layers to match final positions and labels without clearing (avoid flicker)
            self.finalize_hints();

            if need_help_msg {
                let mut msg = MenuString::from("Press ");
                msg.push_styled("Enter", MenuStyle::Key).push(" to act.");
                self.notify_styled(msg, Level::Trace);
            }
        } else if target == Target::ImageOCR {
            // Fallback to full window OCR if no image or leaf group found
            let AppWindowInfo { window, frame, .. } = &self.last_app_window_info;
            let eoi = ElementOfInterest::new(window.clone(), None, RoleOfInterest::Image, *frame);
            self.handle_element_found(eoi, &mut 0, true);
        } else if target == Target::Scrollable
            && let Some(eoi) = self.selected.as_ref()
        {
            // Fallback to mouse scroll if no scrollbar found
            let (x, y) = eoi.frame.center();
            self.move_mouse_with_trail(x, y);
            self.show_element_menu(RoleOfInterest::ScrollBar);
        } else if notify_empty && target != Target::ChildElement {
            self.clear_drawing();
            self.notify_then_deactivate("No relevant UI elements found.", Level::Warn);
        }
    }

    /// A watched file changed: the temp file means the editor wrote back,
    /// anything else is the config.
    pub(super) fn handle_file_update(&mut self, pb: PathBuf) {
        if pb == self.temp_file {
            if let Ok(new_text) = std::fs::read_to_string(&self.temp_file) {
                self.update_editing_text(new_text);
            }
            return;
        }

        match GlyphlowConfig::load_config(&pb) {
            Ok(mut new_config) => {
                // Clear first so `safe_reload` and the assignment see the
                // global config; `apply_app_override` puts them back.
                self.clear_app_override();
                let need_warning = !self.config.safe_reload(&mut new_config);
                self.config = new_config;
                self.apply_app_override();

                if need_warning {
                    self.notify_then_deactivate(
                        "Restart the app to apply full changes",
                        Level::Warn,
                    );
                } else {
                    self.notify_then_deactivate("Configuration reloaded", Level::Info);
                }
            }
            Err(msg) => {
                self.notify_then_deactivate(&msg, Level::Error);
            }
        };
    }
}
