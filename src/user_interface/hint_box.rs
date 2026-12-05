//! The hint box itself: its layers, and how they are painted.
//!
//! Measuring, placing and de-colliding live in [`super::layout`] and
//! [`super::collision`], which extend this type with their own `impl` blocks.

use super::collision::resolve_collisions;
use super::{SHADOW_OFFSET_Y, SHADOW_OPACITY, SHADOW_RADIUS, calibrated_origin};
use crate::config::{GlyphlowTheme, HintKeys};
use crate::util::Frame;
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSFont;
use objc2_core_foundation::{CFRetained, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSMutableAttributedString, NSRange, NSRect, NSSize, NSString};
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer, kCAAlignmentCenter};

/// One hint: the key label, the element frame it points at, and the layers that
/// draw both.
#[derive(Debug, Clone, PartialEq)]
pub struct HintBox {
    pub label: String,
    pub(super) x: f64,
    pub(super) y: f64,
    pub idx: usize,
    pub disabled: bool,
    /// Moved distance to avoid collision
    pub(super) delta: (f64, f64),
    pub frame: Frame,
    color: Option<CFRetained<CGColor>>,
    pub(super) text_layer: Retained<CATextLayer>,
    pub(super) box_layer: Retained<CALayer>,
    pub(super) tri_layer: Retained<CAShapeLayer>,
    pub(super) frame_layer: Option<Retained<CALayer>>,
}

impl HintBox {
    pub fn new(
        idx: usize,
        label: String,
        x: f64,
        y: f64,
        frame: Frame,
        color: Option<CFRetained<CGColor>>,
    ) -> Self {
        let bl = CALayer::new();
        let tl = CATextLayer::new();
        tl.setWrapped(true);
        unsafe {
            tl.setAlignmentMode(kCAAlignmentCenter);
        }
        tl.setContentsScale(2.0);
        bl.addSublayer(&tl);

        let tri_layer = CAShapeLayer::new();
        bl.insertSublayer_atIndex(&tri_layer, 0);

        let frame_layer = color.as_ref().map(|_| {
            let fl = CALayer::new();
            fl.setBorderWidth(2.0);
            fl.setZPosition(-1.0);
            fl
        });

        Self {
            label,
            x,
            y,
            idx,
            disabled: false,
            delta: (0.0, 0.0),
            frame,
            color,
            text_layer: tl,
            box_layer: bl,
            tri_layer,
            frame_layer,
        }
    }
    /// A box standing in for something that is not a hint: the pointer.
    pub(super) fn pseudo(x: f64, y: f64) -> Self {
        Self::new(usize::MAX, String::new(), x, y, Frame::default(), None)
    }
    pub(super) fn attributed_string(
        &self,
        prefix_len: usize,
        theme: &GlyphlowTheme,
        font: &NSFont,
    ) -> Retained<NSMutableAttributedString> {
        let label_string = NSString::from_str(&self.label);
        let attr_string = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &label_string,
        );
        update_hint_text_with_attr(&attr_string, &self.label, prefix_len, theme, font);
        attr_string
    }
    pub fn draw(
        &mut self,
        root_layer: &CALayer,
        theme: &GlyphlowTheme,
        font: &NSFont,
        key_prefix_len: usize,
        overlay_frame: &Frame,
    ) {
        let bg_color = self.color.as_ref().unwrap_or(&theme.hint_bg_color);

        if let Some(fl) = &self.frame_layer {
            let x = self.frame.top_left.x;
            let y = self.frame.bottom_right.y;
            let (w, h) = self.frame.size();
            fl.setFrame(NSRect::new(
                calibrated_origin(x, y, overlay_frame),
                NSSize::new(w, h),
            ));
            fl.setBorderColor(Some(bg_color));
            if fl.superlayer().is_none() {
                root_layer.addSublayer(fl);
            }
        }

        self.box_layer.setBackgroundColor(Some(bg_color));
        self.box_layer
            .setCornerRadius(theme.hint_margin_size as f64);
        // The triangle is a sublayer, so it is part of the silhouette.
        self.box_layer.setShadowColor(Some(&theme.shadow_color));
        self.box_layer.setShadowOpacity(SHADOW_OPACITY);
        self.box_layer.setShadowRadius(SHADOW_RADIUS);
        self.box_layer
            .setShadowOffset(CGSize::new(0.0, SHADOW_OFFSET_Y));
        self.tri_layer.setFillColor(Some(bg_color));

        self.render(key_prefix_len, theme, font);
        self.layout(overlay_frame, theme, font);

        if self.box_layer.superlayer().is_none() {
            root_layer.addSublayer(&self.box_layer);
        }
    }
    /// The one place that builds the attributed string and hands it to the layer.
    pub(super) fn render(&self, prefix_len: usize, theme: &GlyphlowTheme, font: &NSFont) {
        let attr_string = self.attributed_string(prefix_len, theme, font);
        unsafe {
            self.text_layer.setString(Some(&attr_string));
        }
    }
    pub fn set_opacity(&self, opacity: f32) {
        self.box_layer.setOpacity(opacity);
        if let Some(fl) = &self.frame_layer {
            fl.setOpacity(opacity);
        }
    }
    pub fn set_visible(&self, visible: bool) {
        self.box_layer.setHidden(!visible);
        if let Some(fl) = &self.frame_layer {
            fl.setHidden(!visible);
        }
    }
    pub fn restore(&mut self) {
        if self.disabled {
            self.disabled = false;
            self.set_opacity(1.0);
            self.set_visible(true);
        }
    }
    pub fn free(&self) {
        self.tri_layer.removeFromSuperlayer();
        self.text_layer.removeFromSuperlayer();
        self.box_layer.removeFromSuperlayer();
        if let Some(fl) = self.frame_layer.as_ref() {
            fl.removeFromSuperlayer();
        }
    }
}

