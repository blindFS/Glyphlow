use super::{AppEngine, menu::MenuRow};
use crate::{
    MenuScope, Mode,
    ax_element::ElementOfInterest,
    config::BACKSPACE_CHAR,
    user_interface::{MenuString, MenuStyle, hint_boxes_from_frames},
    util::search_regex,
};
use objc2::{rc::Retained, rc::autoreleasepool};
use objc2_app_kit::NSFont;
use std::borrow::Cow;

const MAX_TEXT_DISPLAY_LEN: usize = 30;

pub(super) enum VisibleHints {
    None,
    One(usize),
    Many,
}

impl VisibleHints {
    pub(super) fn unique(self) -> Option<usize> {
        match self {
            Self::One(idx) => Some(idx),
            Self::None | Self::Many => None,
        }
    }
}

/// The selection as one line of at most [`MAX_TEXT_DISPLAY_LEN`] characters plus an
/// ellipsis.
fn preview_line(text: &str) -> Cow<'_, str> {
    if let Some((cut, _)) = text.char_indices().nth(MAX_TEXT_DISPLAY_LEN) {
        Cow::Owned(format!("{}...", &text[..cut]))
    } else {
        Cow::Borrowed(text)
    }
}

/// The message for a key sequence that reaches no item: it says so, then offers
/// the way out.
pub(super) fn wrong_key_menu_string() -> MenuString {
    let mut msg = MenuString::styled("Wrong key sequence", MenuStyle::Header);
    msg.push("\nPress ")
        .push_styled(BACKSPACE_CHAR.encode_utf8(&mut [0; 4]), MenuStyle::Key)
        .push(" to go back");
    msg
}

impl AppEngine {
    pub(super) fn clear_drawing(&mut self) {
        self.clear_grid();
        self.drawer.clear();
    }

    /// Remove the hint layers. Only safe on deactivation or when a single match
    /// remains — both end hint filtering.
    pub(super) fn clear_hints(&mut self) {
        self.hint_boxes.drain(..).for_each(|hb| hb.free());
    }

    /// Draw the selection outline: the picked element, or the focused window
    /// when nothing is picked.
    pub(super) fn draw_selection_frame(&self) {
        let frame = self
            .selected
            .as_ref()
            .map_or(self.front_window.frame, |eoi| eoi.frame);
        self.drawer.draw_frame(&frame);
    }

    pub(super) fn select(&mut self, eoi: ElementOfInterest) {
        self.selected = Some(eoi);
        self.draw_selection_frame();
    }

    /// The hint font: the configured one, or a smaller one when an in-place
    /// word picker has to fit its labels inside short words.
    fn hint_font(&self) -> Retained<NSFont> {
        let theme = &self.config.theme;
        let Some(size) = self
            .word_picker
            .as_ref()
            .and_then(|wp| wp.hint_font_size(theme))
        else {
            return theme.hint_font.clone();
        };
        NSFont::fontWithName_size(&theme.hint_font.fontName(), size)
            .expect("Failed to resize the hint font.")
    }

    pub(super) fn draw_hints(&self) {
        let font = self.hint_font();
        autoreleasepool(|_| {
            for hb in &self.hint_boxes {
                hb.draw(
                    &self.drawer.root,
                    &self.config.theme,
                    &font,
                    &self.overlay_frame,
                );
            }
        })
    }

    /// Settle every label once the final hint count is known.
    ///
    /// Must run *after* collision resolution: `HintBox::set_label` re-lays the
    /// box out, so relabelling earlier would move the layer twice and restart
    /// its animation.
    pub(super) fn relabel_hints(&mut self) {
        let font = self.hint_font();
        for (i, hb) in self.hint_boxes.iter_mut().enumerate() {
            let label = self
                .config
                .hint_keys
                .label_for_index(i, Some(self.hint_width));
            if label != hb.label {
                hb.set_label(label, &self.overlay_frame, &self.config.theme, &font);
            }
        }
    }

    /// Push the final positions and labels to the layers without clearing, so
    /// nothing flickers.
    pub(super) fn finalize_hints(&self) {
        let font = self.hint_font();
        self.hint_boxes.iter().for_each(|hb| {
            hb.refresh(0, &self.overlay_frame, &self.config.theme, &font);
        });
    }

