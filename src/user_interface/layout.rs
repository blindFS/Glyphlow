//! Where a hint box goes: measuring its label, placing it inside the overlay,
//! and keeping its triangle pointed at the element.
//!
//! These are `impl HintBox` blocks rather than free functions so call sites keep
//! reading `hb.set_label(..)` / `hb.refresh(..)`.

use super::{HintBox, calibrated_origin};
use crate::config::GlyphlowTheme;
use crate::util::{Frame, estimate_frame_for_text};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::CGSize;
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{NSPoint, NSRect, NSSize};

impl HintBox {
    /// Replaces the label and lays the box out to match.
    ///
    /// This is the only way a box's size changes, which is what lets every later
    /// [`Self::refresh`] skip measuring. Call it once the position is final: the
    /// layout moves the layer, and a later move restarts the animation.
    pub fn set_label(
        &mut self,
        label: String,
        overlay_frame: &Frame,
        theme: &GlyphlowTheme,
        font: &NSFont,
    ) {
        self.label = label;
        self.layout(overlay_frame, theme, font);
    }
    /// Size of the triangle pointing from the box at the element.
    fn geometry(font: &NSFont) -> (f64, f64) {
        let font_size = font.pointSize();
        (font_size / 2.0, font_size / 2.0) // (width, height)
    }
    /// Where to put the box so it stays inside `overlay_frame`, plus how far it
    /// had to be nudged to get there — the triangle needs that to keep pointing
    /// at the element.
    fn calculate_origin(
        &self,
        box_size: CGSize,
        overlay_frame: &Frame,
        tri_height: f64,
    ) -> (NSPoint, f64, f64) {
        let (box_width, box_height) = (box_size.width, box_size.height);
        let (o_x, o_y) = (self.x - box_width / 2.0, self.y + tri_height + box_height);
        let o_x_move = o_x
            .min(overlay_frame.bottom_right.x - box_width)
            .max(overlay_frame.top_left.x);
        let o_y_move = o_y
            .max(overlay_frame.top_left.y)
            .min(overlay_frame.bottom_right.y);
        (
            calibrated_origin(o_x_move, o_y_move, overlay_frame),
            o_x - o_x_move,
            o_y - o_y_move,
        )
    }
    fn create_triangle_path(
        &self,
        tri_width: f64,
        tri_height: f64,
        x_offset: f64,
        y_offset: f64,
    ) -> Retained<CGMutablePath> {
        let path = CGMutablePath::new();
        unsafe {
            CGMutablePath::move_to_point(Some(&path), std::ptr::null(), 0.0, 0.0);
            CGMutablePath::add_line_to_point(
                Some(&path),
                std::ptr::null(),
                tri_width / 2.0 - self.delta.0 + x_offset,
                tri_height + self.delta.1 - y_offset,
            );
            CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), tri_width, 0.0);
        }
        CGMutablePath::close_subpath(Some(&path));
        path.into()
    }
    /// Measure the label and place the box. The size cannot be derived from the
    /// digit count — a `W` is wider than an `I` — so this runs wherever the
    /// label changes, and never on a redraw.
    pub(super) fn layout(&self, overlay_frame: &Frame, theme: &GlyphlowTheme, font: &NSFont) {
        let attr_string = self.attributed_string(0, theme, font);
        let (text_size, _) = estimate_frame_for_text(
            &attr_string,
            (f64::MAX, f64::MAX), // No constraints for label
        );

        let margin = theme.hint_margin_size as f64;
        self.text_layer
            .setFrame(NSRect::new(NSPoint::new(margin, margin), text_size));

        let box_size = CGSize::new(
            text_size.width + (margin * 2.0),
            text_size.height + (margin * 2.0),
        );
        self.place_box(box_size, overlay_frame, font);
    }
    /// Puts the box at the origin `box_size` gives it, and redraws its triangle.
    fn place_box(&self, box_size: CGSize, overlay_frame: &Frame, font: &NSFont) {
        let (tri_width, tri_height) = Self::geometry(font);
        let (origin, x_offset, y_offset) =
            self.calculate_origin(box_size, overlay_frame, tri_height);

        self.box_layer.setFrame(NSRect::new(origin, box_size));
        self.tri_layer.setFrame(NSRect::new(
            NSPoint::new((box_size.width - tri_width) / 2.0, box_size.height),
            NSSize::new(tri_width, tri_height),
        ));

        let path = self.create_triangle_path(tri_width, tri_height, x_offset, y_offset);
        self.tri_layer.setPath(Some(&path));
    }
    /// Follows the box when collision resolution has moved it.
    ///
    /// A resize needs no handling here: the label's size only changes through
    /// [`Self::set_label`], which lays the box out again on the spot.
    fn update_position(&self, screen_frame: &Frame, font: &NSFont) {
        if self.delta == (0.0, 0.0) {
            return;
        }
        self.place_box(self.box_layer.frame().size, screen_frame, font);
    }
    /// Re-render the text at `prefix_len`, then follow the box if it moved.
    pub fn refresh(
        &self,
        prefix_len: usize,
        screen_frame: &Frame,
        theme: &GlyphlowTheme,
        font: &NSFont,
    ) {
        self.render(prefix_len, theme, font);
        self.update_position(screen_frame, font);
        if prefix_len > 0
            && let Some(frame_layer) = &self.frame_layer
        {
            frame_layer.setOpacity(1.0);
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use rstest::rstest;

    fn screen() -> Frame {
        Frame::new(0.0, 0.0, 1000.0, 1000.0)
    }

    /// Widening `C` -> `CA` re-lays the box out, and the settle pass that follows
    /// must leave it exactly where the relabel put it. Pins the half of the
    /// animation-restart contract that lives in `HintBox`.
    #[rstest]
    #[case::undisturbed(0.0, 0.0)]
    #[case::shifted_by_collision_resolution(5.0, -3.0)]
    fn relabelling_settles_the_box_where_the_settle_pass_expects_it(
        #[case] dx: f64,
        #[case] dy: f64,
    ) {
        let theme = GlyphlowTheme::default();
        let screen = screen();
        let mut hb = HintBox::new(
            0,
            "C".to_string(),
            300.0,
            300.0,
            Frame::new(280.0, 280.0, 320.0, 320.0),
            None,
        );

        hb.set_label("C".to_string(), &screen, &theme, &theme.hint_font);
        let narrow = hb.box_layer.frame();

        // Collision resolution has already run, so the box's final position is in
        // `x` / `y` / `delta` before the label widens.
        hb.x += dx;
        hb.y += dy;
        hb.delta = (dx, dy);

        hb.set_label("CA".to_string(), &screen, &theme, &theme.hint_font);
        let settled = hb.box_layer.frame();

        // What `finalize_hints` -> `refresh` -> `update_position` does afterwards.
        hb.update_position(&screen, &theme.hint_font);

        assert!(
            settled.size.width > narrow.size.width,
            "a two-character label must widen the box"
        );
        assert_eq!(
            hb.box_layer.frame(),
            settled,
            "the settle pass moved a box the relabel had already placed"
        );
    }
}