/// The colour for a frame of this size, advancing `color_idx` past the large
/// ones so consecutive large frames cycle through the palette.
pub fn frame_color(
    theme: &GlyphlowTheme,
    color_idx: &mut usize,
    size: (f64, f64),
    min_size: f64,
) -> Option<CFRetained<CGColor>> {
    let (w, h) = size;
    let is_large = w.max(h) >= min_size;
    if is_large {
        *color_idx += 1;
    }
    let color_num = theme.frame_colors.len();
    if color_num > 0 && is_large {
        theme.frame_colors.get(*color_idx % color_num).cloned()
    } else {
        None
    }
}
/// Build a hint box for every frame, labelled and collision-resolved.
pub fn hint_boxes_from_frames(
    frames: impl ExactSizeIterator<Item = Frame>,
    screen_frame: &Frame,
    theme: &GlyphlowTheme,
    font_size: Option<f64>,
    hint_keys: &HintKeys,
    colored_frame_min_size: f64,
) -> (u32, Vec<HintBox>) {
    let len = frames.len();
    if len == 0 {
        return (0, Vec::new());
    }
    let digits = hint_keys.digits_for_len(len);
    let mut color_idx = 0;

    // One spare slot for the pointer's stand-in. `collect` would size this
    // exactly, and the push in `resolve_collisions` would then have to grow it,
    // copying every box.
    let mut boxes = Vec::with_capacity(len + 1);
    boxes.extend(frames.enumerate().map(|(idx, frame)| {
        let frame = frame.intersect(screen_frame).unwrap_or(*screen_frame);

        let (x, y) = frame.center();
        let color = frame_color(theme, &mut color_idx, frame.size(), colored_frame_min_size);

        HintBox::new(
            idx,
            hint_keys.label_for_index(idx, Some(digits)),
            x,
            y,
            frame,
            color,
        )
    }));

    let font_size = font_size.unwrap_or_else(|| theme.hint_font.pointSize());
    resolve_collisions(&mut boxes, digits, theme.hint_margin_size.into(), font_size);

    (digits, boxes)
}
/// Colour the already-typed prefix differently from the rest, and set the font.
///
/// The ranges are byte offsets, which is only sound because hint labels are
/// ASCII.
fn update_hint_text_with_attr(
    attr_string: &Retained<NSMutableAttributedString>,
    label: &str,
    key_prefix_len: usize,
    theme: &GlyphlowTheme,
    font: &NSFont,
) {
    let hl_color = &theme.hint_hl_color;
    let fg_color = &theme.hint_fg_color;

    unsafe {
        attr_string.addAttribute_value_range(
            objc2_app_kit::NSForegroundColorAttributeName,
            hl_color.as_ref(),
            NSRange::new(0, key_prefix_len),
        );
        attr_string.addAttribute_value_range(
            objc2_app_kit::NSForegroundColorAttributeName,
            fg_color.as_ref(),
            NSRange::new(key_prefix_len, label.len() - key_prefix_len),
        );
        attr_string.addAttribute_value_range(
            objc2_app_kit::NSFontAttributeName,
            font,
            NSRange::new(0, label.len()),
        );
    }
}
#[cfg(test)]
mod hint_label_tests {
    use super::*;

    /// Well separated 20x20 frames, so collision resolution never kicks in.
    fn frames(len: usize) -> impl ExactSizeIterator<Item = Frame> {
        (0..len).map(|i| {
            let x = (i % 10) as f64 * 40.0;
            let y = (i / 10) as f64 * 40.0;
            Frame::new(x, y, x + 20.0, y + 20.0)
        })
    }

    fn screen() -> Frame {
        Frame::new(0.0, 0.0, 1000.0, 1000.0)
    }

    #[test]
    fn test_hint_boxes_use_configured_keys() {
        let theme = GlyphlowTheme::default();
        let (digits, boxes) = hint_boxes_from_frames(
            frames(4),
            &screen(),
            &theme,
            None,
            &HintKeys::new("asdfjkl;"),
            200.0,
        );

        assert_eq!(digits, 1);
        assert_eq!(
            boxes.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(),
            vec!["A", "S", "D", "F"]
        );
    }
    #[test]
    fn test_hint_boxes_widen_with_configured_base() {
        let theme = GlyphlowTheme::default();

        // The full alphabet addresses 10 hints with a single keystroke ...
        let (digits, boxes) = hint_boxes_from_frames(
            frames(10),
            &screen(),
            &theme,
            None,
            &HintKeys::default(),
            200.0,
        );
        assert_eq!(digits, 1);
        assert_eq!(boxes[9].label, "J");

        // ... whereas a home-row alphabet needs two.
        let (digits, boxes) = hint_boxes_from_frames(
            frames(10),
            &screen(),
            &theme,
            None,
            &HintKeys::new("asdfjkl;"),
            200.0,
        );
        assert_eq!(digits, 2);
        assert_eq!(boxes[8].label, "AS");
        assert_eq!(boxes[9].label, "SS");
    }
    #[test]
    fn test_hint_boxes_empty_input() {
        let theme = GlyphlowTheme::default();
        let (digits, boxes) = hint_boxes_from_frames(
            frames(0),
            &screen(),
            &theme,
            None,
            &HintKeys::default(),
            200.0,
        );
        assert_eq!(digits, 0);
        assert!(boxes.is_empty());
    }
}
