use super::Target;
use super::attribute::{ElementBasicAttributes, GetAttribute};
use crate::config::{GlyphlowConfig, RoleOfInterest};
use crate::util::{Frame, lower_ascii, select_text_range};
use accessibility::{AXUIElement, AXUIElementAttributes};
use accessibility_sys::{
    kAXButtonRole, kAXCheckBoxRole, kAXComboBoxRole, kAXImageRole, kAXMenuItemRole,
    kAXPopUpButtonRole, kAXScrollBarRole, kAXStaticTextRole, kAXTextAreaRole, kAXTextFieldRole,
};
use std::collections::HashMap;

/// An [`AXUIElement`] that may cross threads.
///
/// The wrapper is not `Send`, but the accessibility API accepts calls from any
/// thread, so elements are handed to traversal threads wrapped in this.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadSafeElement(pub AXUIElement);
unsafe impl Send for ThreadSafeElement {}

#[derive(Clone, Debug, PartialEq)]
pub enum ElementKind {
    Standard {
        element: ThreadSafeElement,
        role: RoleOfInterest,
    },
    /// A slice of an element's text, picked from a split.
    TextPiece {
        element: Option<ThreadSafeElement>,
        role: RoleOfInterest,
        /// Where the piece starts in the element's text, in UTF-16 units — the
        /// coordinates `AXBoundsForRange` uses.
        context_offset: usize,
        /// Whether this text still comes from the element's value.
        source_backed: bool,
        /// Whether this piece was picked in place, so a later split of it may be
        /// placed on screen again.
        in_place: bool,
    },
    /// No accessibility element behind it — clipboard text or an OCR result. It
    /// can be drawn and picked, but never pressed.
    Pseudo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementOfInterest {
    pub kind: ElementKind,
    pub context: Option<String>,
    pub frame: Frame,
}

impl ElementOfInterest {
    pub fn new(
        element: AXUIElement,
        context: Option<String>,
        role: RoleOfInterest,
        frame: Frame,
    ) -> Self {
        Self {
            kind: ElementKind::Standard {
                element: ThreadSafeElement(element),
                role,
            },
            context,
            frame,
        }
    }

    pub fn pseudo(context: Option<String>, frame: Frame) -> Self {
        Self {
            kind: ElementKind::Pseudo,
            context,
            frame,
        }
    }

    /// Replace the selection with `text`, a slice that starts `offset` UTF-16
    /// units into the source element's text. `in_place` records whether the pick
    /// was drawn on screen, which decides whether a later split may be too.
    pub fn set_text_piece(&mut self, text: String, offset: usize, in_place: bool) {
        self.set_text_context(text, offset, in_place, self.is_source_text());
    }

    pub(crate) fn set_detached_text(&mut self, text: String) {
        self.set_text_context(text, 0, false, false);
    }

    fn set_text_context(
        &mut self,
        text: String,
        offset: usize,
        in_place: bool,
        source_backed: bool,
    ) {
        let (element, role) = match &self.kind {
            ElementKind::Standard { element, role } => (Some(element.clone()), *role),
            ElementKind::TextPiece { element, role, .. } => (element.clone(), *role),
            ElementKind::Pseudo => (None, RoleOfInterest::PseudoText),
        };
        self.kind = ElementKind::TextPiece {
            element,
            role,
            context_offset: offset,
            source_backed,
            in_place,
        };
        self.context = Some(text);
    }

    pub(crate) fn is_source_text(&self) -> bool {
        match &self.kind {
            ElementKind::Standard { .. } => true,
            ElementKind::TextPiece { source_backed, .. } => *source_backed,
            ElementKind::Pseudo => false,
        }
    }

    /// Where this selection's text starts in its source element's text, in
    /// UTF-16 units. Zero unless the selection is a piece of that text.
    pub fn context_offset(&self) -> usize {
        match &self.kind {
            ElementKind::TextPiece { context_offset, .. } => *context_offset,
            _ => 0,
        }
    }

