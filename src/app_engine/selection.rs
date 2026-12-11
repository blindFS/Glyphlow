use super::AppEngine;
use crate::{
    FilterMode,
    ax_element::ElementOfInterest,
    config::RoleOfInterest,
    util::{Frame, select_text_range},
};

#[derive(Clone, Copy, Default)]
pub(super) enum MultiSelection {
    #[default]
    Off,
    WaitingForFirst,
    Anchored(usize),
}

impl MultiSelection {
    pub(super) fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub(super) fn anchor(self) -> Option<usize> {
        match self {
            Self::Anchored(idx) => Some(idx),
            _ => None,
        }
    }
}

impl AppEngine {
    /// The first pick anchors a range. A single pick or a second end opens the menu.
    pub(super) fn take_text_hint(&mut self, mode: FilterMode, idx: usize) {
        if matches!(self.multi_selection, MultiSelection::WaitingForFirst) {
            self.multi_selection = MultiSelection::Anchored(idx);
            self.hint_prefix.clear();
            self.search_prefix.clear();
            self.redraw_selection_anchor();
            return;
        }

        let anchor = self.multi_selection.anchor();
        let picked = match mode {
            FilterMode::Generic => self.element_selection(anchor, idx),
            FilterMode::OCR => self
                .ocr_cache
                .as_deref()
                .and_then(|results| ocr_selection(results, anchor, idx)),
            FilterMode::WordPicking => self.word_selection(anchor.unwrap_or(idx), idx),
        };
        let Some(picked) = picked else {
            return;
        };

        let role = if mode == FilterMode::WordPicking {
            RoleOfInterest::PseudoText
        } else {
            picked.role()
        };
        self.clear_cache();
        if mode == FilterMode::WordPicking && !picked.splits_in_place() {
            self.selected = Some(picked);
        } else {
            self.select(picked);
        }
        self.show_element_menu(role);
    }

    fn element_selection(&self, anchor: Option<usize>, idx: usize) -> Option<ElementOfInterest> {
        let end = self.element_cache.cache.get(idx)?;
        let Some(first) = anchor else {
            end.context.as_ref()?;
            return Some(end.clone());
        };

        let role = end.role();
        let same_role = self.element_cache.cache.get(first)?.role() == role;
        let (text, frame) =
            self.element_cache
                .select_range(first, idx, same_role.then_some(&role))?;
        Some(ElementOfInterest::pseudo(Some(text), frame))
    }

    fn word_selection(&self, first: usize, last: usize) -> Option<ElementOfInterest> {
        let picker = self.word_picker.as_ref()?;
        let (text, offset, frame) = picker.select_range(first, last)?;
        let mut picked = self.selected.clone()?;
        picked.set_text_piece(text.into(), offset, picker.in_place);
        if let Some(frame) = frame {
            picked.frame = frame;
        }
        Some(picked)
    }

    pub(super) fn cancel_selection_anchor(&mut self) -> bool {
        if self.multi_selection.anchor().is_none() {
            return false;
        }
        self.multi_selection = MultiSelection::WaitingForFirst;
        self.redraw_selection_anchor();
        true
    }

    pub(super) fn toggle_multi_selection(&mut self) {
        if self.multi_selection.is_enabled() {
            let had_anchor = self.multi_selection.anchor().is_some();
            self.multi_selection = MultiSelection::Off;
            if had_anchor {
                self.redraw_selection_anchor();
            }
        } else {
            self.multi_selection = MultiSelection::WaitingForFirst;
        }
    }

    fn redraw_selection_anchor(&mut self) {
        let frame = self.multi_selection.anchor().and_then(|idx| {
            self.hint_boxes
                .iter()
                .find(|hint| hint.idx == idx)
                .map(|hint| &hint.frame)
        });
        self.drawer.show_selection_anchor(frame);
        self.redraw_filtered_hints();
    }
}

fn ocr_selection(
    results: &[(String, Frame)],
    anchor: Option<usize>,
    idx: usize,
) -> Option<ElementOfInterest> {
    let (text, frame) = if let Some(first) = anchor {
        let choices: Vec<_> = results
            .iter()
            .map(|(text, frame)| (text.as_str(), *frame, true))
            .collect();
        select_text_range(&choices, first, idx)?
    } else {
        results.get(idx)?.clone()
    };
    Some(ElementOfInterest::pseudo(Some(text), frame))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_selects_a_single_result_or_the_range_between_results() {
        let first = Frame::new(0.0, 0.0, 40.0, 20.0);
        let last = Frame::new(50.0, 0.0, 90.0, 20.0);
        let results = [("alpha".to_owned(), first), ("beta".to_owned(), last)];

        let single = ocr_selection(&results, None, 0).unwrap();
        assert_eq!(single.context.as_deref(), Some("alpha"));
        assert_eq!(single.frame, first);

        let range = ocr_selection(&results, Some(1), 0).unwrap();
        assert_eq!(range.context.as_deref(), Some("alpha beta"));
        assert_eq!(range.frame, first.union(&last));
        assert!(ocr_selection(&results, None, 2).is_none());
    }
}
