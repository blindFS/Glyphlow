use crate::{
    AppSignal, KeyState, Mode,
    action::{OCRResult, WordPicker},
    ax_element::{ElementCache, ElementOfInterest, Target},
    config::{AppOverride, GlyphlowConfig, WorkFlowAction},
    user_interface::{HintBox, UIDrawer, get_screen_frames},
    util::{AppWindowInfo, Frame},
};
use monio::Key;
use objc2::MainThreadMarker;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc::Sender;

use click::ClickModifiers;
use editing::EditingSession;
use grid::GridSession;
use selection::MultiSelection;

mod click;
mod drawing;
mod editing;
mod filtering;
mod grid;
mod interaction;
mod lifecycle;
mod menu;
mod selection;
mod workflow;

/// Send `signal` after `millis`, for a follow-up the engine schedules rather
/// than waits for.
async fn delay<T>(sender: Sender<T>, signal: T, millis: u64) {
    tokio::time::sleep(std::time::Duration::from_millis(millis)).await;
    let _ = sender.send(signal).await;
}

/// The server's whole runtime state: the picked element, the drawing layers, the
/// loaded config and everything derived from the last traversal.
pub struct AppEngine {
    pub(super) state: Arc<Mutex<Mode>>,
    pub(super) key_state: Arc<Mutex<KeyState>>,
    pub(super) element_cache: ElementCache,
    pub(super) ocr_cache: Option<OCRResult>,
    pub(super) word_picker: Option<WordPicker>,
    pub(super) hint_boxes: Vec<HintBox>,
    pub(super) hint_prefix: String,
    /// The keys typed into the menu that is up, in order.
    pub(super) menu_prefix: String,
    pub(super) is_searching: bool,
    pub(super) search_prefix: String,
    pub(super) search_targets: Vec<String>,
    pub(super) search_debounce_counter: usize,
    pub(super) overlay_frame: Frame,
    pub(super) drawer: UIDrawer,
    /// Which elements of interest to look for
    pub(super) target: Target,
    pub(super) config: GlyphlowConfig,
    /// The global values the focused app displaced, to be put back on switch.
    pub(super) config_displaced: Option<AppOverride>,
    pub(super) hint_width: u32,
    pub(super) selected: Option<ElementOfInterest>,
    /// Keep the editor's writeback target while other Glyphlow actions run.
    editing: Option<EditingSession>,
    /// For editing element text values
    pub(super) temp_file: PathBuf,
    pub(super) signal_sender: Sender<AppSignal>,
    /// Special treatment for Electron based apps.
    /// Like simulate mouse clicking instead of `element.press()`
    pub(super) last_app_window_info: AppWindowInfo,
    multi_selection: MultiSelection,
    pub(super) click_modifiers: ClickModifiers,
    /// Actions of a workflow that is waiting for the user to pick an element.
    pub(super) pending_workflow_actions: VecDeque<WorkFlowAction>,
    /// Keys synthesized with `KeyDown` that have not been released yet.
    pub(super) simulated_keys: Vec<Key>,
    /// The recursive grid, while one is up.
    pub(super) grid: Option<GridSession>,
}

impl AppEngine {
    pub fn new(
        state: Arc<Mutex<Mode>>,
        key_state: Arc<Mutex<KeyState>>,
        config: GlyphlowConfig,
        temp_file: PathBuf,
        signal_sender: Sender<AppSignal>,
    ) -> Self {
        let mtm = MainThreadMarker::new().expect("Not on main thread");
        let screen_frames = get_screen_frames(mtm);
        let overlay_frame = Frame::union_of_frames(&screen_frames);
        let drawer = UIDrawer::new(screen_frames, overlay_frame, mtm, &config.theme);

        Self {
            state,
            key_state,
            element_cache: ElementCache::new(
                config.element_min_width as f64,
                config.element_min_height as f64,
                config.image_min_size as f64,
            ),
            ocr_cache: None,
            word_picker: None,
            hint_boxes: vec![],
            hint_prefix: String::new(),
            menu_prefix: String::new(),
            is_searching: false,
            search_prefix: String::new(),
            search_targets: vec![],
            target: Target::default(),
            hint_width: 0,
            overlay_frame,
            drawer,
            config_displaced: None,
            config,
            signal_sender,
            search_debounce_counter: 0,
            selected: None,
            editing: None,
            temp_file,
            last_app_window_info: AppWindowInfo::default(overlay_frame),
            multi_selection: MultiSelection::default(),
            click_modifiers: ClickModifiers::default(),
            pending_workflow_actions: VecDeque::new(),
            simulated_keys: vec![],
            grid: None,
        }
    }