    /// Whether a split of this selection may place its words on screen. Text
    /// picked from the menu has no reliable place in its element, so it is split
    /// in the menu again.
    pub fn splits_in_place(&self) -> bool {
        match &self.kind {
            ElementKind::Standard { .. } => true,
            ElementKind::TextPiece { in_place, .. } => *in_place,
            ElementKind::Pseudo => false,
        }
    }

    pub fn role(&self) -> RoleOfInterest {
        match &self.kind {
            ElementKind::Standard { role, .. } | ElementKind::TextPiece { role, .. } => *role,
            ElementKind::Pseudo => RoleOfInterest::PseudoText,
        }
    }

    pub fn element(&self) -> Option<&AXUIElement> {
        match &self.kind {
            ElementKind::Standard { element, .. } => Some(&element.0),
            ElementKind::TextPiece { element, .. } => element.as_ref().map(|e| &e.0),
            ElementKind::Pseudo => None,
        }
    }

    pub fn equals_element(&self, other: &AXUIElement) -> bool {
        self.element().is_some_and(|this| this == other)
    }

    /// Whether this element is an ancestor of `other`.
    ///
    /// `other` is walked upwards **in place**, so on return it holds whichever
    /// ancestor was reached last rather than the element that was passed in.
    pub fn is_ancestor_of(&self, other: &mut AXUIElement) -> bool {
        let Some(this) = self.element() else {
            return false;
        };

        let zero_frame = Frame::default();

        loop {
            if let Ok(parent) = other.parent() {
                *other = parent;
                if other == this {
                    return true;
                }
                if other.get_frame(zero_frame).contains(&self.frame) {
                    return false;
                }
            } else {
                return false;
            }
        }
    }

    pub fn ascii_search_target(&self) -> String {
        self.context
            .as_ref()
            .map(|t| lower_ascii(t))
            .or_else(|| self.element().map(|e| lower_ascii(&e.search_target())))
            .unwrap_or_default()
    }
}
/// Elements collected during one traversal.
///
/// De-duplication is by frame centre: DOM-based apps expose several nodes for
/// one visual element, all reporting the same centre, and the later one replaces
/// the earlier.
#[derive(Default)]
pub struct ElementCache {
    pub cache: Vec<ElementOfInterest>,
    seen_center: HashMap<(u64, u64), usize>,
    element_min_width: f64,
    element_min_height: f64,
    image_min_size: f64,
}

impl ElementCache {
    pub fn new(min_width: f64, min_height: f64, image_min_size: f64) -> Self {
        ElementCache {
            cache: vec![],
            seen_center: HashMap::new(),
            element_min_width: min_width,
            element_min_height: min_height,
            image_min_size,
        }
    }

    pub fn reload_config(&mut self, new_config: &GlyphlowConfig) {
        self.element_min_width = new_config.element_min_width as f64;
        self.element_min_height = new_config.element_min_height as f64;
        self.image_min_size = new_config.image_min_size as f64;
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.seen_center.clear();
    }

    pub fn add_by_target(&mut self, ele: ElementOfInterest, target: &Target) -> Option<usize> {
        let idx = self.cache.len();
        if *target == Target::ChildElement {
            self.force_add(ele);
            Some(idx)
        } else {
            self.add(ele)
        }
    }

    fn force_add(&mut self, eoi: ElementOfInterest) {
        let ElementOfInterest { frame, .. } = &eoi;
        let (x, y) = frame.center();
        // f64 to u64 for hashing
        let center = (x.to_bits(), y.to_bits());

        self.seen_center.insert(center, self.cache.len());
        self.cache.push(eoi);
    }

