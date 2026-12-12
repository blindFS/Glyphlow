use super::AppEngine;
use crate::{
    AppSignal,
    ax_element::{ElementKind, SetAttribute, TextChannel, can_set_plain_text_value},
    config::RoleOfInterest,
    util::{TextEdit, text_edits},
};
use accessibility::{AXUIElement, AXUIElementAttributes};
use core_foundation::{base::TCFType, string::CFString};
use std::{borrow::Cow, io};

pub(super) struct EditingSession {
    element: AXUIElement,
    is_electron: bool,
    scope: TextScope,
    synced_file: Option<String>,
}

/// Empty boundaries and no last fragment represent the whole field.
#[derive(Default)]
struct TextScope {
    before: String,
    after: String,
    last_fragment: Option<String>,
}

impl TextScope {
    fn selection(value: &str, mut offset: usize, text: &str) -> Option<Self> {
        let mut start = 0;
        for ch in value.chars() {
            if offset == 0 {
                break;
            }
            offset = offset.checked_sub(ch.len_utf16())?;
            start += ch.len_utf8();
        }
        if offset != 0 {
            return None;
        }
        let (before, rest) = value.split_at(start);
        Some(Self {
            before: before.into(),
            after: rest.strip_prefix(text)?.into(),
            last_fragment: Some(text.into()),
        })
    }

