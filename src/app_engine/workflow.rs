use super::{
    AppEngine,
    drawing::{VisibleHints, wrong_key_menu_string},
};
use crate::{
    ax_element::{CompiledTarget, GetAttribute, SetAttribute, Target},
    config::{CustomTarget, KeyBinding, RoleOfInterest, WorkFlow, WorkFlowAction},
    util::open_app,
};
use log::Level;
use monio::Button;
use std::time::Duration;

impl AppEngine {
    /// Whether a workflow can run against the current selection and app.
    ///
    /// Runs for every row of every menu, so it stays free of the formatting
    /// [`Self::workflow_invalid_reason`] does; the two must agree.
    pub(super) fn is_workflow_valid(&self, wf: &WorkFlow) -> bool {
        self.app_id_allows(wf) && self.role_satisfied(wf)
    }

    /// Whether the workflow's `valid_app_ids` restriction admits the focused app.
    /// `None` means every app.
    fn app_id_allows(&self, wf: &WorkFlow) -> bool {
        !wf.valid_app_ids.as_ref().is_some_and(|ids| {
            ids.iter()
                .all(|id| *id != self.last_app_window_info.bundle_id)
        })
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
            .map(|s| format!("{:?}", s.role()))
            .unwrap_or_else(|| "nothing".to_string());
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

    /// Run one workflow action; returns `true` when the queue should stop.
    fn execute_workflow_action(&mut self, act: &WorkFlowAction) -> bool {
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
                        if self.execute_workflow_action(action) {
                            // The round stopped mid-way: resume with what is left
                            // of it, then the rounds after it.
                            let rounds_left = *n - round - 1;
                            if rounds_left > 0 {
                                let repeat = WorkFlowAction::Repeat(rounds_left, actions.clone());
                                self.pending_workflow_actions.push_front(repeat);
                            }
                            for rest in actions[step + 1..].iter().rev() {
                                self.pending_workflow_actions.push_front(rest.clone());
                            }
                            return true;
                        }
                    }
                }
                return false;
            }
            WorkFlowAction::GlyphlowMenu => {
                match self.selected.as_ref() {
                    Some(eoi) => self.show_element_menu(eoi.role()),
                    None => self.draw_dashboard(),
                }
                // HACK: break the loop so the notification will be kept,
                // basically `GlyphlowMenu` should be a terminal op
                self.pending_workflow_actions.clear();
                return true;
            }
            WorkFlowAction::Sleep(ms) => {
                std::thread::sleep(Duration::from_millis(*ms));
                return false;
            }
            WorkFlowAction::SearchFor(ct) => {
                match CompiledTarget::new(ct) {
                    Ok(compiled) => self.activate(Target::Custom(Box::new(compiled))),
                    Err(e) => {
                        log::error!("Invalid regex in SearchFor target: {e}");
                        return true;
                    }
                };

                // A FollowHint right after is consumed here, never run standalone.
                if let Some(WorkFlowAction::FollowHint(hint)) =
                    self.pending_workflow_actions.front()
                {
                    self.hint_prefix = hint.trim().to_ascii_uppercase();
                    self.pending_workflow_actions.pop_front();
                };

                match self.update_hints() {
                    VisibleHints::One(idx) => self.take_element_hint(idx),
                    VisibleHints::None if !self.hint_prefix.is_empty() => self
                        .notify_then_deactivate(
                            &format!(
                                "No custom search target matches hint `{}`",
                                self.hint_prefix
                            ),
                            Level::Error,
                        ),
                    _ => (),
                }
                return true;
            }
            WorkFlowAction::FollowHint(_) => {
                self.notify_then_deactivate(
                    "FollowHint must directly follow SearchFor",
                    Level::Warn,
                );
                return true;
            }
            WorkFlowAction::Activate(target) => {
                self.activate(target.clone());
                // The queue resumes
                return true;
            }
            WorkFlowAction::OpenApp(bundle_id) => {
                if let Err(e) = open_app(bundle_id) {
                    self.notify_then_deactivate(&e, Level::Error);
                    return true;
                }
                log::debug!("Opened app `{bundle_id}`");
                return false;
            }
            WorkFlowAction::ReadClipboard => {
                self.read_clipboard();
                // The text action menu takes over from here.
                return true;
            }
            WorkFlowAction::ScreenShot => {
                self.take_screenshot();
                // `take_screenshot` finishes the run: it either deactivates or
                // carries on with the rest of the queue.
                return true;
            }
            WorkFlowAction::Move(x, y) => {
                self.move_mouse_with_trail(*x, *y);
                return false;
            }
            WorkFlowAction::GridMove => {
                self.start_grid_session(false);
                // The queue resumes when Enter accepts a cell.
                return true;
            }
            WorkFlowAction::GridDrag => {
                self.start_grid_session(true);
                // The queue resumes when Enter accepts a cell and the drag ends.
                return true;
            }
            WorkFlowAction::KeyCombo(kb) => {
                self.simulate_key(|| {
                    key_down(kb);
                    key_up(kb);
                });
                return false;
            }
            WorkFlowAction::KeyDown(kb) => {
                self.simulate_key(|| key_down(kb));
                return false;
            }
            WorkFlowAction::KeyUp(kb) => {
                self.simulate_key(|| key_up(kb));
                return false;
            }
            _ => (),
        }

        let Some(selected) = self.selected.as_ref() else {
            self.notify_then_deactivate(
                &format!("Running a workflow action with no element selected. {act:?}"),
                Level::Error,
            );
            return true;
        };

        let (x, y) = selected.frame.center();
        match act {
            WorkFlowAction::Hover => {
                self.move_mouse_with_trail(x, y);
                return false;
            }
            WorkFlowAction::Click => {
                self.simulate_click_with_modifiers(x, y, self.click_modifiers.button());
                return false;
            }
            WorkFlowAction::RightClick => {
                self.simulate_click_with_modifiers(x, y, Button::Right);
                return false;
            }
            WorkFlowAction::MiddleClick => {
                self.simulate_click_with_modifiers(x, y, Button::Middle);
                return false;
            }
            _ => (),
        }

        let Some(element) = selected.element() else {
            self.notify_then_deactivate(
                &format!("Running a workflow action with no accessibility element. {act:?}"),
                Level::Error,
            );
            return true;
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
                let info = element.inspect(&self.last_app_window_info.bundle_id);
                self.notify_styled(info, Level::Debug);
                // HACK: break the loop so the notification will be kept,
                // basically `Debug` should be a terminal op
                self.pending_workflow_actions.clear();
                return true;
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
        false
    }

    pub(super) fn execute_pending_workflow_actions(&mut self) {
        while let Some(act) = self.pending_workflow_actions.pop_front() {
            if self.execute_workflow_action(&act) {
                return;
            };
        }
        self.notify_then_deactivate("Done", Level::Trace);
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
            if self.element_cache.cache.len() == 1 {
                self.clear_hints();
                self.select(self.element_cache.cache[0].clone());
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