    fn add(&mut self, eoi: ElementOfInterest) -> Option<usize> {
        let ElementOfInterest {
            kind: ElementKind::Standard { element, role },
            context,
            frame,
        } = &eoi
        else {
            return None;
        };

        // NOTE: Use parent frames for scroll bars,
        // replaces the existing AXScrollArea in later center point check
        let frame = if *role == RoleOfInterest::ScrollBar
            && let Some(parent_frame) = element
                .0
                .parent()
                .ok()
                .and_then(|p| ElementBasicAttributes::from(&p))
                .and_then(|p_fp| p_fp.frame)
        {
            parent_frame
        } else {
            *frame
        };

        let (w, h) = frame.size();
        match role {
            // NOTE: some roles to keep
            RoleOfInterest::Generic | RoleOfInterest::ScrollBar | RoleOfInterest::CheckBox => {}
            // HACK: some menu items (like Apple Intelligence writing tools)
            // may have zero sized shadows, skip them to keep the workflow going
            RoleOfInterest::CustomTarget if w != 0.0 && h != 0.0 => {}
            RoleOfInterest::Image if w.min(h) < self.image_min_size => {
                return None;
            }
            // Keep large enough images
            RoleOfInterest::Image => (),
            // Keep large enough text fields even if the text can be empty
            RoleOfInterest::TextField
                if (w < self.element_min_width || h < self.element_min_height) =>
            {
                return None;
            }
            RoleOfInterest::TextField => (),
            // Check text before size, keep small texts
            _ if context.is_some()
                // Skip elements with empty/nonsense text
                && context.as_ref().is_some_and(|ctx| {
                    ctx.is_empty()
                        || ctx
                            .chars()
                            .all(|c| c.is_ascii_punctuation() || c.is_whitespace())
                }) =>
            {
                return None;
            }
            _ if (w < self.element_min_width || h < self.element_min_height) => {
                return None;
            }
            _ => (),
        }

        let (x, y) = frame.center();
        // f64 to u64 for hashing
        let center = (x.to_bits(), y.to_bits());

        // NOTE: de-duplication for DOM elements
        if let Some(idx) = self.seen_center.get(&center) {
            self.cache[*idx] = eoi;
            None
        } else {
            self.seen_center.insert(center, self.cache.len());
            let mut eoi = eoi;
            eoi.frame = frame;
            self.cache.push(eoi);
            Some(self.cache.len() - 1)
        }
    }

