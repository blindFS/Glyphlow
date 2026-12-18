use super::AppEngine;
use crate::{
    AppSignal,
    ax_element::{ElementKind, SetAttribute, TextChannel},
    config::RoleOfInterest,
    util::{TextEdit, text_edits},
};
use accessibility::{AXUIElement, AXUIElementAttributes};
use core_foundation::{base::TCFType, string::CFString};
use std::{borrow::Cow, io};

pub(super) struct EditingSession {
    element: AXUIElement,
    is_electron: bool,
    synced_file: Option<String>,
}

impl EditingSession {
    fn sync(&mut self, file: String) -> Result<(), &'static str> {
        // The watcher also reports our initial write and duplicate events.
        if self.synced_file.as_deref() == Some(file.as_str()) {
            return Ok(());
        }
        self.synced_file = None;
        self.apply(file.trim_end_matches('\n'))?;
        self.synced_file = Some(file);
        Ok(())
    }

    fn apply(&self, desired: &str) -> Result<(), &'static str> {
        let element = &self.element;
        let current = read_text(element);
        if current.as_deref() == Some(desired) {
            return Ok(());
        }
        if !self.is_electron {
            return apply_ranged_edits(
                current
                    .as_deref()
                    .ok_or("Could not read the editor field.")?,
                desired,
                element.is_selected_text_settable(),
                || read_text(element),
                |channel, edit| {
                    channel.write(element, edit.location, edit.length, &edit.replacement);
                },
            );
        }

        element
            .set_value(CFString::new(desired).as_CFType())
            .inspect_err(|e| log::debug!("AXValue write failed: {e}"))
            .map_err(|_| "The app rejected the editor save.")?;
        if current.is_some() {
            let after = read_text(element).ok_or("Could not verify the editor save.")?;
            if after != desired {
                return Err("The app did not apply the editor save in full.");
            }
        }
        Ok(())
    }
}

fn read_text(element: &AXUIElement) -> Option<String> {
    element
        .value()
        .ok()
        .and_then(|value| value.downcast::<CFString>())
        .map(|value| value.to_string())
}

fn apply_ranged_edits(
    current: &str,
    desired: &str,
    prefer_selection: bool,
    mut read: impl FnMut() -> Option<String>,
    mut write: impl FnMut(TextChannel, TextEdit),
) -> Result<(), &'static str> {
    let mut latest = Cow::Borrowed(current);
    let mut channels = [TextChannel::SelectedText, TextChannel::ReplaceRange];
    if !prefer_selection {
        channels.reverse();
    }
    for channel in channels {
        for edit in text_edits(&latest, desired).into_iter().rev() {
            write(channel, edit);
        }
        let after = read().ok_or("Could not verify the editor save.")?;
        if after == desired {
            return Ok(());
        }
        // Diff from actual readback in case the first channel partially worked.
        latest = Cow::Owned(after);
    }
    Err(if latest == current {
        "The app did not apply the editor save through either ranged write."
    } else {
        "The app applied only part of the editor save."
    })
}

impl AppEngine {
    pub(super) fn update_editing_text(&mut self, file: String) {
        if let Some(session) = &mut self.editing {
            let _ = session
                .sync(file)
                .inspect_err(|message| log::warn!("{message}"));
        }
    }

    pub(super) fn edit_field(&mut self, element: AXUIElement, fallback: String) -> io::Result<()> {
        self.focus_on_element(&element);
        let text = read_text(&element).unwrap_or(fallback);
        self.open_editor(&text, Some(element))
    }

    pub(super) fn edit_selected_text(&mut self, text: &str) -> io::Result<()> {
        let target = self.selected.as_ref().and_then(|selected| {
            let ElementKind::Standard {
                role: RoleOfInterest::TextField,
                element,
            } = &selected.kind
            else {
                return None;
            };
            let element = &element.0;
            if read_text(element).as_deref() != Some(text) {
                return None;
            }
            self.focus_on_element(element);
            Some(element.clone())
        });
        self.open_editor(text, target)
    }

    /// Seed the watched file and start a new editor session.
    fn open_editor(&mut self, text: &str, target: Option<AXUIElement>) -> io::Result<()> {
        let editor = self.config.editor.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "No external editor is configured")
        })?;
        let temp_fp = self.temp_file.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Editor file path is not UTF-8")
        })?;

        // A new launch reuses the watched file. Retire the previous target
        // before writing any text that could be mistaken for a save to it.
        self.editing = None;
        std::fs::write(&self.temp_file, text)?;
        let args = editor
            .args
            .iter()
            .map(|arg| arg.replace("{glyphlow_temp_file}", temp_fp));
        let mut child = std::process::Command::new(&editor.command)
            .args(args)
            .spawn()?;
        self.editing = target.map(|element| EditingSession {
            // WARN: The selected field is assumed to belong to the last focused app.
            is_electron: self.last_app_window_info.is_electron,
            element,
            synced_file: Some(text.into()),
        });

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn apply(value: &mut String, edit: TextEdit) {
        let mut units: Vec<_> = value.encode_utf16().collect();
        let start = edit.location as usize;
        let end = start + edit.length as usize;
        units.splice(start..end, edit.replacement.encode_utf16());
        *value = String::from_utf16(&units).unwrap();
    }

    #[test]
    fn opening_the_editor_does_not_sync_its_initial_file() {
        let initial = "beta\n".to_owned();
        let mut session = EditingSession {
            element: AXUIElement::system_wide(),
            is_electron: true,
            synced_file: Some(initial.clone()),
        };
        assert_eq!(session.sync(initial), Ok(()));
    }

    #[test]
    fn ignored_ranged_writes_report_failure() {
        let result =
            apply_ranged_edits("before", "after", true, || Some("before".into()), |_, _| {});
        assert!(result.is_err());
    }

    #[test]
    fn the_second_channel_uses_offsets_from_partial_readback() {
        let original = "alpha middle omega";
        let value = RefCell::new(original.to_owned());
        let result = apply_ranged_edits(
            original,
            "++alpha middle OMEGA",
            true,
            || Some(value.borrow().clone()),
            |channel, edit| match channel {
                TextChannel::SelectedText if edit.location == 0 => {
                    apply(&mut value.borrow_mut(), edit);
                }
                TextChannel::SelectedText => {}
                TextChannel::ReplaceRange => {
                    assert_eq!(edit.location, 15);
                    apply(&mut value.borrow_mut(), edit);
                }
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(*value.borrow(), "++alpha middle OMEGA");
    }

    #[test]
    fn no_readback_prevents_replaying_the_edits() {
        let result = apply_ranged_edits(
            "before",
            "after",
            true,
            || None,
            |channel, _| assert!(matches!(channel, TextChannel::SelectedText)),
        );
        assert!(result.is_err());
    }
}
