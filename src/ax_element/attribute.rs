use super::target::{CompiledTarget, matches_pattern};
use crate::util::Frame;
use accessibility::{AXAttribute, AXUIElement, AXUIElementAttributes};
use accessibility_sys::{
    AXUIElementCopyMultipleAttributeValues, AXUIElementCopyParameterizedAttributeNames,
    AXUIElementCopyParameterizedAttributeValue, AXValueCreate, AXValueGetTypeID, AXValueGetValue,
    AXValueRef, kAXAttributedStringForRangeParameterizedAttribute,
    kAXBoundsForRangeParameterizedAttribute, kAXErrorAttributeUnsupported, kAXErrorNotImplemented,
    kAXErrorParameterizedAttributeUnsupported, kAXErrorSuccess, kAXHiddenAttribute,
    kAXPositionAttribute, kAXPressAction, kAXRoleAttribute, kAXScrollBarRole,
    kAXSelectedTextAttribute, kAXSelectedTextRangeAttribute, kAXSizeAttribute, kAXValueAttribute,
    kAXValueTypeCFRange, kAXValueTypeCGPoint, kAXValueTypeCGRect, kAXValueTypeCGSize,
};
use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFRange, CFType, CFTypeRef, TCFType},
    boolean::CFBoolean,
    dictionary::CFDictionary,
    string::CFString,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

// Undocumented AppKit/WebKit ranged replacement attribute and its parameter keys.
const AX_REPLACE_RANGE_WITH_TEXT: &str = "AXReplaceRangeWithText";
const AX_REPLACEMENT_RANGE: &str = "AXReplacementRange";
const AX_REPLACEMENT_TEXT: &str = "AXReplacementText";

const BASIC_ATTRIBUTES: [&str; 4] = [
    kAXRoleAttribute,
    kAXPositionAttribute,
    kAXSizeAttribute,
    kAXHiddenAttribute,
];

thread_local! {
    /// [`BASIC_ATTRIBUTES`] as CF objects, built once per thread.
    ///
    /// One traversal visits thousands of elements that all want the same four
    /// attribute names. `CFArray` is not `Send`, which rules out a `static`.
    static BASIC_ATTRIBUTES_CF: CFArray<CFString> = CFArray::from_CFTypes(
        &BASIC_ATTRIBUTES
            .iter()
            .map(|&name| CFString::new(name))
            .collect::<Vec<_>>(),
    );

    /// The two attributes [`GetAttribute::get_frame`] reads, cached for the same
    /// reason: it runs once per ancestor step while walking up the tree.
    static FRAME_ATTRIBUTES_CF: CFArray<CFString> = CFArray::from_CFTypes(&[
        CFString::new(kAXPositionAttribute),
        CFString::new(kAXSizeAttribute),
    ]);
}

/// Reads `attributes` off `element` in one call, or `None` when the API fails.
fn copy_attribute_values(
    element: &AXUIElement,
    attributes: &CFArray<CFString>,
) -> Option<CFArray<CFType>> {
    let mut values_ref: CFArrayRef = std::ptr::null();
    let err = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            element.as_concrete_TypeRef(),
            attributes.as_concrete_TypeRef(),
            // Don't stop on error
            0,
            &mut values_ref,
        )
    };
    if err != kAXErrorSuccess || values_ref.is_null() {
        return None;
    }
    Some(unsafe { CFArray::wrap_under_create_rule(values_ref) })
}
pub(super) struct ElementBasicAttributes {
    pub frame: Option<Frame>,
    pub hidden: bool,
    pub role: String,
}

impl ElementBasicAttributes {
    pub(super) fn visible_frame(&self, parent_frame: &Frame) -> Option<Frame> {
        // NOTE: scroll bar positioning depends on its value
        if self.role == kAXScrollBarRole {
            return Some(*parent_frame);
        }

        if self.hidden {
            return None;
        }

        // TODO: handle edge cases according to role
        // e.g. popup menu
        if let Some(this_frame) = self.frame {
            // TODO: For some fully visible structure of A -> B -> C,
            // somehow the intersection of either A and B or B and C is not empty,
            // but the intersection of all those 3 is empty.
            // An extra mode that dives elements 1 level at a time, instead of flattening them all at once
            // TODO: trade-off among false-positive, false-negative and performance
            this_frame.intersect(parent_frame)
        } else {
            Some(*parent_frame)
        }
    }