    fn text<'a>(&self, value: &'a str) -> Result<&'a str, &'static str> {
        value
            .strip_prefix(&self.before)
            .and_then(|rest| rest.strip_suffix(&self.after))
            .ok_or("The text surrounding the selection changed in the app.")
    }

    fn observe<'a>(&mut self, value: &'a str) -> Result<&'a str, &'static str> {
        let text = self.text(value)?;
        if let Some(last) = &mut self.last_fragment {
            last.clear();
            last.push_str(text);
        }
        Ok(text)
    }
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

    fn apply(&mut self, desired: &str) -> Result<(), &'static str> {
        let element = &self.element;
        let scope = &mut self.scope;
        let current = read_text(element);
        let fragment = current
            .as_deref()
            .map(|value| scope.text(value))
            .transpose()?;
        if let Some(last) = scope.last_fragment.as_deref()
            && fragment != Some(last)
        {
            return Err("The selected text changed or could not be read.");
        }
        if fragment == Some(desired) {
            return Ok(());
        }
        if !self.is_electron
            && let Some(current) = &current
            && apply_ranged_edits(
                scope,
                current,
                desired,
                element.is_selected_text_settable(),
                || read_text(element),
                |channel, edit| {
                    channel.write(element, edit.location, edit.length, &edit.replacement);
                },
            )?
        {
            return Ok(());
        }

        if !self.is_electron && !can_set_plain_text_value(element) {
            return Err("The app could not apply the editor save while preserving formatting.");
        }
        let replacement = CFString::new(&format!("{}{desired}{}", scope.before, scope.after));
        if current.is_some() && read_text(element) != current {
            return Err("The field changed during editor writeback.");
        }
        element.set_value(replacement.as_CFType()).map_err(|e| {
            log::debug!("AXValue write failed: {e}");
            "The app rejected the editor save."
        })?;
        if current.is_some() {
            let after = read_text(element).ok_or("Could not verify the editor save.")?;
            if scope.observe(&after)? != desired {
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

/// Returns false if both attempts leave the original value unchanged.
fn apply_ranged_edits(
    scope: &mut TextScope,
    current: &str,
    desired: &str,
    prefer_selection: bool,
    mut read: impl FnMut() -> Option<String>,
    mut write: impl FnMut(TextChannel, TextEdit),
) -> Result<bool, &'static str> {
    let mut latest = Cow::Borrowed(current);
    let offset = scope.before.encode_utf16().count() as isize;
    let mut channels = [TextChannel::SelectedText, TextChannel::ReplaceRange];
    if !prefer_selection {
        channels.reverse();
    }
    for channel in channels {
        let fragment = scope.text(&latest)?;
        for mut edit in text_edits(fragment, desired).into_iter().rev() {
            edit.location += offset;
            write(channel, edit);
        }
        let after = read().ok_or("Could not verify the editor save.")?;
        if scope.observe(&after)? == desired {
            return Ok(true);
        }
        // Diff from actual readback in case the first channel partially worked.
        latest = Cow::Owned(after);
    }
    if latest != current {
        return Err("The app applied only part of the editor save.");
    }
    Ok(false)
}

impl AppEngine {
    pub(super) fn update_editing_text(&mut self, file: String) {
        if let Some(session) = &mut self.editing
            && let Err(message) = session.sync(file)
        {
            log::warn!("{message}");
        }
    }

    pub(super) fn edit_field(&mut self, element: AXUIElement, fallback: String) -> io::Result<()> {
        self.focus_on_element(&element);
        let text = read_text(&element).unwrap_or(fallback);
        self.open_editor(&text, Some((element, TextScope::default())))
    }

    pub(super) fn edit_selected_text(&mut self, text: &str) -> io::Result<()> {
        let target = self.selected.as_ref().and_then(|selected| {
            if selected.role() != RoleOfInterest::TextField || !selected.is_source_text() {
                return None;
            }
            let element = selected.element()?;
            let value = read_text(element)?;
            let scope = match &selected.kind {
                ElementKind::TextPiece { context_offset, .. } => {
                    TextScope::selection(&value, *context_offset, text)?
                }
                _ if value == text => TextScope::default(),
                _ => return None,
            };
            self.focus_on_element(element);
            Some((element.clone(), scope))
        });
        self.open_editor(text, target)
    }

    /// Seed the watched file and start a new editor session.
    fn open_editor(
        &mut self,
        text: &str,
        target: Option<(AXUIElement, TextScope)>,
    ) -> io::Result<()> {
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
        self.editing = target.map(|(element, scope)| EditingSession {
            // WARN: The selected field is assumed to belong to the last focused app.
            is_electron: self.last_app_window_info.is_electron,
            element,
            scope,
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
            scope: TextScope::default(),
            synced_file: Some(initial.clone()),
        };
        assert_eq!(session.sync(initial), Ok(()));
    }

    #[test]
    fn selected_text_stays_scoped_through_repeated_saves() {
        let original = "🦀 alpha beta gamma";
        let mut scope = TextScope::selection(original, 9, "beta").unwrap();
        let value = RefCell::new(original.to_owned());

        for text in ["beta", "🌏 longer", "", "beta again"] {
            let current = value.borrow().clone();
            let result = apply_ranged_edits(
                &mut scope,
                &current,
                text,
                true,
                || Some(value.borrow().clone()),
                |_, edit| apply(&mut value.borrow_mut(), edit),
            );
            assert_eq!(result, Ok(true));
            assert_eq!(*value.borrow(), format!("🦀 alpha {text} gamma"));
            assert_eq!(scope.last_fragment.as_deref(), Some(text));
        }
        assert!(TextScope::selection(original, 1, "🦀").is_none());
        assert!(scope.text("🦀 beta again gamma").is_err());
    }

    #[test]
    fn the_second_channel_uses_offsets_from_partial_readback() {
        let original = "alpha middle omega";
        let value = RefCell::new(original.to_owned());
        let result = apply_ranged_edits(
            &mut TextScope::default(),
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
        assert_eq!(result, Ok(true));
        assert_eq!(*value.borrow(), "++alpha middle OMEGA");
    }

    #[test]
    fn no_readback_prevents_replaying_the_edits() {
        let result = apply_ranged_edits(
            &mut TextScope::default(),
            "before",
            "after",
            true,
            || None,
            |channel, _| assert!(matches!(channel, TextChannel::SelectedText)),
        );
        assert!(result.is_err());
    }
}
