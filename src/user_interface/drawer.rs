use super::SHADOW_OPACITY;
use super::menu_string::{MenuString, MenuStyle, dimmed};
use super::overlay::{GlyphlowDrawingLayer, calibrated_origin, create_overlay_window, flip_y};
use crate::{
    ScrollAction,
    config::GlyphlowTheme,
    util::{
        Frame, apply_line_spacing, estimate_frame_for_text, format_fixed_width, shrink_font_size,
    },
};
use objc2::{
    AnyThread, MainThreadMarker,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::{NSFont, NSFontAttributeName, NSForegroundColorAttributeName};
use objc2_core_foundation::CGSize;
use objc2_foundation::{
    NSAttributedString, NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use objc2_quartz_core::{CALayer, CATextLayer, CATransaction};
use std::cell::Cell;
use std::ops::Range;

/// Runs `body` with Core Animation actions disabled, so its layer changes take
/// effect on the next frame instead of animating.
///
/// The pair must not be split: a stray `begin` leaves the transaction open for
/// every later change on the thread.
macro_rules! without_animations {
    ($($body:tt)*) => {{
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        $($body)*
        CATransaction::commit();
    }};
}

pub(crate) use without_animations;

struct Drawn {
    /// In UTF-16 units, as `NSAttributedString` counts them.
    spans: Vec<(Range<usize>, MenuStyle)>,
    screen_frame: Frame,
    overlay_frame: Frame,
}

struct Menu {
    container: Retained<CALayer>,
    text_layer: Retained<CATextLayer>,
    menu_string: Retained<NSMutableAttributedString>,
    drawn: Cell<Option<Drawn>>,
}

const BORDER_WIDTH: f64 = 2.0;
const MIN_FONT_SIZE: f64 = 10.0;
const SEARCH_BAR_WIDTH: usize = 10;
/// The menu's share of the shadow: it widens the spread and drops the offset, but
/// keeps the opacity every other overlay uses.
const MENU_SHADOW_RADIUS: f64 = 6.0;
const MENU_SHADOW_OFFSET_Y: f64 = -3.0;
/// Kept off the text layer's width so its widest line never sits exactly on the
/// wrap boundary, where CoreText's own rounding can break the line.
const TEXT_WIDTH_SLACK: f64 = 1.0;

impl Menu {
    fn new(theme: &GlyphlowTheme) -> Self {
        autoreleasepool(|_| {
            let text_layer = CATextLayer::new();
            text_layer.setContentsScale(2.0);
            text_layer.setWrapped(true);

            let container = CALayer::new();
            container.setBorderWidth(BORDER_WIDTH);
            container.setShadowOpacity(SHADOW_OPACITY);
            container.setShadowRadius(MENU_SHADOW_RADIUS);
            container.setShadowOffset(CGSize::new(0.0, MENU_SHADOW_OFFSET_Y));
            container.addSublayer(&text_layer);
            container.setZPosition(1.0);
            container.setHidden(true);

            // Init mutable attributed string, need a dummy place holder to keep attributes
            let ns_string = NSString::from_str("n");
            let attr_string = NSMutableAttributedString::initWithString(
                NSMutableAttributedString::alloc(),
                &ns_string,
            );
            let menu = Self {
                container,
                text_layer,
                menu_string: attr_string,
                drawn: Cell::new(None),
            };

            menu.load_theme(theme);
            menu
        })
    }

    fn free(&self) {
        self.text_layer.removeFromSuperlayer();
        self.container.removeFromSuperlayer();
    }

    /// Drop the text and its attributes, so a hidden menu does not keep a large
    /// dictionary entry and its rendered backing store alive.
    fn clear_content(&self) {
        self.drawn.set(None);
        unsafe { self.text_layer.setString(None) };
        let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        self.text_layer.setFrame(zero);
        self.container.setFrame(zero);
        self.menu_string
            .setAttributedString(&NSAttributedString::new());
    }

    fn load_theme(&self, theme: &GlyphlowTheme) {
        self.container.setBorderColor(Some(&theme.menu_fg_color));
        self.container
            .setBackgroundColor(Some(&theme.menu_bg_color));
        self.container.setShadowColor(Some(&theme.shadow_color));
        self.container
            .setCornerRadius(theme.menu_margin_size as f64);
        // The spans hold the colours they were painted in, so a new theme has to
        // be painted over the whole string again.
        self.drawn.set(None);
    }

    fn initialize_string_attributes(&self, theme: &GlyphlowTheme) {
        let full_range = NSRange::new(0, self.menu_string.length());

        unsafe {
            self.menu_string.addAttribute_value_range(
                NSForegroundColorAttributeName,
                theme.menu_fg_color.as_ref(),
                full_range,
            );

            let font = &theme.menu_font;
            self.menu_string
                .addAttribute_value_range(NSFontAttributeName, font, full_range);

            apply_line_spacing(&self.menu_string, full_range);
        }
    }

    /// Shrink the font if the text does not fit `screen_frame`.
    fn fitted_text_size(&self, screen_frame: &Frame, theme: &GlyphlowTheme) -> CGSize {
        let (width, height) = screen_frame.size();
        let (size, visible_len) = estimate_frame_for_text(&self.menu_string, (f64::MAX, f64::MAX));
        let shrinkage = (width / size.width)
            .min(height / size.height)
            .min(visible_len as f64 / self.menu_string.length() as f64);
        let font = &theme.menu_font;

        // NOTE: if estimated size is too large, reduce font size and re-estimate
        if let Some(font_size) = shrink_font_size(shrinkage, font.pointSize(), MIN_FONT_SIZE) {
            unsafe {
                self.menu_string.addAttribute_value_range(
                    NSFontAttributeName,
                    &NSFont::fontWithName_size(&font.fontName(), font_size)
                        .expect("Failed to resize font."),
                    NSRange::new(0, self.menu_string.length()),
                )
            };
            estimate_frame_for_text(&self.menu_string, (width, height)).0
        } else {
            size
        }
    }

    fn resize_and_show(
        &self,
        size: CGSize,
        screen_frame: &Frame,
        overlay_frame: &Frame,
        theme: &GlyphlowTheme,
    ) {
        let text_width = size.width + TEXT_WIDTH_SLACK;
        let margin = theme.menu_margin_size as f64;
        let box_width = text_width + (margin * 2.0);
        let box_height = size.height + (margin * 2.0);

        let (c_x, c_y) = screen_frame.center();
        let (o_x, o_y) = (c_x - box_width / 2.0, c_y + box_height / 2.0);

        let o_x_move = o_x
            .min(screen_frame.bottom_right.x - box_width)
            .max(screen_frame.top_left.x);
        let o_y_move = o_y.max(screen_frame.top_left.y + box_height);
        let origin = calibrated_origin(o_x_move, o_y_move, overlay_frame);

        self.container
            .setFrame(NSRect::new(origin, NSSize::new(box_width, box_height)));
        self.text_layer.setFrame(NSRect::new(
            NSPoint::new(margin, margin), // Positioned exactly at margin
            NSSize::new(text_width, size.height),
        ));

        self.refresh_text();
        self.container.setHidden(false);
    }

    fn refresh_text(&self) {
        unsafe {
            self.text_layer.setString(Some(&self.menu_string));
        }
    }

    fn draw(
        &self,
        menu: &MenuString,
        screen_frame: &Frame,
        overlay_frame: &Frame,
        theme: &GlyphlowTheme,
    ) {
        autoreleasepool(|_| {
            let spans = menu.spans.clone();
            let previous = self.drawn.take().filter(|drawn| {
                // While the layer still holds this text, laid out for these frames,
                // only the colours can have changed: the string, the base attributes
                // and the measured size are all still in place.
                let laid_out = self
                    .menu_string
                    .string()
                    .isEqualToString(&NSString::from_str(&menu.text));
                laid_out
                    && drawn.screen_frame == *screen_frame
                    && drawn.overlay_frame == *overlay_frame
            });

            let Some(mut previous) = previous else {
                let ns_string = NSString::from_str(&menu.text);
                self.menu_string.mutableString().setString(&ns_string);
                self.initialize_string_attributes(theme);
                self.restyle(theme, &spans, &[]);
                let size = self.fitted_text_size(screen_frame, theme);
                self.resize_and_show(size, screen_frame, overlay_frame, theme);
                self.drawn.set(Some(Drawn {
                    spans,
                    screen_frame: *screen_frame,
                    overlay_frame: *overlay_frame,
                }));
                return;
            };

            if self.restyle(theme, &spans, &previous.spans) {
                self.refresh_text();
            }
            // The frame is the one already in place, but the menu may have been
            // hidden since it was drawn.
            self.show();
            previous.spans = spans;
            self.drawn.set(Some(previous));
        })
    }

    /// Repaint the spans whose style differs from `previous`, and return whether
    /// anything was repainted.
    fn restyle(
        &self,
        theme: &GlyphlowTheme,
        spans: &[(Range<usize>, MenuStyle)],
        previous: &[(Range<usize>, MenuStyle)],
    ) -> bool {
        let plan = restyle_plan(previous, spans);
        if plan.is_empty() {
            return false;
        }

        unsafe {
            self.menu_string.beginEditing();
            let dim = dimmed(&theme.menu_fg_color);
            for (range, style) in plan {
                let fg = style
                    .map(|s| s.colors(theme, &dim))
                    .unwrap_or(&theme.menu_fg_color);
                let range = NSRange::new(range.start, range.end - range.start);
                self.menu_string.addAttribute_value_range(
                    NSForegroundColorAttributeName,
                    fg.as_ref(),
                    range,
                );
            }
            self.menu_string.endEditing();
        }
        true
    }

    /// Draw `attr_string` at its own font size so long entries can scroll.
    fn draw_attributed_string(
        &self,
        attr_string: Retained<NSMutableAttributedString>,
        screen_frame: &Frame,
        overlay_frame: &Frame,
        theme: &GlyphlowTheme,
    ) {
        autoreleasepool(|_| {
            // The whole string is replaced, so nothing from the last draw can be
            // reused.
            self.drawn.set(None);
            self.menu_string.setAttributedString(&attr_string);
            let (size, _) = estimate_frame_for_text(&self.menu_string, (f64::MAX, f64::MAX));
            self.resize_and_show(size, screen_frame, overlay_frame, theme);
        })
    }

    fn hide(&self) {
        self.container.setHidden(true);
    }

    fn show(&self) {
        self.container.setHidden(false);
    }
}

pub struct UIDrawer {
    pub root: Retained<CALayer>,
    pub current_screen_frame: Frame,
    /// Large enough frame to cover all screen frames
    pub(super) overlay_frame: Frame,
    pub(super) screen_frames: Vec<Frame>,
    /// Useful for notification clearing
    notifications: Vec<(usize, Menu)>,
    next_notification_id: usize,
    frame_layer: Retained<CALayer>,
    selected_frame: Cell<Option<Frame>>,
    selection_anchor: Cell<Option<Frame>>,
    menu: Menu,
    search_bar: Menu,
}

impl UIDrawer {
    pub fn new(
        screen_frames: Vec<Frame>,
        overlay_frame: Frame,
        mtm: MainThreadMarker,
        theme: &GlyphlowTheme,
    ) -> Self {
        let ns_window = create_overlay_window(mtm);
        let root = CALayer::from_window(&ns_window).expect("Failed to get root layer of window.");

        let menu = Menu::new(theme);
        let search_bar = Menu::new(theme);
        let current_screen_frame = screen_frames.first().cloned().unwrap_or_default();
        let (x, y) = current_screen_frame.center();
        let middle = calibrated_origin(x, y, &overlay_frame);
        let middle_rect = NSRect::new(middle, NSSize::new(0.0, 0.0));
        menu.container.setFrame(middle_rect);

        let frame_layer = CALayer::new();
        frame_layer.setBorderWidth(BORDER_WIDTH);
        frame_layer.setBorderColor(Some(&theme.hint_bg_color));
        frame_layer.setZPosition(-1.0);
        frame_layer.setHidden(true);
        frame_layer.setFrame(middle_rect);
        root.addSublayer(&frame_layer);

        let dummy_text = format!("/{}", "_".repeat(SEARCH_BAR_WIDTH));
        search_bar.draw(
            &MenuString::from(dummy_text.as_str()),
            &current_screen_frame,
            &overlay_frame,
            theme,
        );
        search_bar.hide();

        root.addSublayer(&menu.container);
        root.addSublayer(&search_bar.container);

        Self {
            root,
            current_screen_frame,
            overlay_frame,
            screen_frames,
            notifications: vec![],
            next_notification_id: 0,
            frame_layer,
            selected_frame: Cell::new(None),
            selection_anchor: Cell::new(None),
            menu,
            search_bar,
        }
    }

    pub fn select_screen_frame(&mut self, window_frame: &Frame) {
        if let Some(sf) = self
            .screen_frames
            .iter()
            .max_by_key(|f| f.intersect(window_frame).map(|f| f.area().to_bits()))
        {
            self.current_screen_frame = *sf;
        }
    }

    pub fn reload_theme(&mut self, new_theme: &GlyphlowTheme) {
        self.frame_layer
            .setBorderColor(Some(&new_theme.hint_bg_color));
        self.menu.load_theme(new_theme);
        self.search_bar.load_theme(new_theme);
    }

    pub fn draw_menu(&self, msg: &MenuString, theme: &GlyphlowTheme) {
        self.menu
            .draw(msg, &self.current_screen_frame, &self.overlay_frame, theme);
        self.reposition_notifications();
    }

    pub fn hide_search_bar(&self) {
        self.search_bar.hide();
    }

    pub fn draw_search_bar(&self, prefix: &str, init: bool) {
        let msg = format!("/{}", format_fixed_width(prefix, SEARCH_BAR_WIDTH));
        autoreleasepool(|_| {
            if init {
                without_animations! {
                    self.reposition_search_bar();
                }
                self.search_bar.show();
            }

            // Disable animation to improve responsiveness
            without_animations! {
                let ns_string = NSString::from_str(&msg);
                self.search_bar
                    .menu_string
                    .mutableString()
                    .setString(&ns_string);
                self.search_bar.refresh_text();
            }
        });
    }

    fn reposition_search_bar(&self) {
        if self.menu.container.isHidden() {
            let (x, y) = self.current_screen_frame.center();
            self.search_bar
                .container
                .setPosition(calibrated_origin(x, y, &self.overlay_frame));
            return;
        }
        let menu_frame = self.menu.container.frame();
        let search_frame = self.search_bar.container.frame();
        let search_height = search_frame.size.height;
        let y = if menu_frame.size.height + search_height > self.current_screen_frame.size().1 {
            menu_frame.origin.y + menu_frame.size.height - search_height
        } else {
            menu_frame.origin.y + menu_frame.size.height
        };
        let origin = NSPoint::new(menu_frame.origin.x, y);
        self.search_bar
            .container
            .setFrame(NSRect::new(origin, search_frame.size));
    }

    /// Keep notifications below the main menu, or inside it sharing its bottom
    /// edge when the screen leaves no room below.
    fn reposition_notifications(&self) {
        if self.menu.container.isHidden() || self.notifications.is_empty() {
            return;
        }

        let menu_bottom = self.menu.container.frame().origin.y;
        let screen_bottom = flip_y(
            self.current_screen_frame.bottom_right.y,
            &self.overlay_frame,
        );
        // A menu taller than the screen has no on-screen bottom edge to share.
        let bottom_edge = menu_bottom.max(screen_bottom);

        for (_, notification) in &self.notifications {
            let frame = notification.container.frame();
            let below = bottom_edge - frame.size.height;
            let y = if below >= screen_bottom {
                below
            } else {
                bottom_edge
            };
            // `resize_and_show` already clamped x to the screen.
            notification
                .container
                .setFrame(NSRect::new(NSPoint::new(frame.origin.x, y), frame.size));
        }
    }

    /// Draw `attr_string` in the scrollable menu.
    pub fn draw_attributed_string(
        &self,
        theme: &GlyphlowTheme,
        attr_string: Retained<NSMutableAttributedString>,
    ) {
        self.menu.draw_attributed_string(
            attr_string,
            &self.current_screen_frame,
            &self.overlay_frame,
            theme,
        );
        self.reposition_notifications();
    }

    pub fn draw_frame(&self, frame: &Frame) {
        self.selected_frame.set(Some(*frame));
        self.update_selection_frame();
    }

    /// Show the anchor in place of the current selection while the range is open.
    pub(crate) fn show_selection_anchor(&self, frame: Option<&Frame>) {
        self.selection_anchor.set(frame.copied());
        self.update_selection_frame();
    }

    fn update_selection_frame(&self) {
        // Moving the same layer lets Core Animation carry the outline between picks.
        let frame = self.selection_anchor.get().or(self.selected_frame.get());
        if let Some(frame) = frame {
            let origin =
                calibrated_origin(frame.top_left.x, frame.bottom_right.y, &self.overlay_frame);
            let (w, h) = frame.size();
            self.frame_layer
                .setFrame(NSRect::new(origin, NSSize::new(w, h)));
        }
        self.frame_layer.setHidden(frame.is_none());
    }

    pub fn notify(&mut self, theme: &GlyphlowTheme, msg: &MenuString) -> usize {
        let id = self.next_notification_id;
        self.next_notification_id += 1;
        let nl = Menu::new(theme);
        self.root.addSublayer(&nl.container);
        nl.draw(msg, &self.current_screen_frame, &self.overlay_frame, theme);
        self.notifications.push((id, nl));
        self.reposition_notifications();
        id
    }

    pub fn clear_notification(&mut self, id: usize) {
        if let Some(pos) = self.notifications.iter().position(|(nid, _)| *nid == id) {
            let (_, nl) = self.notifications.remove(pos);
            nl.free();
            CATransaction::flush();
        }
    }

    pub fn clear_notifications(&mut self) {
        for (_, nl) in self.notifications.iter() {
            nl.free();
        }
        self.notifications.clear();
    }

    pub fn clear_menus(&mut self) {
        self.menu.hide();
        self.search_bar.hide();
        self.clear_notifications();
    }

    pub fn clear_menus_instant(&mut self) {
        without_animations! {
            self.menu.hide();
            self.search_bar.hide();
            self.clear_notifications();
        }
        CATransaction::flush();
    }

    pub fn clear(&mut self) {
        without_animations! {
            self.menu.clear_content();
            self.menu.hide();
            self.search_bar.hide();
            self.selected_frame.set(None);
            self.selection_anchor.set(None);
            self.update_selection_frame();
            self.clear_notifications();
        }
        CATransaction::flush();
    }

    pub fn scroll_menu(&self, sa: ScrollAction, scroll_distance: f64) {
        let frame = self.menu.container.frame();
        let box_height = frame.size.height;
        let screen_height = self.current_screen_frame.size().1;
        if box_height <= screen_height {
            return;
        }

        let screen_top_cocoa_y = flip_y(self.current_screen_frame.top_left.y, &self.overlay_frame);
        let screen_bottom_cocoa_y = flip_y(
            self.current_screen_frame.bottom_right.y,
            &self.overlay_frame,
        );

        let initial_y = screen_top_cocoa_y - box_height;
        let bottom_y = screen_bottom_cocoa_y;

        let step = screen_height * scroll_distance;
        let y = frame.origin.y;
        let y = match sa {
            ScrollAction::DownRight => y + step,
            ScrollAction::UpLeft => y - step,
            ScrollAction::Top => initial_y,
            ScrollAction::Bottom => bottom_y,
            _ => y,
        };

        let new_y = y.clamp(initial_y, bottom_y);
        let mut new_frame = frame;
        new_frame.origin.y = new_y;

        self.menu.container.setFrame(new_frame);
        CATransaction::flush();
    }
}

/// The ranges of `spans` to repaint, with the style to paint them in; `None`
/// puts a range back to the string's foreground colour.
///
/// Only a run whose style differs on its two sides is emitted, which is what
/// keeps a redraw proportional to what changed.
fn restyle_plan(
    previous: &[(Range<usize>, MenuStyle)],
    spans: &[(Range<usize>, MenuStyle)],
) -> Vec<(Range<usize>, Option<MenuStyle>)> {
    if previous == spans {
        return Vec::new();
    }

    let mut boundaries: Vec<usize> = previous
        .iter()
        .chain(spans)
        .flat_map(|(span, _)| [span.start, span.end])
        .collect();
    boundaries.sort_unstable();
    boundaries.dedup();

    let (mut old, mut new) = (0, 0);
    let mut plan = Vec::new();
    for window in boundaries.windows(2) {
        let (start, end) = (window[0], window[1]);
        let before = style_at(previous, &mut old, start);
        let after = style_at(spans, &mut new, start);
        if before != after {
            plan.push((start..end, after));
        }
    }
    plan
}

/// The style covering `at` in a sorted, disjoint span list, advancing `cursor`
/// past every span that ends before it.
///
/// Amortized constant only if the caller asks for ascending positions, so each
/// span is skipped once and the cursor never rewinds.
fn style_at(
    spans: &[(Range<usize>, MenuStyle)],
    cursor: &mut usize,
    at: usize,
) -> Option<MenuStyle> {
    while spans.get(*cursor).is_some_and(|s| s.0.end <= at) {
        *cursor += 1;
    }
    spans.get(*cursor).filter(|s| s.0.start <= at).map(|s| s.1)
}

#[cfg(test)]
mod restyle_plan_tests {
    use super::*;
    use rstest::rstest;

    /// Cases cover the early return, the first pass, a dropped span and a
    /// changed style; `None` means "back to the foreground colour".
    #[rstest]
    // The same list twice: the early return, and the common redraw that changes no
    // styling at all.
    #[case::identical_lists_are_no_work(
        vec![(0..3, MenuStyle::Key)],
        vec![(0..3, MenuStyle::Key)],
        vec![]
    )]
    #[case::two_empty_lists_are_no_work(vec![], vec![], vec![])]
    // The first pass: nothing painted yet, so each span is a run and the gaps
    // between spans are not boundaries and stay untouched.
    #[case::first_pass_paints_only_the_spans(
        vec![],
        vec![(2..5, MenuStyle::Key)],
        vec![(2..5, Some(MenuStyle::Key))]
    )]
    #[case::first_pass_leaves_the_gaps_alone(
        vec![],
        vec![(0..2, MenuStyle::Key), (4..6, MenuStyle::Dim)],
        vec![(0..2, Some(MenuStyle::Key)), (4..6, Some(MenuStyle::Dim))]
    )]
    // Losing every span puts each former span back to the foreground colour.
    #[case::dropping_a_span_returns_it_to_the_foreground(
        vec![(2..5, MenuStyle::Key)],
        vec![],
        vec![(2..5, None)]
    )]
    // A style that changed over the same range is repainted whole.
    #[case::a_changed_style_repaints_its_whole_run(
        vec![(2..5, MenuStyle::Key)],
        vec![(2..5, MenuStyle::Dim)],
        vec![(2..5, Some(MenuStyle::Dim))]
    )]
    // Only the run that disagrees is emitted; the identical neighbours are not.
    #[case::unchanged_neighbours_are_not_repainted(
        vec![(0..2, MenuStyle::Key), (2..4, MenuStyle::Key), (4..6, MenuStyle::Key)],
        vec![(0..2, MenuStyle::Key), (2..4, MenuStyle::Dim), (4..6, MenuStyle::Key)],
        vec![(2..4, Some(MenuStyle::Dim))]
    )]
    // Splitting one span in two repaints only the half whose style differs.
    #[case::splitting_a_span_repaints_only_the_half_that_changed(
        vec![(0..4, MenuStyle::Key)],
        vec![(0..2, MenuStyle::Key), (2..4, MenuStyle::Dim)],
        vec![(2..4, Some(MenuStyle::Dim))]
    )]
    // Merging two spans repaints only the second, which takes on the first's style.
    #[case::merging_two_spans_repaints_only_the_second(
        vec![(0..2, MenuStyle::Key), (2..4, MenuStyle::Dim)],
        vec![(0..4, MenuStyle::Key)],
        vec![(2..4, Some(MenuStyle::Key))]
    )]
    // A narrower span inside a wider one returns both sides to the foreground.
    #[case::a_narrower_span_leaves_both_sides_unstyled(
        vec![(0..6, MenuStyle::Key)],
        vec![(2..4, MenuStyle::Dim)],
        vec![(0..2, None), (2..4, Some(MenuStyle::Dim)), (4..6, None)]
    )]
    // The same styles, split differently: `previous != spans`, but no run
    // disagrees, so the plan is empty rather than a repaint of the whole range.
    #[case::a_repartition_with_unchanged_styles_is_no_work(
        vec![(0..4, MenuStyle::Key)],
        vec![(0..1, MenuStyle::Key), (1..4, MenuStyle::Key)],
        vec![]
    )]
    // Touching spans: the run starting exactly at 2 belongs to the second span,
    // because a span covers `start..end` half-open.
    #[case::touching_spans_swap_styles(
        vec![(0..2, MenuStyle::Key), (2..4, MenuStyle::Dim)],
        vec![(0..2, MenuStyle::Dim), (2..4, MenuStyle::Key)],
        vec![(0..2, Some(MenuStyle::Dim)), (2..4, Some(MenuStyle::Key))]
    )]
    // Spans that moved: the old offsets lose their style and the new ones gain it,
    // interleaved in one ascending plan.
    #[case::moved_spans_unstyle_the_old_offsets(
        vec![(0..2, MenuStyle::Key), (6..8, MenuStyle::Dim)],
        vec![(2..4, MenuStyle::Key), (4..6, MenuStyle::Dim)],
        vec![
            (0..2, None),
            (2..4, Some(MenuStyle::Key)),
            (4..6, Some(MenuStyle::Dim)),
            (6..8, None),
        ]
    )]
    fn repaints_only_the_runs_whose_style_changed(
        #[case] previous: Vec<(Range<usize>, MenuStyle)>,
        #[case] spans: Vec<(Range<usize>, MenuStyle)>,
        #[case] expected: Vec<(Range<usize>, Option<MenuStyle>)>,
    ) {
        assert_eq!(restyle_plan(&previous, &spans), expected);
    }
}

#[cfg(test)]
mod clear_content_tests {
    use super::*;

    #[test]
    fn clearing_drops_the_text_and_shrinks_the_layers() {
        let menu = Menu::new(&GlyphlowTheme::default());
        let text = NSString::from_str("a long dictionary entry");
        menu.menu_string.mutableString().setString(&text);
        unsafe { menu.text_layer.setString(Some(&menu.menu_string)) };

        menu.clear_content();

        assert_eq!(menu.menu_string.length(), 0);
        assert!(menu.text_layer.string().is_none());
        assert_eq!(menu.text_layer.frame().size.height, 0.0);
        assert_eq!(menu.container.frame().size.width, 0.0);
    }
}