    pub(super) fn from(element: &AXUIElement) -> Option<Self> {
        BASIC_ATTRIBUTES_CF.with(|cf_attributes| {
            let values_array = copy_attribute_values(element, cf_attributes)?;

            let role_cf = values_array.get(0).and_then(|v| v.downcast::<CFString>())?;
            let role = role_cf.to_string();

            let pos = values_array.get(1).and_then(|v| {
                cftype_to_rust_type::<CGPoint>(v.as_concrete_TypeRef(), kAXValueTypeCGPoint)
            });

            let size = values_array.get(2).and_then(|v| {
                cftype_to_rust_type::<CGSize>(v.as_concrete_TypeRef(), kAXValueTypeCGSize)
            });

            let frame = match (pos, size) {
                (Some(p), Some(s)) => Some(Frame::new(p.x, p.y, p.x + s.width, p.y + s.height)),
                _ => None,
            };

            let hidden = values_array
                .get(3)
                .and_then(|v| v.downcast::<CFBoolean>())
                .map(bool::from)
                .unwrap_or_default();

            Some(Self {
                role,
                frame,
                hidden,
            })
        })
    }

    pub(super) fn match_custom_target(&self, target: &CompiledTarget) -> bool {
        if let Some(size) = target.size
            && !self.frame.is_some_and(|f| f.size() == size)
        {
            return false;
        }
        matches_pattern(&target.role, &self.role)
    }
}
pub trait GetAttribute {
    fn get_string_value_or_description(&self) -> Option<String>;
    /// The element's frame clipped to `default_frame`, or `default_frame` itself
    /// when its position or size is unavailable.
    fn get_frame(&self, default: Frame) -> Frame;
    /// The screen frame of `length` characters from `location`, in the element's
    /// text coordinates (UTF-16 units, as AX uses). `None` when the element does
    /// not answer `AXBoundsForRange` — most non-text elements, and some text ones.
    fn bounds_for_range(&self, location: usize, length: usize) -> Option<Frame>;
    fn inspect(&self, bundle_id: &str) -> String;
    fn search_target(&self) -> String;
    fn is_clickable(&self) -> bool;
    fn has_children(&self) -> bool;
    fn match_custom_target(&self, target: &CompiledTarget) -> bool;
    fn same_sub_tree(&self, other: &AXUIElement, depth: u8) -> bool;
}

impl GetAttribute for AXUIElement {
    fn get_string_value_or_description(&self) -> Option<String> {
        self.value()
            .ok()
            .and_then(|v| v.downcast::<CFString>())
            .or_else(|| self.description().ok())
            .map(|cf| cf.to_string())
    }

    fn get_frame(&self, default_frame: Frame) -> Frame {
        let frame = FRAME_ATTRIBUTES_CF.with(|cf_attributes| {
            let values_array = copy_attribute_values(self, cf_attributes)?;
            let values = values_array.get_all_values();

            let pos = values
                .first()
                .and_then(|pos_ptr| cftype_to_rust_type::<CGPoint>(*pos_ptr, kAXValueTypeCGPoint));

            let size = values
                .last()
                .and_then(|size_ptr| cftype_to_rust_type::<CGSize>(*size_ptr, kAXValueTypeCGSize));

            match (pos, size) {
                (Some(p), Some(s)) => {
                    Frame::new(p.x, p.y, p.x + s.width, p.y + s.height).intersect(&default_frame)
                }
                _ => None,
            }
        });
        frame.unwrap_or(default_frame)
    }