    pub async fn handle_signal(&mut self, signal: AppSignal) {
        match signal {
            AppSignal::Activate(target) => {
                let auto_advance =
                    matches!(target, Target::Scrollable | Target::Editable | Target::Edit);
                self.activate(target);
                if auto_advance {
                    self.press_sole_hint();
                }
            }
            AppSignal::DeActivate => {
                self.deactivate();
            }
            AppSignal::MenuKey(key_char) => self.menu_key(key_char),
            AppSignal::MenuBackspace => self.menu_backspace(),
            AppSignal::OpenDashboard => self.draw_dashboard(),
            AppSignal::RunWorkFlow(idx) => {
                self.drawer.clear_menus();
                self.execute_workflow(idx);
            }
            AppSignal::RunWorkFlowByName(name) => {
                self.drawer.clear_menus();
                self.run_workflow_by_name(&name);
            }
            AppSignal::ScrollAction(sa) => {
                if self.check_mode(Mode::DictionaryScrolling) {
                    if !self.scale_scroll_distance(sa) {
                        self.drawer.scroll_menu(sa, self.config.scroll_distance);
                    }
                } else {
                    self.perform_scroll_action(sa);
                }
            }
            AppSignal::TextAction(ta) => self.perform_text_action(ta),
            AppSignal::ToggleModifier(key) => self.toggle_modifier(key),
            AppSignal::GridKey(key) => self.grid_step(key),
            AppSignal::GridAccept => self.accept_grid(),
            AppSignal::GridBack => self.grid_back(),
            AppSignal::HintFilter(key_char, mode) => {
                self.filter_by_hint(key_char, mode);
            }
            AppSignal::SearchFilter(key_char, mode) => {
                self.filter_by_search(key_char, mode);
            }
            AppSignal::SearchDebounce(id, mode) => {
                if self.is_searching && id == self.search_debounce_counter {
                    self.check_filtering(mode);
                }
            }
            AppSignal::StartSearch => {
                if self.is_searching {
                    return;
                }
                self.is_searching = true;
                self.drawer.draw_search_bar(&self.search_prefix, true);
                if self.word_picker.is_some() {
                    self.draw_word_picker();
                } else {
                    self.build_search_targets();
                }
            }
            AppSignal::FinishSearch(mode) => {
                self.is_searching = false;
                self.search_debounce_counter = 0;
                self.set_mode(Mode::Filtering(mode));
                if self.word_picker.is_some() {
                    self.drawer.hide_search_bar();
                } else {
                    self.drawer.clear_menus();
                }
                self.check_filtering(mode);
            }
            AppSignal::ActOnEnter => {
                if self.target == Target::ChildElement {
                    self.clear_cache();
                    self.draw_dashboard();
                } else {
                    self.refresh_front_window();
                    self.activate(self.target.clone());
                }
            }
            AppSignal::FrameOCR => {
                if let Some(ElementOfInterest { frame, .. }) = self.selected.as_ref() {
                    self.target = Target::ImageOCR;
                    self.perform_ocr_on_frame(*frame);
                } else {
                    self.activate(Target::ImageOCR);
                }
            }
            AppSignal::FileUpdate(pb) => self.handle_file_update(pb),
            AppSignal::ClearNotification(id) => {
                if self.check_mode(Mode::WaitAndDeactivate) {
                    self.deactivate();
                } else {
                    self.drawer.clear_notification(id);
                }
            }
        }
    }
}
