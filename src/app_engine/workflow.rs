use super::{AppEngine, drawing::wrong_key_menu_string};
use crate::{
    FilterMode, MenuStyle, Mode,
    ax_element::{CompiledTarget, GetAttribute, SetAttribute, Target},
    config::{CustomTarget, KeyBinding, RoleOfInterest, WorkFlow, WorkFlowAction},
    util::{open_app, open_url, pointer_position},
};
use core_foundation::runloop::{CFRunLoopRunInMode, kCFRunLoopDefaultMode};
use log::Level;
use monio::Button;
use std::time::{Duration, Instant};

/// How long a `WaitFor` poll sleeps between traversals.
const WAIT_FOR_POLL_INTERVAL_IN_MS: u64 = 300;

/// How long a `WaitFor` waits before its first traversal.
const WAIT_FOR_INITIAL_DELAY_IN_MS: u64 = 100;

/// Sleep for `duration` while pumping the main run loop.
///
/// HACK: `OpenApp`'s activation only completes while the main run loop spins.
fn sleep_pumping_run_loop(duration: Duration) {
    let start = Instant::now();
    while let Some(remaining) = duration.checked_sub(start.elapsed()) {
        if remaining.is_zero() {
            break;
        }
        unsafe {
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, remaining.as_secs_f64(), false.into());
        }
    }
}

/// What the queue does after one workflow action.
enum Flow {
    /// Run the next queued action.
    Next,
    /// Run the next queued action, then announce `text` if the queue ends here.
    Finish(&'static str),
    /// Wait for the user; whatever is queued resumes afterwards.
    Wait,
    /// End the run and discard the queue.
    Stop,
}

impl AppEngine {
    /// Whether a workflow can run against the current selection and app.
    ///
    /// Runs for every row of every menu, so it stays free of the formatting
    /// [`Self::workflow_invalid_reason`] does; the two must agree.
    pub(super) fn is_workflow_valid(&self, wf: &WorkFlow) -> bool {
        self.app_id_allows(wf) && self.role_satisfied(wf)
    }

    /// Whether the workflow's `valid_app_ids` restriction admits the focused app.
    /// `None` and an empty list mean every app.
    fn app_id_allows(&self, wf: &WorkFlow) -> bool {
        wf.valid_app_ids
            .as_ref()
            .is_none_or(|ids| ids.is_empty() || ids.contains(&self.last_app_window_info.bundle_id))
    }

    /// Whether the current selection satisfies the workflow's `starting_role`.
    /// See [`RoleOfInterest`] for what the sentinel roles mean.
    fn role_satisfied(&self, wf: &WorkFlow) -> bool {
        match wf.starting_role {
            RoleOfInterest::Any => true,
            RoleOfInterest::Some => self.selected.is_some(),
            RoleOfInterest::Generic => self
                .selected
                .as_ref()
                .is_some_and(|s| s.element().is_some()),
            // Nothing selected is still a window: the dashboard is already on
            // the focused one.
            RoleOfInterest::Window => self
                .selected
                .as_ref()
                .is_none_or(|s| s.role() == RoleOfInterest::Window),
            _ => self
                .selected
                .as_ref()
                .is_some_and(|s| s.element().is_some() && s.role() == wf.starting_role),
        }
    }

    /// Why `wf` cannot run against the current selection, if it cannot.
    fn workflow_invalid_reason(&self, wf: &WorkFlow) -> Option<String> {
        let name = wf.display.trim();
        if !self.app_id_allows(wf) {
            return Some(format!(
                "Workflow `{name}` does not apply to `{}`",
                self.last_app_window_info.bundle_id
            ));
        }
        if self.role_satisfied(wf) {
            return None;
        }
        let current = self
            .selected
            .as_ref()
            .map_or_else(|| "nothing".to_string(), |s| format!("{:?}", s.role()));
        Some(format!(
            "Workflow `{name}` needs a {:?} selection, current selection is {current}",
            wf.starting_role
        ))
    }

    fn simulate_key(&self, action: impl FnOnce()) {
        self.set_simulating_key(true);
        action();
        self.set_simulating_key(false);
    }

    /// `Wait` when the traversal left hints to pick from, `Stop` when it found nothing.
    fn wait_for_pick_or_stop(&self) -> Flow {
        if self.element_cache.cache.is_empty() {
            Flow::Stop
        } else {
            Flow::Wait
        }
    }

    /// Release the keys a `KeyDown` action left held, newest first.
    fn release_held_keys(&mut self) {
        let keys = std::mem::take(&mut self.simulated_keys);
        if keys.is_empty() {
            return;
        }
        self.simulate_key(|| {
            for key in keys.iter().rev() {
                let _ = monio::key_release(*key);
            }
        });
    }