    fn bounds_for_range(&self, location: usize, length: usize) -> Option<Frame> {
        let range = CFRange::init(location as isize, length as isize);
        let Some(wrapped_range) = rust_type_to_cftype(range, kAXValueTypeCFRange) else {
            log::info!(
                "AXBoundsForRange(location: {location}, length: {length}) failed: cannot wrap the range."
            );
            return None;
        };
        let attribute = CFString::new(kAXBoundsForRangeParameterizedAttribute);
        let mut value_ref: CFTypeRef = std::ptr::null();

        let err = unsafe {
            AXUIElementCopyParameterizedAttributeValue(
                self.as_concrete_TypeRef(),
                attribute.as_concrete_TypeRef(),
                wrapped_range.as_CFTypeRef(),
                &mut value_ref,
            )
        };
        if err != kAXErrorSuccess || value_ref.is_null() {
            log::info!(
                "AXBoundsForRange(location: {location}, length: {length}) failed: error {err}{}.",
                if value_ref.is_null() {
                    ", null value"
                } else {
                    ""
                }
            );
            return None;
        }
        let value = unsafe { CFType::wrap_under_create_rule(value_ref) };

        let mut rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: 0.0,
                height: 0.0,
            },
        };
        let has_rect = unsafe {
            AXValueGetValue(
                value.as_CFTypeRef() as AXValueRef,
                kAXValueTypeCGRect,
                &mut rect as *mut CGRect as *mut _,
            )
        };
        if !has_rect {
            log::info!(
                "AXBoundsForRange(location: {location}, length: {length}) failed: value is not a CGRect."
            );
            return None;
        }
        Some(Frame::from_cgrect(&rect))
    }

    fn inspect(&self, bundle_id: &str) -> String {
        let Some(fp) = ElementBasicAttributes::from(self) else {
            return "Unknown".into();
        };

        let mut msg = format!("App Bundle ID: {}\n", bundle_id);

        msg.push_str(&format!("Role: {}\n", fp.role));

        if let Ok(subrole) = self.subrole() {
            msg.push_str(&format!("Subrole: {}\n", subrole));
        }

        if let Some(f) = fp.frame {
            let CGPoint { x, y } = f.top_left;
            msg.push_str(&format!("Pos: x: {x}, y: {y}\n"));
            let (w, h) = f.size();
            msg.push_str(&format!("Size: width: {w}, height: {h}\n"));
        }

        if let Ok(children) = self.children() {
            msg.push_str(&format!("Children num: {}\n", children.len()));
        }

        if let Ok(t) = self.title() {
            msg.push_str(&format!("Title: {t}\n"));
        }

        if let Ok(l) = self.label_value() {
            msg.push_str(&format!("Label: {l}\n"));
        }

        if let Ok(d) = self.description() {
            msg.push_str(&format!("Description: {d}\n"));
        }

        if let Ok(v) = self.value() {
            msg.push_str(&format!("Value: {v:?}\n"));
        }

        msg
    }

    fn search_target(&self) -> String {
        let mut msg = String::new();

        if let Ok(t) = self.title() {
            msg.push_str(&format!("{t} "));
        }

        if let Ok(l) = self.label_value() {
            msg.push_str(&format!("{l} "));
        }

        if let Ok(d) = self.description() {
            msg.push_str(&format!("{d} "));
        }

        if let Some(v) = self.value().ok().and_then(|v| v.downcast::<CFString>()) {
            msg.push_str(&format!("{v}"));
        }

        msg
    }

    fn is_clickable(&self) -> bool {
        self.action_names().is_ok_and(|actions| {
            actions
                .iter()
                .any(|action| action.to_string() == kAXPressAction)
        })
    }

    fn has_children(&self) -> bool {
        self.children()
            .ok()
            .is_some_and(|children| !children.is_empty())
    }

    fn match_custom_target(&self, target: &CompiledTarget) -> bool {
        let Some(compiled) = target.compiled() else {
            return false;
        };
        if let Some(sr) = target.subrole.as_ref()
            && !self.subrole().is_ok_and(|s| matches_pattern(sr, &s))
        {
            return false;
        }
        if let Some(re) = compiled.description.as_ref()
            && !self
                .description()
                .is_ok_and(|d| re.is_match(&d.to_string()))
        {
            return false;
        }
        if let Some(re) = compiled.title.as_ref()
            && !self.title().is_ok_and(|t| re.is_match(&t.to_string()))
        {
            return false;
        }
        if let Some(re) = compiled.label.as_ref()
            && !self
                .label_value()
                .is_ok_and(|l| re.is_match(&l.to_string()))
        {
            return false;
        }
        if let Some(re) = compiled.value.as_ref()
            && !self
                .value()
                .ok()
                .and_then(|v| v.downcast::<CFString>())
                .is_some_and(|v| re.is_match(&v.to_string()))
        {
            return false;
        }
        if let Some(a) = target.action.as_ref()
            && !self
                .action_names()
                .is_ok_and(|names| names.iter().any(|n| matches_pattern(a, &*n)))
        {
            return false;
        }

        true
    }

    fn same_sub_tree(&self, other: &AXUIElement, depth: u8) -> bool {
        if self == other {
            return true;
        }

        let mut trace_self = vec![self.clone()];
        let mut trace_other = vec![other.clone()];

        for _ in 0..depth {
            let mut has_new = false;
            if let Some(p_this) = trace_self.last().and_then(|e| e.parent().ok()) {
                if trace_other.contains(&p_this) {
                    return true;
                }
                trace_self.push(p_this);
                has_new = true;
            }
            if let Some(p_other) = trace_other.last().and_then(|e| e.parent().ok()) {
                if trace_self.contains(&p_other) {
                    return true;
                }
                trace_other.push(p_other);
                has_new = true;
            }

            if !has_new {
                break;
            }
        }
        false
    }
}

