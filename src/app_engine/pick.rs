use super::AppEngine;
use crate::{
    action::{OCRResult, WordPicker},
    ax_element::ElementCache,
    config::RoleOfInterest,
    util::{Frame, select_text_range},
};

/// The two ends of a text selection, picked from the hints on screen.
#[derive(Debug, Default)]
pub(crate) struct MultiSelection {
    pub(crate) is_on: bool,
    /// The hint picked first. Its frame stands in for it while the second end is
    /// being chosen, because a picked hint hides itself.
    pub(crate) first: Option<usize>,
    /// The kind of element the first end settled on, which both ends have to
    /// share. Element hints are the only ones that set it.
    pub(crate) role: Option<RoleOfInterest>,
}

impl MultiSelection {
    pub(crate) fn toggle(&mut self) {
        self.is_on = !self.is_on;
        self.clear_end();
    }

    pub(crate) fn reset(&mut self) {
        self.is_on = false;
        self.clear_end();
    }

    /// Forget the picked end and the kind it settled on, leaving the mode alone.
    pub(crate) fn clear_end(&mut self) {
        self.first = None;
        self.role = None;
    }
}

/// The text a pick takes, and what is needed to hand it on.
pub(crate) enum Piece {
    /// Text that exists only on screen: committed as a frame-only element.
    Framed { text: String, frame: Frame },
    /// A slice of the text already selected. It stays a slice, so a later split
    /// of it still knows where its words are.
    Slice {
        text: String,
        offset: usize,
        in_place: bool,
        /// `None` when the words were never placed on screen, which is also why
        /// there is nothing to mark.
        frame: Option<Frame>,
    },
}

impl Piece {
    /// The frame the piece covers, when it was placed on screen.
    fn frame(&self) -> Option<Frame> {
        match self {
            Piece::Framed { frame, .. } => Some(*frame),
            Piece::Slice { frame, .. } => *frame,
        }
    }
}

/// Where the hints on screen come from, which decides how a pick is read.
enum Source<'a> {
    Words(&'a WordPicker),
    Ocr(&'a OCRResult),
    Elements {
        cache: &'a ElementCache,
        /// The kind the first end settled on, which both ends have to share.
        anchored: Option<&'a RoleOfInterest>,
    },
}

impl Source<'_> {
    /// The piece between the hints at `one` and `other`, which may be the same
    /// hint.
    fn piece(&self, one: usize, other: usize) -> Option<Piece> {
        match self {
            Source::Words(wp) => {
                let (text, offset) = wp.select_range(one, other)?;
                Some(Piece::Slice {
                    text: text.into(),
                    offset,
                    in_place: wp.in_place,
                    frame: wp.range_frame(one, other),
                })
            }
            Source::Ocr(res) => {
                let choices = res
                    .iter()
                    .map(|(text, rect)| (text.as_str(), Frame::from_cgrect(rect), true))
                    .collect::<Vec<_>>();
                let (text, frame) = select_text_range(&choices, one, other)?;
                Some(Piece::Framed { text, frame })
            }
            Source::Elements { cache, anchored } => {
                // Both ends stay the same kind: filter by the anchored role only
                // when the other end is that kind too.
                let role = anchored.filter(|role| {
                    cache
                        .cache
                        .get(other)
                        .is_some_and(|eoi| eoi.role() == **role)
                });
                let (text, frame) = cache.select_range(one, other, role)?;
                Some(Piece::Framed { text, frame })
            }
        }
    }

    /// What the first end marks, and the kind it settles on. A word picked from
    /// the menu was never placed, so it has no frame and is marked by its dimmed
    /// label instead.
    fn end(&self, idx: usize) -> (Option<Frame>, Option<RoleOfInterest>) {
        match self {
            Source::Words(wp) => (wp.frame(idx), None),
            Source::Ocr(res) => (res.get(idx).map(|(_, rect)| Frame::from_cgrect(rect)), None),
            Source::Elements { cache, .. } => match cache.cache.get(idx) {
                Some(eoi) => (Some(eoi.frame), Some(eoi.role())),
                None => (None, None),
            },
        }
    }
}

impl AppEngine {
    /// The hints on screen, whichever mode put them there.
    fn source(&self) -> Source<'_> {
        if let Some(wp) = self.word_picker.as_ref() {
            Source::Words(wp)
        } else if let Some(res) = self.ocr_cache.as_ref() {
            Source::Ocr(res)
        } else {
            Source::Elements {
                cache: &self.element_cache,
                anchored: self.multi_selection.role.as_ref(),
            }
        }
    }

    /// Take the hint at `idx`: as one end of a multi-selection when one is on,
    /// or as the text to act on.
    pub(super) fn take_hint(&mut self, idx: usize) {
        if self.multi_selection.is_on {
            self.pick_end(idx);
        } else if let Some(piece) = self.source().piece(idx, idx) {
            self.commit_piece(piece);
        }
    }

    /// Take the hint at `idx` as one end of the selection. The first end anchors
    /// and keeps its hints up; the second commits the range between the two.
    pub(super) fn pick_end(&mut self, idx: usize) {
        let Some(first) = self.multi_selection.first else {
            let (frame, role) = self.source().end(idx);
            self.multi_selection.first = Some(idx);
            self.multi_selection.role = role;
            if let Some(frame) = frame {
                self.mark_piece(&frame);
            }
            self.hint_prefix.clear();
            self.search_prefix.clear();
            self.redraw_hints();
            return;
        };

        let Some(piece) = self.source().piece(first, idx) else {
            return;
        };
        if let Some(frame) = piece.frame() {
            self.mark_piece(&frame);
        }
        self.commit_piece(piece);
    }

    /// Keep the picked text and offer the menu for it.
    fn commit_piece(&mut self, piece: Piece) {
        self.clear_hints();
        self.hint_boxes.clear();
        self.hint_prefix.clear();
        self.search_prefix.clear();
        match piece {
            Piece::Framed { text, frame } => self.commit_range(text, frame),
            Piece::Slice {
                text,
                offset,
                in_place,
                ..
            } => self.update_selected_text_at_and_show_menu(text, offset, in_place),
        }
        // Whatever picker produced the piece has done its job.
        self.word_picker = None;
    }

    /// Put the hints back up, whichever mode is showing them.
    pub(super) fn redraw_hints(&mut self) {
        if self.word_picker.is_some() {
            self.draw_word_picker();
        } else {
            self.update_hints();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};

    fn rect(x1: f64, y1: f64, x2: f64, y2: f64) -> CGRect {
        CGRect::new(CGPoint { x: x1, y: y1 }, CGSize::new(x2 - x1, y2 - y1))
    }

    /// One hint is one rect; two on a line are the span between them.
    #[test]
    fn ocr_pieces_are_the_rects_and_their_span() {
        let res: OCRResult = vec![
            ("alpha".into(), rect(0.0, 0.0, 40.0, 20.0)),
            ("beta".into(), rect(50.0, 0.0, 90.0, 20.0)),
        ];
        let source = Source::Ocr(&res);

        assert_eq!(
            source.piece(0, 0).map(|piece| piece.frame()),
            Some(Some(Frame::new(0.0, 0.0, 40.0, 20.0)))
        );
        assert_eq!(
            source.piece(0, 1).map(|piece| piece.frame()),
            Some(Some(Frame::new(0.0, 0.0, 90.0, 20.0)))
        );
        assert_eq!(
            source.end(0),
            (Some(Frame::new(0.0, 0.0, 40.0, 20.0)), None)
        );
        assert!(source.piece(2, 2).is_none());
    }
}