    /// Discard the rest of the running workflow and release its held keys.
    pub(super) fn end_workflow(&mut self) {
        self.pending_workflow_actions.clear();
        self.release_held_keys();
    }

    /// Take the only element a traversal found as the pick, skipping the hints.
    fn take_sole_element(&mut self) -> bool {
        if self.element_cache.cache.len() != 1 {
            return false;
        }
        self.clear_hints();
        self.select(self.element_cache.cache[0].clone());
        true
    }

    /// Compile `ct`, wait for it when `timeout_ms` is set, then activate it:
    /// the sole hit is taken, several are offered as hints.
    fn search_for(&mut self, ct: &CustomTarget, action: &str, timeout_ms: Option<u64>) -> Flow {
        let compiled = match CompiledTarget::new(ct) {
            Ok(compiled) => compiled,
            Err(e) => {
                self.notify_then_deactivate(
                    &format!("Invalid regex in {action} target: {e}"),
                    Level::Error,
                );
                return Flow::Stop;
            }
        };
        let target = Target::Custom(Box::new(compiled));
        if let Some(timeout_ms) = timeout_ms {
            if !self.wait_for_target(&target, timeout_ms) {
                self.notify_then_deactivate(
                    &format!("{action} timed out after {timeout_ms} ms."),
                    Level::Warn,
                );
                return Flow::Stop;
            }
        } else {
            self.activate(target);
        }
        if self.take_sole_element() {
            Flow::Next
        } else {
            self.wait_for_pick_or_stop()
        }
    }

    /// Poll `target` with silent traversals until one finds something or
    /// `timeout_ms` passes. A hit leaves its hints drawn for the caller.
    fn wait_for_target(&mut self, target: &Target, timeout_ms: u64) -> bool {
        let deadline = Instant::now().checked_add(Duration::from_millis(timeout_ms));
        sleep_pumping_run_loop(Duration::from_millis(WAIT_FOR_INITIAL_DELAY_IN_MS));
        loop {
            // `OpenApp` activates on its own schedule, and a menu or popover can
            // change the front window between polls, so refresh every round.
            if self.refresh_front_window_silent() && self.run_traversal(target.clone(), false) {
                self.set_mode(Mode::Filtering(FilterMode::Generic));
                return true;
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                return false;
            }
            sleep_pumping_run_loop(Duration::from_millis(WAIT_FOR_POLL_INTERVAL_IN_MS));
        }
    }