pub trait SetAttribute {
    /// Set an attribute, returning whether the app accepted it.
    fn set_attribute_by_name(&self, attribute_name: &str, value: CFType) -> bool;
    fn set_selected_range(&self, location: isize, length: isize) -> bool;
    fn set_selected_text(&self, text: &str) -> bool;
    /// Ranged replacement; the returned `CFBoolean` says the app applied it.
    fn replace_text_in_range(&self, location: isize, length: isize, text: &str) -> bool;
    fn is_selected_text_settable(&self) -> bool;
}

impl SetAttribute for AXUIElement {
    fn set_attribute_by_name(&self, attribute_name: &str, value: CFType) -> bool {
        let attr = AXAttribute::new(&CFString::new(attribute_name));
        self.set_attribute(&attr, value)
            .inspect_err(|e| log::warn!("Failed to set attribute: {e}"))
            .is_ok()
    }

    fn set_selected_range(&self, location: isize, length: isize) -> bool {
        rust_type_to_cftype(CFRange::init(location, length), kAXValueTypeCFRange)
            .is_some_and(|range| self.set_attribute_by_name(kAXSelectedTextRangeAttribute, range))
    }

    fn set_selected_text(&self, text: &str) -> bool {
        self.set_attribute_by_name(kAXSelectedTextAttribute, CFString::new(text).as_CFType())
    }

    fn replace_text_in_range(&self, location: isize, length: isize, text: &str) -> bool {
        let Some(range) = rust_type_to_cftype(CFRange::init(location, length), kAXValueTypeCFRange)
        else {
            return false;
        };
        let parameter = CFDictionary::from_CFType_pairs(&[
            (CFString::new(AX_REPLACEMENT_RANGE), range),
            (
                CFString::new(AX_REPLACEMENT_TEXT),
                CFString::new(text).as_CFType(),
            ),
        ]);
        let attribute = CFString::new(AX_REPLACE_RANGE_WITH_TEXT);
        let mut result: CFTypeRef = std::ptr::null();
        let err = unsafe {
            AXUIElementCopyParameterizedAttributeValue(
                self.as_concrete_TypeRef(),
                attribute.as_concrete_TypeRef(),
                parameter.as_CFTypeRef(),
                &mut result,
            )
        };
        (err == kAXErrorSuccess && !result.is_null())
            .then(|| unsafe { CFType::wrap_under_create_rule(result) })
            .and_then(|value| value.downcast::<CFBoolean>())
            .is_some_and(bool::from)
    }

    fn is_selected_text_settable(&self) -> bool {
        let attr = AXAttribute::new(&CFString::new(kAXSelectedTextAttribute));
        self.is_settable(&attr).unwrap_or(false)
    }
}

/// Either ranged primitive can acknowledge a write without editing anything.
#[derive(Clone, Copy)]
pub(crate) enum TextChannel {
    SelectedText,
    ReplaceRange,
}

impl TextChannel {
    pub(crate) fn other(self) -> Self {
        match self {
            Self::SelectedText => Self::ReplaceRange,
            Self::ReplaceRange => Self::SelectedText,
        }
    }

    /// Apply one edit through this channel; the app may still ignore it.
    pub(crate) fn write(self, ele: &AXUIElement, location: isize, length: isize, text: &str) {
        match self {
            Self::SelectedText => {
                if ele.set_selected_range(location, length)
                    && selected_range_matches(ele, location, length)
                {
                    ele.set_selected_text(text);
                }
            }
            Self::ReplaceRange => {
                ele.replace_text_in_range(location, length, text);
            }
        }
    }
}

fn selected_range_matches(ele: &AXUIElement, location: isize, length: isize) -> bool {
    let attr = AXAttribute::<CFType>::new(&CFString::new(kAXSelectedTextRangeAttribute));
    let Ok(value) = ele.attribute(&attr) else {
        return false;
    };
    let mut range = CFRange::init(0, 0);
    let read = unsafe {
        value.type_of() == AXValueGetTypeID()
            && AXValueGetValue(
                value.as_CFTypeRef().cast_mut().cast(),
                kAXValueTypeCFRange,
                (&raw mut range).cast(),
            )
    };
    read && range == CFRange::init(location, length)
}

