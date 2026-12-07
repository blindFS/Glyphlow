use super::AppEngine;
use crate::{
    AppSignal,
    ax_element::{SetAttribute, TextChannel},
    util::text_edits,
};
use accessibility::{AXUIElement, AXUIElementAttributes};
use core_foundation::{base::TCFType, string::CFString};
use std::borrow::Cow;

impl AppEngine {
    /// Rewrite changed spans to keep formatting; Electron gets a whole-value write.
    pub(super) fn update_editing_text(&mut self, new_text: String) {
        let Some(ele) = self.editing.as_ref().and_then(|eoi| eoi.element()).cloned() else {
            return;
        };
        let current = ele.value().ok().and_then(|v| v.downcast::<CFString>());
        if current.as_ref().is_some_and(|s| *s == new_text.as_str()) {
            return;
        }
        // Electron ignores both ranged primitives, so it keeps the old
        // whole-value write; an unreadable AXValue ends up there too.
        let incremental = !self.last_app_window_info.is_electron;
        let Some(current) = current.filter(|_| incremental) else {
            if let Err(e) = ele.set_value(CFString::new(&new_text).as_CFType()) {
                log::warn!("Failed to set the text of focused element: {ele:?}\n Error: {e}");
                self.editing = None;
            }
            return;
        };

        Self::apply_ranged_edits(&ele, current, &new_text);
    }

    /// Try both ranged primitives until one actually changes the text. A
    /// whole-value write here would drop every formatting run.
    fn apply_ranged_edits(ele: &AXUIElement, current: CFString, new_text: &str) {
        // `Cow` borrows the CFString's buffer unless it was UTF-16.
        let edits = text_edits(&Cow::from(&current), new_text);
        // Settability only picks the order; an inconclusive readback must not
        // apply the same edits twice through the other channel.
        let first = if ele.is_selected_text_settable() {
            TextChannel::SelectedText
        } else {
            TextChannel::ReplaceRange
        };
        for channel in [first, first.other()] {
            for edit in edits.iter().rev() {
                channel.write(ele, edit.location, edit.length, &edit.replacement);
            }
            let Some(after) = ele.value().ok().and_then(|v| v.downcast::<CFString>()) else {
                log::warn!("Could not read back the edited text; leaving it as-is.");
                return;
            };
            if after != current {
                return;
            }
        }
        log::warn!("Ranged text edits were not applied; leaving the text untouched.");
    }

    /// Write `text` to the temp file and launch the editor on it.
    ///
    /// `{glyphlow_temp_file}` in the configured args is replaced with that path.
    pub(super) fn open_editor(&self, text: &str) -> Result<(), Box<dyn std::error::Error>> {
        let editor = self
            .config
            .editor
            .as_ref()
            .expect("Internal Error: No editor set.");

        let _ = std::fs::write(&self.temp_file, text);
        let temp_fp = self
            .temp_file
            .to_str()
            .unwrap_or_else(|| panic!("Failed to get temp file path for {:?}.", self.temp_file));

        let args = editor
            .args
            .iter()
            .map(|arg| arg.replace("{glyphlow_temp_file}", temp_fp));
        let mut child = std::process::Command::new(&editor.command)
            .args(args)
            .spawn()?;

        let sender = self.signal_sender.clone();
        std::thread::spawn(move || {
            if let Err(e) = child.wait() {
                log::error!("Editor failed to run: {e}");
            }
            let _ = sender.blocking_send(AppSignal::DeActivate);
        });
        Ok(())
    }
}
