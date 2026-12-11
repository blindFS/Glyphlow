use super::{
    AppEngine,
    selection::{Anchor, Origin, Pick, Piece},
};
use crate::{
    action::{OCRResult, WordPicker},
    ax_element::ElementCache,
    config::RoleOfInterest,
    util::{Frame, select_text_range},
};

/// The pieces the hints on screen can pick, whichever mode put them there.
enum Pieces<'a> {
    Words(&'a WordPicker),
    Ocr(&'a OCRResult),
    Elements {
        cache: &'a ElementCache,
        /// The kind the first end settled on, which both ends have to share.
        anchored: Option<&'a RoleOfInterest>,
    },
}

impl Pieces<'_> {
    /// What the first end marks: its frame, and the kind it settles on.
    fn anchor(&self, idx: usize) -> Option<Anchor> {
        match self {
            Pieces::Words(wp) => Some(Anchor {
                frame: wp.frame(idx),
                role: None,
            }),
            Pieces::Ocr(res) => res.get(idx).map(|(_, rect)| Anchor {
                frame: Some(Frame::from_cgrect(rect)),
                role: None,
            }),
            Pieces::Elements { cache, .. } => cache.cache.get(idx).map(|eoi| Anchor {
                frame: Some(eoi.frame),
                role: Some(eoi.role()),
            }),
        }
    }

    /// The piece a single pick takes. Element hints open a menu instead, so they
    /// never take one.
    fn piece(&self, idx: usize) -> Option<Piece> {
        match self {
            Pieces::Words(wp) => word_piece(wp, idx, idx),
            Pieces::Ocr(res) => {
                let (text, rect) = res.get(idx)?;
                Some(Piece::framed(text.clone(), Frame::from_cgrect(rect)))
            }
            Pieces::Elements { .. } => None,
        }
    }

    /// The piece spanning both ends, in either order.
    fn range(&self, one: usize, other: usize) -> Option<Piece> {
        match self {
            Pieces::Words(wp) => word_piece(wp, one, other),
            Pieces::Ocr(res) => {
                let choices: Vec<(&str, Frame, bool)> = res
                    .iter()
                    .map(|(text, rect)| (text.as_str(), Frame::from_cgrect(rect), true))
                    .collect();
                let (text, frame) = select_text_range(&choices, one, other)?;
                Some(Piece::framed(text, frame))
            }
            Pieces::Elements { cache, anchored } => {
                // Both ends stay the same kind: filter by the anchored role only
                // when the other end is that kind too.
                let role = anchored.filter(|role| {
                    cache
                        .cache
                        .get(other)
                        .is_some_and(|eoi| eoi.role() == **role)
                });
                let (text, frame) = cache.select_range(one, other, role)?;
                Some(Piece::framed(text, frame))
            }
        }
    }
}

/// The words from `one` to `other` of `wp`, which may be the same word.
fn word_piece(wp: &WordPicker, one: usize, other: usize) -> Option<Piece> {
    let (text, offset) = wp.select_range(one, other)?;
    Some(Piece {
        text: text.into(),
        frame: wp.range_frame(one, other),
        origin: Origin::Slice {
            offset,
            in_place: wp.in_place,
        },
    })
}

impl AppEngine {
    /// The pieces the hints on screen can pick right now.
    fn pieces(&self) -> Pieces<'_> {
        if let Some(wp) = self.word_picker.as_ref() {
            Pieces::Words(wp)
        } else if let Some(res) = self.ocr_cache.as_ref() {
            Pieces::Ocr(res)
        } else {
            Pieces::Elements {
                cache: &self.element_cache,
                anchored: self.multi_selection.role.as_ref(),
            }
        }
    }

    /// Take the hint at `idx` as one end of the selection: the first end anchors
    /// and keeps its hints up, the second commits the range between the ends.
    pub(super) fn pick_piece(&mut self, idx: usize) {
        match self.multi_selection.pick(idx) {
            Pick::Anchor => {
                let Some(anchor) = self.pieces().anchor(idx) else {
                    return;
                };
                self.multi_selection.role = anchor.role;
                if let Some(frame) = anchor.frame {
                    self.mark_piece(&frame);
                }
                self.hint_prefix.clear();
                self.search_prefix.clear();
                self.redraw_hints();
            }
            Pick::Range(one, other) => {
                let Some(piece) = self.pieces().range(one, other) else {
                    return;
                };
                if let Some(frame) = piece.frame {
                    self.mark_piece(&frame);
                }
                self.commit_piece(piece);
            }
        }
    }

    /// Whatever is showing the pieces right now.
    pub(super) fn redraw_hints(&mut self) {
        if self.word_picker.is_some() {
            self.draw_word_picker();
        } else {
            self.update_hints();
        }
    }

    /// The piece a single pick takes, if the hints up can take one.
    pub(super) fn piece(&self, idx: usize) -> Option<Piece> {
        self.pieces().piece(idx)
    }

    /// Keep the picked text and offer the menu for it.
    pub(super) fn commit_piece(&mut self, piece: Piece) {
        self.clear_hints();
        self.hint_boxes.clear();
        self.hint_prefix.clear();
        self.search_prefix.clear();
        match piece.origin {
            Origin::Frame => {
                let frame = piece
                    .frame
                    .expect("Internal Error: a framed piece has its frame.");
                self.commit_range(piece.text, frame)
            }
            Origin::Slice { offset, in_place } => {
                self.update_selected_text_at_and_show_menu(piece.text, offset, in_place)
            }
        }
        // Whatever picker produced the piece has done its job.
        self.word_picker = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_engine::selection::MultiSelectionState;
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
        let pieces = Pieces::Ocr(&res);

        assert_eq!(
            pieces.piece(0).map(|piece| piece.text),
            Some("alpha".into())
        );
        assert_eq!(
            pieces.range(0, 1).map(|piece| (piece.text, piece.frame)),
            Some(("alpha beta".into(), Some(Frame::new(0.0, 0.0, 90.0, 20.0))))
        );
        assert!(pieces.piece(2).is_none());
    }

    /// The first pick anchors, and the next one closes the range on it.
    #[test]
    fn picks_anchor_then_range() {
        let mut state = MultiSelectionState {
            is_on: true,
            ..Default::default()
        };

        assert!(matches!(state.pick(3), Pick::Anchor));
        assert!(matches!(state.pick(7), Pick::Range(3, 7)));
    }
}