/// Whole-value writes are a fallback for writable values without advertised
/// attributed text. An inconclusive capability check leaves the value alone.
pub(crate) fn can_set_plain_text_value(ele: &AXUIElement) -> bool {
    let value = AXAttribute::<CFType>::new(&CFString::new(kAXValueAttribute));
    if !ele.is_settable(&value).unwrap_or(false) {
        return false;
    }

    let mut names: CFArrayRef = std::ptr::null();
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeNames(ele.as_concrete_TypeRef(), &mut names)
    };
    if err != kAXErrorSuccess || names.is_null() {
        return [
            kAXErrorAttributeUnsupported,
            kAXErrorNotImplemented,
            kAXErrorParameterizedAttributeUnsupported,
        ]
        .contains(&err);
    }
    let names = unsafe { CFArray::<CFString>::wrap_under_create_rule(names) };
    !names
        .iter()
        .any(|name| *name == kAXAttributedStringForRangeParameterizedAttribute)
}

/// Reads a C struct out of an `AXValue`, or `None` when the cast fails.
fn cftype_to_rust_type<T: Default>(cf_type: CFTypeRef, value_type: u32) -> Option<T> {
    if cf_type.is_null() {
        return None;
    }

    unsafe {
        let value_ref = cf_type as AXValueRef;
        let mut result = T::default();

        AXValueGetValue(value_ref, value_type, &mut result as *mut T as *mut _).then_some(result)
    }
}

/// Wraps a C struct into an `AXValue`, for the types that have no
/// `Into<CFType>`.
fn rust_type_to_cftype<T>(value: T, value_type: u32) -> Option<CFType> {
    unsafe {
        let raw_value = AXValueCreate(value_type, &value as *const _ as *const std::ffi::c_void);
        if raw_value.is_null() {
            log::error!("Failed to create AXValue");
            return None;
        }

        Some(CFType::wrap_under_create_rule(raw_value as CFTypeRef))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CustomTarget;
    use rstest::rstest;

    /// Build a minimal `CustomTarget` with only the `role` field set.
    fn ct_role(role: &str) -> CustomTarget {
        CustomTarget {
            role: role.into(),
            ..Default::default()
        }
    }

    /// Build a `CustomTarget` constrained to an exact element size.
    fn ct_size(role: &str, width: f64, height: f64) -> CustomTarget {
        CustomTarget {
            role: role.into(),
            size: Some((width, height)),
            ..Default::default()
        }
    }

    fn make_basic(role: &str, frame: Option<Frame>) -> ElementBasicAttributes {
        ElementBasicAttributes {
            role: role.into(),
            frame,
            hidden: false,
        }
    }

    /// A target matches only when *every* field it constrains matches. Fields
    /// left unset are ignored, and an element with no frame can never satisfy a
    /// size constraint.
    #[rstest]
    #[case::role_exact("AXButton", None, ct_role("AXButton"), true)]
    #[case::role_substring_is_case_insensitive("AXButton", None, ct_role("button"), true)]
    #[case::role_pipe_is_or("AXMenuItem", None, ct_role("button|menuitem"), true)]
    #[case::role_mismatch("AXImage", None, ct_role("button"), false)]
    #[case::size_matches(
        "AXButton",
        Some((0.0, 0.0, 100.0, 50.0)),
        ct_size("AXButton", 100.0, 50.0),
        true
    )]
    #[case::size_mismatch(
        "AXButton",
        Some((0.0, 0.0, 200.0, 80.0)),
        ct_size("AXButton", 100.0, 50.0),
        false
    )]
    #[case::size_required_but_element_has_no_frame(
        "AXButton",
        None,
        ct_size("AXButton", 100.0, 50.0),
        false
    )]
    fn basic_attributes_match_only_when_every_constraint_holds(
        #[case] role: &str,
        #[case] frame: Option<(f64, f64, f64, f64)>,
        #[case] target: CustomTarget,
        #[case] expected: bool,
    ) {
        let elem = make_basic(
            role,
            frame.map(|(x1, y1, x2, y2)| Frame::new(x1, y1, x2, y2)),
        );
        let target = CompiledTarget::new(&target).expect("test targets must compile");

        assert_eq!(elem.match_custom_target(&target), expected);
    }
}