    /// Run one workflow action and say what the queue does next.
    fn execute_workflow_action(&mut self, act: &WorkFlowAction) -> Flow {
        // An earlier step may have moved the front window (`Press`, `KeyCombo`),
        // so whatever works on the window has to look it up again.
        if act.reads_front_window() {
            self.refresh_front_window();
        }

        let key_down = |kb: &KeyBinding| {
            for k in kb.keys.iter() {
                let _ = monio::key_press(*k);
                std::thread::sleep(Duration::from_millis(Self::KEY_OP_INTERVAL_IN_MS));
            }
        };

        let key_up = |kb: &KeyBinding| {
            for k in kb.keys.iter().rev() {
                let _ = monio::key_release(*k);
            }
        };

        match act {
            WorkFlowAction::Repeat(n, actions) => {
                for round in 0..*n {
                    for (step, action) in actions.iter().enumerate() {
                        let queued_before = self.pending_workflow_actions.len();
                        match self.execute_workflow_action(action) {
                            Flow::Next | Flow::Finish(_) => (),
                            Flow::Stop => return Flow::Stop,
                            Flow::Wait => {
                                // Whatever the inner action queued belongs ahead
                                // of the rest of this round and the rounds after.
                                let at = self.pending_workflow_actions.len() - queued_before;
                                let rounds_left = *n - round - 1;
                                let rest = actions[step + 1..].iter().cloned().chain(
                                    (rounds_left > 0).then(|| {
                                        WorkFlowAction::Repeat(rounds_left, actions.clone())
                                    }),
                                );
                                for (offset, action) in rest.enumerate() {
                                    self.pending_workflow_actions.insert(at + offset, action);
                                }
                                return Flow::Wait;
                            }
                        }
                    }
                }
                return Flow::Next;
            }
            WorkFlowAction::GlyphlowMenu => {
                match self.selected.as_ref() {
                    Some(eoi) => self.show_element_menu(eoi.role()),
                    None => self.draw_dashboard(),
                }
                return Flow::Stop;
            }
            WorkFlowAction::Sleep(ms) => {
                sleep_pumping_run_loop(Duration::from_millis(*ms));
                return Flow::Next;
            }
            WorkFlowAction::SearchFor(ct) => return self.search_for(ct, "SearchFor", None),
            WorkFlowAction::WaitFor(ct, timeout_ms) => {
                return self.search_for(ct, "WaitFor", Some(*timeout_ms));
            }
            WorkFlowAction::Activate(target) => {
                self.activate(target.clone());
                return self.wait_for_pick_or_stop();
            }
            WorkFlowAction::OpenApp(bundle_id) => {
                if let Err(e) = open_app(bundle_id) {
                    self.notify_then_deactivate(&e, Level::Error);
                    return Flow::Stop;
                }
                log::debug!("Opened app `{bundle_id}`");
                return Flow::Next;
            }
            WorkFlowAction::OpenUrl(url) => {
                if let Err(e) = open_url(url) {
                    self.notify_then_deactivate(&e, Level::Error);
                    return Flow::Stop;
                }
                log::debug!("Opened URL `{url}`");
                return Flow::Next;
            }
            WorkFlowAction::ReadClipboard => {
                self.read_clipboard();
                // The text action menu takes over; the queue ends here.
                return Flow::Stop;
            }
            WorkFlowAction::ScreenShot => {
                if self.take_screenshot() {
                    return Flow::Finish("Screenshot copied to clipboard.");
                }
                self.notify_then_deactivate("Failed to take screenshot.", Level::Error);
                return Flow::Stop;
            }
            WorkFlowAction::Move(x, y) => {
                self.move_mouse_with_trail(*x, *y);
                return Flow::Next;
            }
            WorkFlowAction::GridMove => {
                self.start_grid_session(false);
                // The queue resumes when Enter accepts a cell.
                return Flow::Wait;
            }
            WorkFlowAction::GridDrag => {
                self.start_grid_session(true);
                // The queue resumes when Enter accepts a cell and the drag ends.
                return Flow::Wait;
            }
            WorkFlowAction::KeyCombo(kb) => {
                self.simulate_key(|| {
                    key_down(kb);
                    key_up(kb);
                });
                return Flow::Next;
            }
            WorkFlowAction::KeyDown(kb) => {
                self.simulate_key(|| key_down(kb));
                self.simulated_keys.extend(kb.keys.iter().copied());
                return Flow::Next;
            }
            WorkFlowAction::KeyUp(kb) => {
                self.simulate_key(|| key_up(kb));
                self.simulated_keys.retain(|k| !kb.keys.contains(k));
                return Flow::Next;
            }
            _ => (),
        }

        // Clicks do not need a selection: with nothing selected they land
        // wherever the pointer already is.
        if let Some(button) = match act {
            WorkFlowAction::Click => Some(self.click_modifiers.button()),
            WorkFlowAction::RightClick => Some(Button::Right),
            WorkFlowAction::MiddleClick => Some(Button::Middle),
            _ => None,
        } {
            let Some((x, y)) = self
                .selected
                .as_ref()
                .map(|s| s.frame.center())
                .or_else(pointer_position)
            else {
                self.notify_then_deactivate(
                    &format!("Cannot read the pointer position for {act:?}"),
                    Level::Error,
                );
                return Flow::Stop;
            };
            self.simulate_click_with_modifiers(x, y, button);
            return Flow::Next;
        }

        let Some(selected) = self.selected.as_ref() else {
            self.notify_then_deactivate(
                &format!("Running a workflow action with no element selected. {act:?}"),
                Level::Error,
            );
            return Flow::Stop;
        };

        let (x, y) = selected.frame.center();
        if matches!(act, WorkFlowAction::Hover) {
            self.move_mouse_with_trail(x, y);
            return Flow::Next;
        }

        let Some(element) = selected.element() else {
            self.notify_then_deactivate(
                &format!("Running a workflow action with no accessibility element. {act:?}"),
                Level::Error,
            );
            return Flow::Stop;
        };

        let context = &selected.context;
        let role = selected.role();

        match act {
            WorkFlowAction::Focus => {
                self.focus_on_element(element);
            }
            WorkFlowAction::Press => {
                self.press_on_element(element, &role, (x, y));
            }
            WorkFlowAction::ShowMenu => {
                self.right_click_menu_on_element(element, (x, y));
            }
            WorkFlowAction::GoParent => {
                let flag = self.select_parent();
                if flag {
                    self.target = Target::ChildElement;
                }
            }
            WorkFlowAction::Debug => {
                let mut info = element.inspect(&self.last_app_window_info.bundle_id);
                if let Some((x, y)) = pointer_position() {
                    info.push_styled("Mouse Pos", MenuStyle::Header)
                        .push(&format!(": x: {x}, y: {y}\n"));
                }
                self.set_mode(Mode::WaitAndDeactivate);
                self.notify_styled(info, Level::Debug);
                return Flow::Stop;
            }
            WorkFlowAction::Select => {
                let len = context
                    .as_ref()
                    .map(|txt| txt.encode_utf16().count())
                    .unwrap_or(0) as isize;
                // A split piece keeps its offset into the source element's text;
                // anything else starts at the beginning.
                element.set_selected_range(selected.context_offset() as isize, len);
            }
            _ => (),
        }
        Flow::Next
    }