    pub fn select_range(
        &self,
        idx1: usize,
        idx2: usize,
        ref_role: Option<&RoleOfInterest>,
    ) -> Option<(String, Frame)> {
        let choices: Vec<(&str, Frame, bool)> = self
            .cache
            .iter()
            .map(|eoi| {
                let is_valid = ref_role.is_none_or(|ref_role| *ref_role == eoi.role());
                (
                    eoi.context.as_deref().unwrap_or_default(),
                    eoi.frame,
                    is_valid,
                )
            })
            .collect();
        select_text_range(&choices, idx1, idx2)
    }
}
pub(super) fn role_to_interest(role: &str) -> RoleOfInterest {
    #[allow(non_upper_case_globals)]
    match role {
        kAXImageRole => RoleOfInterest::Image,
        kAXTextFieldRole | kAXTextAreaRole | kAXComboBoxRole => RoleOfInterest::TextField,
        kAXMenuItemRole => RoleOfInterest::MenuItem,
        kAXPopUpButtonRole | kAXButtonRole | "AXRadioButton" => RoleOfInterest::Button,
        kAXCheckBoxRole => RoleOfInterest::CheckBox,
        kAXStaticTextRole | "AXHeading" => RoleOfInterest::StaticText,
        kAXScrollBarRole => RoleOfInterest::ScrollBar,
        _ => RoleOfInterest::Generic,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use accessibility_sys::{kAXGroupRole, kAXRowRole};
    use rstest::rstest;

    /// The AX role string is all the accessibility tree gives us to decide what
    /// an element *is*, and everything downstream keys off the result: which
    /// hint box is drawn, which menu opens, and whether a workflow applies. An
    /// unrecognised role must fall back to `Generic` rather than to something
    /// more specific, or we would claim a button is a text field.
    #[rstest]
    #[case::image(kAXImageRole, RoleOfInterest::Image)]
    #[case::text_field(kAXTextFieldRole, RoleOfInterest::TextField)]
    #[case::text_area(kAXTextAreaRole, RoleOfInterest::TextField)]
    #[case::combo_box(kAXComboBoxRole, RoleOfInterest::TextField)]
    #[case::menu_item(kAXMenuItemRole, RoleOfInterest::MenuItem)]
    #[case::pop_up_button(kAXPopUpButtonRole, RoleOfInterest::Button)]
    #[case::button(kAXButtonRole, RoleOfInterest::Button)]
    #[case::check_box(kAXCheckBoxRole, RoleOfInterest::CheckBox)]
    #[case::static_text(kAXStaticTextRole, RoleOfInterest::StaticText)]
    #[case::scroll_bar(kAXScrollBarRole, RoleOfInterest::ScrollBar)]
    // These two have no `kAX*` constant: AppKit reports them by literal.
    #[case::radio_button("AXRadioButton", RoleOfInterest::Button)]
    #[case::heading("AXHeading", RoleOfInterest::StaticText)]
    // Roles we deliberately do not treat as anything special.
    #[case::group(kAXGroupRole, RoleOfInterest::Generic)]
    #[case::row(kAXRowRole, RoleOfInterest::Generic)]
    #[case::unknown_role("AXSomethingNew", RoleOfInterest::Generic)]
    #[case::empty_role("", RoleOfInterest::Generic)]
    fn maps_an_accessibility_role_to_our_own(
        #[case] ax_role: &str,
        #[case] expected: RoleOfInterest,
    ) {
        assert_eq!(role_to_interest(ax_role), expected);
    }

    /// Three text runs on one line, 45px apart — the shape a sentence's hint
    /// boxes produce. Pseudo elements are enough here because `select_range`
    /// only reads the context, the frame and the role.
    fn cache_of(words: &[&str]) -> ElementCache {
        let mut cache = ElementCache::default();
        for (i, word) in words.iter().enumerate() {
            let x = i as f64 * 45.0;
            cache.cache.push(ElementOfInterest::pseudo(
                Some((*word).into()),
                Frame::new(x, 0.0, x + 40.0, 10.0),
            ));
        }
        cache
    }

    #[test]
    fn a_range_without_a_role_reference_spans_every_element() {
        let cache = cache_of(&["alpha ", "beta ", "gamma"]);

        let (text, frame) = cache.select_range(0, 2, None).expect("range is selectable");

        assert_eq!(text, "alpha beta gamma");
        assert_eq!(frame, Frame::new(0.0, 0.0, 130.0, 10.0));
    }

    /// Refuses the range rather than falling back to "ignore the filter" —
    /// otherwise a multi-selection across two text fields would silently swallow
    /// the button sitting between them.
    #[test]
    fn a_role_reference_restricts_the_range_or_refuses_it() {
        let cache = cache_of(&["alpha ", "beta ", "gamma"]);
        let own_role = cache.cache[0].role();

        assert!(
            cache.select_range(0, 2, Some(&own_role)).is_some(),
            "every element here has the same role, so the range survives"
        );

        assert_eq!(
            cache.select_range(0, 2, Some(&RoleOfInterest::TextField)),
            None,
            "no element matches that role, so there is nothing to select"
        );
    }

    /// The explorer walks the raw tree, so it bypasses every size and content
    /// filter and keeps duplicates — the user asked to see all of it.
    #[test]
    fn the_element_explorer_force_adds_anything() {
        let mut cache = ElementCache::new(10.0, 10.0, 20.0);
        // Zero-sized and with no context: `add` would reject this outright.
        let ele = ElementOfInterest::pseudo(None, Frame::new(0.0, 0.0, 0.0, 0.0));

        assert_eq!(
            cache.add_by_target(ele.clone(), &Target::ChildElement),
            Some(0)
        );
        assert_eq!(cache.cache.len(), 1);

        assert_eq!(
            cache.add_by_target(ele, &Target::ChildElement),
            Some(1),
            "the reported index must follow the cache"
        );
        assert_eq!(cache.cache.len(), 2, "the explorer keeps duplicates");
    }

    /// Outside the explorer a pseudo element is never cached: a clipboard-backed
    /// selection has no accessibility element, so there is nothing to draw a hint
    /// box on and nothing to press later.
    #[test]
    fn a_pseudo_element_is_never_cached_outside_the_element_explorer() {
        let mut cache = ElementCache::new(0.0, 0.0, 0.0);
        let ele =
            ElementOfInterest::pseudo(Some("clipboard".into()), Frame::new(0.0, 0.0, 100.0, 20.0));

        assert_eq!(cache.add_by_target(ele, &Target::Text), None);
        assert!(cache.cache.is_empty());
    }

    /// `clear` has to forget the de-duplication map as well, or the next
    /// activation would overwrite a stale entry instead of adding a fresh one.
    #[test]
    fn clear_forgets_the_de_duplication_map() {
        let mut cache = ElementCache::new(0.0, 0.0, 0.0);
        cache.add_by_target(
            ElementOfInterest::pseudo(None, Frame::new(0.0, 0.0, 10.0, 10.0)),
            &Target::ChildElement,
        );

        cache.clear();

        assert!(cache.cache.is_empty());
        assert!(cache.seen_center.is_empty());
    }

    /// A pseudo element carries its searchable text in `context`, since it has no
    /// accessibility element to read from. The folding itself is `lower_ascii`'s
    /// business; this pins that `context` is used and that a missing one yields an
    /// empty target rather than a panic.
    #[rstest]
    #[case::lower_cased(Some("Mixed Case"), "mixed case")]
    #[case::no_context(None, "")]
    fn a_pseudo_element_searches_its_context(
        #[case] context: Option<&str>,
        #[case] expected: &str,
    ) {
        let element = ElementOfInterest::pseudo(
            context.map(str::to_string),
            Frame::new(0.0, 0.0, 10.0, 10.0),
        );
        assert_eq!(element.ascii_search_target(), expected);
    }

    /// A word picked from the menu has no known position in its element, so
    /// splitting it again must stay in the menu; a word picked in place may be
    /// placed again. Either way the piece remembers where it starts.
    #[rstest]
    #[case::picked_from_the_menu(false, false)]
    #[case::picked_in_place(true, true)]
    fn a_text_piece_splits_only_as_it_was_picked(#[case] in_place: bool, #[case] expected: bool) {
        let mut element =
            ElementOfInterest::pseudo(Some("alpha beta".into()), Frame::new(0.0, 0.0, 100.0, 20.0));

        element.set_text_piece("beta".into(), 6, in_place);

        assert_eq!(element.context.as_deref(), Some("beta"));
        assert_eq!(element.context_offset(), 6);
        assert_eq!(element.splits_in_place(), expected);
        assert_eq!(element.role(), RoleOfInterest::PseudoText);
    }

    /// Narrowing an in-place piece again from the menu drops the placement rather
    /// than inheriting it: the menu pick is the newer, trustworthy answer.
    #[test]
    fn a_menu_pick_clears_an_earlier_in_place_pick() {
        let mut element =
            ElementOfInterest::pseudo(Some("alpha beta".into()), Frame::new(0.0, 0.0, 100.0, 20.0));
        element.set_text_piece("beta".into(), 6, true);

        element.set_text_piece("et".into(), 7, false);

        assert_eq!(element.context_offset(), 7);
        assert!(!element.splits_in_place());
    }

    #[test]
    fn split_external_text_stays_detached_from_its_element() {
        let mut element = ElementOfInterest::new(
            AXUIElement::system_wide(),
            Some("alpha beta".into()),
            RoleOfInterest::TextField,
            Frame::default(),
        );
        element.set_text_piece("beta".into(), 6, false);
        assert!(element.is_source_text());

        element.set_detached_text("some output".into());
        element.set_text_piece("output".into(), 5, false);
        assert!(!element.is_source_text());
        assert!(element.element().is_some());
    }
}
