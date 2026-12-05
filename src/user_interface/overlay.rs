//! The overlay's coordinate space: the screens it spans, the window it lives in,
//! and the flip between AX (top-left) and layer (bottom-left) coordinates.

use crate::util::Frame;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::NSPoint;
use objc2_quartz_core::CALayer;

pub fn get_screen_frames(mtm: MainThreadMarker) -> Vec<Frame> {
    let screens = NSScreen::screens(mtm);
    if screens.len() > 1 && NSScreen::screensHaveSeparateSpaces(mtm) {
        log::error!(
            "Multiple screens with separate spaces is not supported.\nYou can turn it off in System Preferences -> Desktop & Dock -> Mission Control -> Displays have separate Spaces."
        );
    }

    // NOTE: This app mainly works with AX coordinate system.
    // NS frames converted.
    let primary_height = screens
        .firstObject()
        .map(|s| s.frame().size.height)
        .unwrap_or(0.0);

    screens
        .iter()
        .map(|s| {
            let f = s.frame();
            Frame::new(
                f.origin.x,
                primary_height - (f.origin.y + f.size.height),
                f.origin.x + f.size.width,
                primary_height - f.origin.y,
            )
        })
        .collect()
}

pub(super) fn create_overlay_window(mtm: MainThreadMarker) -> Retained<NSWindow> {
    unsafe {
        // A large union frame
        let frame = Frame::union_of_frames(
            &NSScreen::screens(mtm)
                .iter()
                .map(|s| Frame::from_cgrect(&s.frame()))
                .collect::<Vec<_>>(),
        )
        .to_cgrect();

        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        );

        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setIgnoresMouseEvents(true);
        window.setHasShadow(false);

        window.setLevel(i32::MAX as isize);
        // To work across different macOS native workspaces
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        window.makeKeyAndOrderFront(None);

        window
    }
}

pub(super) trait GlyphlowDrawingLayer {
    fn from_window(window: &Retained<NSWindow>) -> Option<Retained<CALayer>>;
}

impl GlyphlowDrawingLayer for CALayer {
    fn from_window(window: &Retained<NSWindow>) -> Option<Retained<CALayer>> {
        let content_view = window.contentView()?;
        content_view.setWantsLayer(true);
        let root_layer = content_view.layer()?;
        Some(root_layer)
    }
}

/// The vertical flip alone: AX y into layer y. A frame edge needs this without
/// the horizontal shift.
pub(super) fn flip_y(y: f64, overlay_frame: &Frame) -> f64 {
    overlay_frame.bottom_right.y - y
}

/// Screen coordinates (top-left origin) into layer coordinates (bottom-left):
/// shift by the overlay origin, then flip the y axis. The overlay is the union of
/// every screen frame, so its origin is not necessarily `(0, 0)`.
pub fn calibrated_origin(x: f64, y: f64, overlay_frame: &Frame) -> NSPoint {
    NSPoint::new(x - overlay_frame.top_left.x, flip_y(y, overlay_frame))
}
#[cfg(test)]
mod calibrated_origin_tests {
    use super::*;
    use rstest::rstest;

    /// The overlay is not always anchored at the origin, so both the shift and
    /// the flip have to be exercised.
    #[rstest]
    // A single 1920x1080 display at the origin: the shift is the identity.
    #[case::top_left_corner(0.0, 0.0, (0.0, 0.0, 1920.0, 1080.0), (0.0, 1080.0))]
    #[case::bottom_right_corner(1920.0, 1080.0, (0.0, 0.0, 1920.0, 1080.0), (1920.0, 0.0))]
    // A display left of the main one: the overlay origin is negative, so the
    // horizontal shift is not the identity either.
    #[case::overlay_offset_to_the_left(-1870.0, 200.0, (-1920.0, 0.0, 0.0, 1080.0), (50.0, 880.0))]
    // An overlay taller than a single screen, e.g. stacked displays.
    #[case::overlay_taller_than_one_screen(100.0, 200.0, (0.0, 0.0, 1920.0, 2160.0), (100.0, 1960.0))]
    fn shifts_then_flips_into_layer_coordinates(
        #[case] x: f64,
        #[case] y: f64,
        #[case] overlay: (f64, f64, f64, f64),
        #[case] expected: (f64, f64),
    ) {
        let overlay = Frame::new(overlay.0, overlay.1, overlay.2, overlay.3);
        let origin = calibrated_origin(x, y, &overlay);
        assert_eq!((origin.x, origin.y), expected);
    }
}