    pub(super) fn execute_pending_workflow_actions(&mut self) {
        let mut finish = None;
        while let Some(act) = self.pending_workflow_actions.pop_front() {
            match self.execute_workflow_action(&act) {
                Flow::Next => finish = None,
                Flow::Finish(text) => finish = Some(text),
                Flow::Wait => return,
                Flow::Stop => {
                    self.end_workflow();
                    return;
                }
            }
        }
        match finish {
            Some(text) => self.notify_then_deactivate(text, Level::Info),
            None => self.notify_then_deactivate("Done", Level::Trace),
        }
    }

    /// End an interaction a workflow was waiting on: carry on with the rest of
    /// the queue, or deactivate when nothing is left.
    pub(super) fn resume_or_deactivate(&mut self) {
        if self.pending_workflow_actions.is_empty() {
            self.deactivate();
        } else {
            self.drawer.clear();
            self.execute_pending_workflow_actions();
        }
    }

    pub(super) fn resume_or_notify_deactivate(&mut self, text: &str) {
        if self.pending_workflow_actions.is_empty() {
            self.notify_then_deactivate(text, Level::Info);
        } else {
            self.drawer.clear();
            self.execute_pending_workflow_actions();
        }
    }

    pub(super) fn execute_workflow(&mut self, idx: usize) {
        let workflow = self
            .config
            .workflows
            .get(idx)
            .expect("Internal Error: workflow index out of bounds.");

        if self.is_workflow_valid(workflow) {
            for act in workflow.actions.iter().rev() {
                self.pending_workflow_actions.push_front(act.clone());
            }
            self.execute_pending_workflow_actions();
        } else {
            self.draw_menu(&wrong_key_menu_string());
        }
    }

    /// Run a workflow addressed by (a fragment of) its display name.
    ///
    /// When only its `starting_role` blocks it, the elements matching that role
    /// are offered for picking and the workflow runs on whichever gets picked —
    /// the same machinery as `SearchFor`: a custom target plus queued actions.
    pub(super) fn run_workflow_by_name(&mut self, name: &str) {
        let Some(idx) = self.config.find_workflow(name) else {
            let msg = format!(
                "No workflow matches `{name}`. You can check available ones with `glyphlow-cli workflow list`."
            );
            self.notify_then_deactivate(&msg, Level::Error);
            return;
        };

        if self.is_workflow_valid(&self.config.workflows[idx]) {
            self.pending_workflow_actions = self.config.workflows[idx].actions.clone().into();
            self.execute_pending_workflow_actions();
            return;
        }

        // An app restriction is a hard no; only a role mismatch is recoverable
        // by letting the user pick an element.
        let recoverable = self.app_id_allows(&self.config.workflows[idx]);
        let role_target = custom_target_for_role(self.config.workflows[idx].starting_role);

        if recoverable
            && let Some(ct) = role_target
            && let Ok(compiled) = CompiledTarget::new(&ct)
        {
            self.pending_workflow_actions = self.config.workflows[idx].actions.clone().into();
            self.activate(Target::Custom(Box::new(compiled)));
            // Unambiguous pick: skip the hints and run straight away.
            if self.take_sole_element() {
                self.execute_pending_workflow_actions();
            }
            return;
        }

        if let Some(reason) = self.workflow_invalid_reason(&self.config.workflows[idx]) {
            self.notify_then_deactivate(&reason, Level::Error);
        }
    }
}

/// A [`CustomTarget`] matching the accessibility roles behind a workflow's
/// `starting_role`, used to offer the right elements for picking.
fn custom_target_for_role(role: RoleOfInterest) -> Option<CustomTarget> {
    let role = match role {
        RoleOfInterest::Button => "button",
        RoleOfInterest::CheckBox => "checkbox",
        RoleOfInterest::Image => "image",
        RoleOfInterest::MenuItem => "menuitem",
        RoleOfInterest::ScrollBar => "scrollbar",
        RoleOfInterest::StaticText => "statictext|heading",
        RoleOfInterest::TextField => "textfield|textarea|combobox",
        RoleOfInterest::Cell => "cell",
        RoleOfInterest::Window => "window",
        _ => return None,
    };
    Some(CustomTarget {
        role: role.to_string(),
        ..Default::default()
    })
}