    /// Show or hide the hint boxes and report whether a unique hint remains.
    pub(super) fn update_hints(&mut self) -> VisibleHints {
        if self.hint_boxes.is_empty() {
            return VisibleHints::None;
        }
        let font = self.hint_font();
        let in_place = self.word_picking_in_place();
        let prefix_len = self.hint_prefix.len();
        let anchor = self.multi_selection.anchor();
        let search_pattern = search_regex(&self.search_prefix);

        autoreleasepool(|_| {
            let mut visible_hints = VisibleHints::None;
            for hb in &mut self.hint_boxes {
                let search_target = if in_place {
                    self.word_picker
                        .as_ref()
                        .and_then(|wp| wp.search_target(hb.idx))
                } else {
                    self.search_targets.get(hb.idx).map(String::as_str)
                };
                let matches_search_prefix = search_pattern
                    .as_ref()
                    .is_none_or(|p| search_target.is_some_and(|h| p.is_match(h)));
                let visible = !hb.disabled
                    && hb.label.starts_with(&self.hint_prefix)
                    && matches_search_prefix
                    && anchor != Some(hb.idx);

                hb.set_visible(visible);

                if visible {
                    hb.refresh(prefix_len, &self.overlay_frame, &self.config.theme, &font);
                    visible_hints = match visible_hints {
                        VisibleHints::None => VisibleHints::One(hb.idx),
                        VisibleHints::One(_) | VisibleHints::Many => VisibleHints::Many,
                    };
                }
            }

            if !self.is_searching && matches!(visible_hints, VisibleHints::None) {
                let mut msg = MenuString::styled("Nothing matches, press ", MenuStyle::Header);
                msg.push_styled(BACKSPACE_CHAR.encode_utf8(&mut [0; 4]), MenuStyle::Key)
                    .push_styled(" to go back", MenuStyle::Header);
                self.notify_styled(msg, log::Level::Warn);
            }
            visible_hints
        })
    }

    /// The menu for `scope` around `prefix`, laid out from the rows it reaches.
    ///
    /// `None` when it reaches no row at all, which is the caller's cue that the
    /// key reached nothing.
    fn menu_string(
        &self,
        scope: MenuScope,
        prefix: &str,
        rows: &[MenuRow<'_>],
    ) -> Option<MenuString> {
        let key_width = rows.iter().map(|row| row.key.chars().count()).max()?;

        let mut msg = MenuString::styled(scope.header(), MenuStyle::Header);
        if scope == MenuScope::Text
            && let Some(text) = self.selected.as_ref().and_then(|eoi| eoi.context.as_ref())
        {
            msg.push("\n\n")
                .push_styled(&preview_line(text), MenuStyle::Text)
                .push("\n");
        }

        let prefix_len = prefix.chars().count();
        let mut claimed: Vec<&str> = Vec::new();
        for row in rows {
            if claimed.contains(&row.key) {
                log::debug!("Menu key `{}` of `{}` is shadowed", row.key, row.display);
            } else {
                claimed.push(row.key);
                msg.push_key_map_entry(row.key, row.display, prefix_len, key_width);
            }
        }
        Some(msg)
    }

    pub(super) fn draw_menu(&self, msg: &MenuString) {
        self.drawer.draw_menu(msg, &self.config.theme);
    }

    /// Whether the menu layer is currently hidden.
    pub fn menu_hidden(&self) -> bool {
        self.drawer.menu_hidden()
    }

    /// Draw `scope`'s menu around `prefix` and make it the current mode.
    pub(super) fn show_menu(&self, scope: MenuScope, prefix: &str) {
        self.set_mode(Mode::Menu(scope));
        let rows: Vec<_> = self.menu_rows(scope, prefix).collect();
        self.draw_menu_rows(scope, prefix, &rows);
    }

    pub(super) fn draw_menu_rows(&self, scope: MenuScope, prefix: &str, rows: &[MenuRow<'_>]) {
        match self.menu_string(scope, prefix, rows) {
            Some(msg) if self.menu_visible(scope) => self.draw_menu(&msg),
            Some(_) => self.drawer.hide_menu(),
            None => self.draw_menu(&wrong_key_menu_string()),
        }
    }

    /// Draw the dashboard, refreshing the focused window first: the workflows it
    /// offers are filtered by app, and its frame is drawn under the menu.
    pub(super) fn draw_dashboard(&mut self) {
        if self.selected.is_none() && self.refresh_front_window() {
            self.draw_selection_frame();
        }
        self.show_menu(MenuScope::Dashboard, "");
    }

    /// Whether the split words can be drawn in place over the source text.
    pub(super) fn word_picking_in_place(&self) -> bool {
        self.word_picker.as_ref().is_some_and(|wp| wp.in_place())
    }

    /// Turn the words of an in-place word picker into hint boxes, once.
    ///
    /// The source element placed every word, so no menu is needed: the hints sit
    /// on the words themselves and are filtered exactly like element hints.
    pub(super) fn start_word_hints(&mut self) {
        let Some(wp) = self.word_picker.as_ref() else {
            return;
        };
        let font_size = wp.hint_font_size(&self.config.theme);
        let (digits, hint_boxes) = hint_boxes_from_frames(
            wp.frames(),
            &self.overlay_frame,
            &self.config.theme,
            font_size,
            &self.config.hint_keys,
            self.config.colored_frame_min_size as f64,
        );
        self.hint_width = digits;
        self.hint_boxes = hint_boxes;
        self.draw_hints();
    }

    pub(super) fn draw_word_picker(&mut self) {
        if self.word_picking_in_place() {
            self.update_hints();
            return;
        }

        let Some(word_picker) = self.word_picker.as_mut() else {
            return;
        };

        word_picker.update_text_layer(
            &self.config.theme,
            &self.drawer,
            self.multi_selection.anchor(),
            &self.hint_prefix,
            &self.search_prefix,
        );
    }

    pub(super) fn redraw_filtered_hints(&mut self) {
        if self.word_picker.is_some() {
            self.draw_word_picker();
        } else {
            self.update_hints();
        }
    }
}
