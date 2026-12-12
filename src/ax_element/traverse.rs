use super::attribute::{ElementBasicAttributes, GetAttribute};
use super::element::{ElementOfInterest, ThreadSafeElement, role_to_interest};
use super::{ElementSignal, Target};
use crate::config::{RoleOfInterest, VisibilityCheckingLevel};
use crate::util::Frame;
use accessibility::{AXUIElement, AXUIElementAttributes};
use accessibility_sys::{
    kAXButtonRole, kAXCellRole, kAXCheckBoxRole, kAXComboBoxRole, kAXGroupRole, kAXImageRole,
    kAXMenuItemRole, kAXPopUpButtonRole, kAXRowRole, kAXScrollAreaRole, kAXScrollBarRole,
    kAXStaticTextRole, kAXTextAreaRole, kAXTextFieldRole, kAXWindowRole,
};
use objc2::rc::autoreleasepool;
use std::{
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

const MAX_DEPTH: u8 = 200;
const TRAVERSAL_TIMEOUT: Duration = Duration::from_secs(5);

/// How far the walk has descended, and when it has to stop.
#[derive(Clone, Copy)]
struct WalkState {
    depth: u8,
    deadline: Instant,
}

impl WalkState {
    fn new() -> Self {
        Self {
            depth: 0,
            deadline: Instant::now() + TRAVERSAL_TIMEOUT,
        }
    }

    fn descend(self) -> Self {
        Self {
            depth: self.depth + 1,
            deadline: self.deadline,
        }
    }

    fn should_stop(&self) -> bool {
        self.depth > MAX_DEPTH || Instant::now() >= self.deadline
    }
}

/// Walks the tree under `ts_elem` depth-first, reporting every element that
/// matches `target` on `result_tx`.
///
/// `parent_frame` is the frame children are clipped to and must shrink on the way
/// down; `window_frame` narrows at window-ish nodes, which is what tells Electron
/// content scrolled out of view apart from content outside the window.
fn traverse_elements(
    ts_elem: ThreadSafeElement,
    parent_frame: &Frame,
    window_frame: &Frame,
    target: &Target,
    vis_level: VisibilityCheckingLevel,
    result_tx: &Sender<ElementSignal>,
    state: WalkState,
) {
    if state.should_stop() {
        return;
    }
    let element = &ts_elem.0;
    let Some(ele_fp) = ElementBasicAttributes::from(element) else {
        return;
    };

    // Every dispatch arm below reports an element the same way. The macro keeps
    // the role/target table readable; the four-argument form is for the child
    // walk, which reports a child it has already read rather than the element
    // currently being visited.
    macro_rules! found {
        ($role:expr) => {
            found!(element, ele_fp.frame, $role, None)
        };
        ($role:expr, $context:expr) => {
            found!(element, ele_fp.frame, $role, $context)
        };
        ($element:expr, $frame:expr, $role:expr, $context:expr) => {{
            if let Some(frame) = $frame {
                let source: &AXUIElement = $element;
                let element = ElementOfInterest::new(source.clone(), $context, $role, frame);
                let _ = result_tx.send(ElementSignal::ElementFound(element));
            }
        }};
    }

    // PERF: Performance critical! Exclude electron elements scrolled off y axis,
    if ele_fp.frame.is_some_and(|f| {
        let (w, h) = f.size();
        (h == 0.0 && f.bottom_right.y == window_frame.bottom_right.y)
            || (h == 1.0 && f.top_left.y == window_frame.top_left.y
            // NOTE: 1. Keep full width elements, e.g. Brave google search
            && w != window_frame.size().0
            // NOTE: 2. Keep application dialog, e.g. GitHub issue dialog
            && element.subrole().ok().is_none_or(|subrole| subrole != "AXApplicationDialog"))
        // NOTE: should avoid false negatives of ancestors for some menu items,
        // e.g. (Discord right click menu)
    }) && vis_level != VisibilityCheckingLevel::Loosest
    {
        return;
    }

    // Get child elements 1 level lower
    // for false negatives aggressively filtered by the visibility checker
    if *target == Target::ChildElement {
        let Ok(children) = element.visible_children().or_else(|_| element.children()) else {
            return;
        };
        for child in &children {
            if *child == *element {
                continue;
            }
            if let Some(child_fp) = ElementBasicAttributes::from(&child)
                && let Some(c_f) = child_fp.frame
                && let Some(inter) = child_fp.visible_frame(window_frame)
            {
                // NOTE: recur into temp nodes with nonsense frames
                let (c_w, c_h) = c_f.size();
                if child_fp.role != kAXScrollBarRole && inter.contains(window_frame)
                    || c_w <= 1.0
                    || c_h <= 1.0
                    || (child_fp.role == kAXGroupRole && {
                        // Dominating child groups are usually meaningless
                        let (i_w, i_h) = inter.size();
                        let (w_w, w_h) = window_frame.size();
                        i_w > 0.9 * w_w && i_h > 0.9 * w_h
                    })
                {
                    traverse_elements(
                        ThreadSafeElement(child.to_owned()),
                        &child_fp.frame.unwrap_or(*parent_frame),
                        window_frame,
                        target,
                        vis_level,
                        result_tx,
                        state.descend(),
                    );
                } else {
                    let roi = role_to_interest(&child_fp.role);
                    let context = match roi {
                        RoleOfInterest::TextField | RoleOfInterest::StaticText => {
                            Some(child.get_string_value_or_description().unwrap_or_default())
                        }
                        _ => None,
                    };
                    found!(
                        &child,
                        child_fp.frame.and_then(|f| f.intersect(window_frame)),
                        roi,
                        context
                    );
                }
            }
        }

        return;
    }

    // NOTE: `parent_frame` should be monotonically decreasing,
    // and always included in `window_frame`
    let new_frame = match vis_level {
        VisibilityCheckingLevel::Loose | VisibilityCheckingLevel::Loosest => {
            let Some(new_frame) = ele_fp.visible_frame(window_frame) else {
                return;
            };
            new_frame
        }
        _ => {
            let Some(new_frame) = ele_fp.visible_frame(parent_frame) else {
                return;
            };
            if vis_level == VisibilityCheckingLevel::Strict {
                new_frame
            } else {
                ele_fp
                    .frame
                    .and_then(|f| f.intersect(window_frame))
                    .unwrap_or(*parent_frame)
            }
        }
    };

    if let Target::Custom(ct) = target
        && ele_fp.match_custom_target(ct)
        && element.match_custom_target(ct)
    {
        found!(RoleOfInterest::CustomTarget);
    };

    let mut window_frame = *window_frame;

    #[allow(non_upper_case_globals)]
    match ele_fp.role.as_str() {
        // TODO: DOM Class List based image searching for icon button
        kAXPopUpButtonRole | kAXButtonRole | "AXRadioButton" => match target {
            Target::Clickable => found!(RoleOfInterest::Button),
            Target::Text => {
                if let Ok(ctx) = element
                    .label_value()
                    .or_else(|_| element.title())
                    .or_else(|_| element.description())
                    .map(|cf| cf.to_string())
                {
                    found!(RoleOfInterest::Button, Some(ctx));
                }
            }
            _ => (),
        },
        kAXCellRole => {
            if *target == Target::Clickable {
                found!(RoleOfInterest::Cell);
            }
        }
        // NOTE: first found in Discord app
        // hopefully won't cause too many false positives
        kAXRowRole => {
            if *target == Target::Clickable
                && !element.children().is_ok_and(|children| {
                    children
                        .iter()
                        .any(|c| c.role().is_ok_and(|r| r == kAXCellRole))
                })
            {
                found!(RoleOfInterest::Cell);
            }
        }
        kAXImageRole => match target {
            Target::Image | Target::ImageOCR => found!(RoleOfInterest::Image),
            Target::Clickable if element.is_clickable() => found!(RoleOfInterest::Button),
            _ => (),
        },
        "AXLink" => match target {
            Target::Text if !element.has_children() => found!(
                RoleOfInterest::StaticText,
                element
                    .title()
                    .or_else(|_| element.description())
                    .map(|cs| cs.to_string())
                    .ok()
            ),
            Target::Clickable if element.is_clickable() => found!(RoleOfInterest::StaticText),
            _ => (),
        },
        kAXStaticTextRole => match target {
            Target::Clickable if element.is_clickable() => found!(RoleOfInterest::Button),
            Target::Text => {
                if let Some(value) = element.get_string_value_or_description() {
                    found!(RoleOfInterest::StaticText, Some(value));
                }
            }
            _ => (),
        },
        // NOTE: narrow down to window frame at "Window-ish" nodes.
        // This is useful for y axis scroll-off detection of electron apps
        kAXWindowRole | kAXScrollAreaRole | "AXWebArea"
            if vis_level != VisibilityCheckingLevel::Loosest =>
        {
            if let Some(area_frame) = ele_fp.frame.and_then(|f| f.intersect(&window_frame)) {
                window_frame = area_frame;
            };
        }
        kAXComboBoxRole | kAXTextFieldRole | kAXTextAreaRole => match target {
            Target::Editable => {
                found!(
                    RoleOfInterest::TextField,
                    element.get_string_value_or_description()
                );
            }
            Target::Text => {
                if let Some(value) = element.get_string_value_or_description()
                    && !value.is_empty()
                {
                    found!(RoleOfInterest::TextField, Some(value));
                }
            }
            // NOTE: Even if not clickable, still could be focused on click
            Target::Clickable => found!(RoleOfInterest::TextField),
            _ => (),
        },
        kAXCheckBoxRole => match target {
            Target::Clickable => found!(RoleOfInterest::CheckBox),
            Target::Text => {
                if let Ok(value) = element.description().map(|v| v.to_string()) {
                    found!(RoleOfInterest::CheckBox, Some(value));
                }
            }
            _ => (),
        },
        "AXHeading" => {
            if *target == Target::Text
                && let Ok(value) = element
                    .description()
                    .or_else(|_| element.label_value())
                    .map(|v| v.to_string())
            {
                found!(RoleOfInterest::StaticText, Some(value));
            }
        }
        kAXGroupRole => match target {
            Target::Clickable if element.is_clickable() => found!(RoleOfInterest::Button),
            // NOTE: Potential texts in leaf AXGroup
            Target::ImageOCR if !element.has_children() => found!(RoleOfInterest::Image),
            _ => (),
        },
        kAXMenuItemRole => match target {
            Target::Text => {
                let text = element
                    .title()
                    .map(|v| v.to_string())
                    .ok()
                    .filter(|t| !t.is_empty())
                    .or_else(|| element.get_string_value_or_description());
                found!(RoleOfInterest::MenuItem, text);
            }
            Target::Clickable => found!(RoleOfInterest::MenuItem),
            _ => (),
        },
        kAXScrollBarRole => {
            if *target == Target::Scrollable {
                found!(RoleOfInterest::ScrollBar);
            }
        }
        _ => match target {
            Target::Clickable if element.is_clickable() => found!(RoleOfInterest::Button),
            _ => (),
        },
    }

    if let Ok(children) = element.children() {
        for child in &children {
            if *child == *element {
                continue;
            }
            let safe_child = ThreadSafeElement(child.to_owned());

            traverse_elements(
                safe_child,
                &new_frame,
                &window_frame,
                target,
                vis_level,
                result_tx,
                state.descend(),
            );
        }
    }
}

/// `traverse_elements` inside one autorelease pool, followed by the
/// terminating [`ElementSignal::TraversalFinished`].
pub fn traverse(
    root: ThreadSafeElement,
    parent_frame: Frame,
    window_frame: Frame,
    target: Target,
    vis_level: VisibilityCheckingLevel,
    result_tx: &Sender<ElementSignal>,
) {
    autoreleasepool(|_| {
        traverse_elements(
            root,
            &parent_frame,
            &window_frame,
            &target,
            vis_level,
            result_tx,
            WalkState::new(),
        );
        let _ = result_tx.send(ElementSignal::TraversalFinished(target));
    })
}
