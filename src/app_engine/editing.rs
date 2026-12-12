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
    selection: Option<SelectionSpan>,
    synced_file: Option<String>,
}

/// The surrounding text anchors this selection across saves, including when a
/// save changes the selection's length or leaves it empty.
struct SelectionSpan {
    before: String,
    current: String,
    after: String,
    offset: isize,
}

impl SelectionSpan {
    fn new(value: &str, offset: usize, selected: &str) -> Option<Self> {
        let mut start = 0;
        let mut remaining = offset;
        for ch in value.chars() {
            if remaining == 0 {
                break;
            }
            remaining = remaining.checked_sub(ch.len_utf16())?;
            start += ch.len_utf8();
        }
        if remaining != 0 {
            return None;
        }
        let (before, tail) = value.split_at(start);
        Some(Self {
            before: before.into(),
            current: selected.into(),
            after: tail.strip_prefix(selected)?.into(),
            offset: offset as isize,
        })
    }

    fn text_in<'a>(&self, value: &'a str) -> Result<&'a str, &'static str> {
        value
            .strip_prefix(&self.before)
            .and_then(|tail| tail.strip_suffix(&self.after))
            .ok_or(
                "The source text changed outside the selection. Reopen the editor from the field.",
            )
    }
}

impl EditingSession {
    fn sync(&mut self, file: String) -> Result<(), &'static str> {
        // The file watcher also sees our initial write and can report the same
        // editor save more than once.
        if self.synced_file.as_deref() == Some(&file) {
            return Ok(());
        }
        self.synced_file = None;
        self.write_text(file.trim_end_matches('\n'))?;
        self.synced_file = Some(file);
        Ok(())
    }

    fn write_text(&mut self, text: &str) -> Result<(), &'static str> {
        let element = &self.element;
        let current = read_text(element);
        let scope = self.selection.as_mut();
        if let Some(span) = scope.as_ref() {
            let value = current
                .as_deref()
                .ok_or("Could not read the selected field.")?;
            if span.text_in(value)? != span.current {
                return Err(
                    "The selected text changed in the app. Reopen the editor from the field.",
                );
            }
        }

        if !self.is_electron
            && let Some(value) = &current
        {
            let first = if element.is_selected_text_settable() {
                TextChannel::SelectedText
            } else {
                TextChannel::ReplaceRange
            };
            match apply_ranged_edits(
                scope,
                value,
                text,
                first,
                || read_text(element),
                |channel, edit| {
                    channel.write(element, edit.location, edit.length, &edit.replacement);
                },
            )? {
                RangedOutcome::Complete => return Ok(()),
                RangedOutcome::Partial => {
                    return Err("The app applied only part of the editor save.");
                }
                RangedOutcome::NoChange => {}
            }
        }

        if !self.is_electron && !can_set_plain_text_value(element) {
            return Err("The app could not apply the editor save while preserving formatting.");
        }
        let scope = self.selection.as_mut();
        let replacement = match &scope {
            Some(span) => CFString::new(&format!("{}{text}{}", span.before, span.after)),
            None => CFString::new(text),
        };
        if current.as_deref().is_some_and(|value| replacement == value) {
            return Ok(());
        }
        if current.is_some() && read_text(element) != current {
            return Err("The field changed during writeback. Save again to retry.");
        }
        element.set_value(replacement.as_CFType()).map_err(|e| {
            log::debug!("AXValue write failed: {e}");
            "The app rejected the editor save."
        })?;
        if current.is_some() {
            let after = read_text(element).ok_or("Could not verify the editor save.")?;
            if let Some(span) = scope {
                span.current = span.text_in(&after)?.to_owned();
            }
            if replacement != after.as_str() {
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

#[derive(Debug, PartialEq, Eq)]
enum RangedOutcome {
    Complete,
    NoChange,
    Partial,
}

fn apply_ranged_edits(
    mut scope: Option<&mut SelectionSpan>,
    current: &str,
    desired: &str,
    first: TextChannel,
    mut read: impl FnMut() -> Option<String>,
    mut write: impl FnMut(TextChannel, TextEdit),
) -> Result<RangedOutcome, &'static str> {
    let mut value = Cow::Borrowed(current);
    let offset = scope.as_ref().map_or(0, |span| span.offset);
    let mut progressed = false;
    for channel in [first, first.other()] {
        let current = match &scope {
            Some(span) => span.text_in(&value)?,
            None => &value,
        };
        if current == desired {
            return Ok(RangedOutcome::Complete);
        }
        for mut edit in text_edits(current, desired).into_iter().rev() {
            edit.location += offset;
            write(channel, edit);
        }
        let after = read().ok_or("Could not verify the editor save.")?;
        let text = match &mut scope {
            Some(span) => {
                let text = span.text_in(&after)?;
                span.current = text.to_owned();
                text
            }
            None => &after,
        };
        if text == desired {
            return Ok(RangedOutcome::Complete);
        }
        progressed |= text != current;
        // Readback gives the other channel the offsets for the remaining edits.
        value = Cow::Owned(after);
    }
    Ok(if progressed {
        RangedOutcome::Partial
    } else {
        RangedOutcome::NoChange
    })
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
        let session = EditingSession {
            is_electron: self.last_app_window_info.is_electron_element(&element),
            element,
            selection: None,
            synced_file: Some(text.clone()),
        };
        self.open_editor(&text, Some(session))
    }

    pub(super) fn edit_selected_text(&mut self, text: &str) -> io::Result<()> {
        let session = self.selected.as_ref().and_then(|selected| {
            if selected.role() != RoleOfInterest::TextField || !selected.is_source_text() {
                return None;
            }
            let element = selected.element()?;
            let value = read_text(element)?;
            let selection = match &selected.kind {
                ElementKind::TextPiece { context_offset, .. } => {
                    Some(SelectionSpan::new(&value, *context_offset, text)?)
                }
                _ if value == text => None,
                _ => return None,
            };
            self.focus_on_element(element);
            Some(EditingSession {
                element: element.clone(),
                is_electron: self.last_app_window_info.is_electron_element(element),
                selection,
                synced_file: Some(text.into()),
            })
        });
        self.open_editor(text, session)
    }

    /// Write `text` to the temp file and launch the editor on it.
    ///
    /// `{glyphlow_temp_file}` in the configured args is replaced with that path.
    fn open_editor(&mut self, text: &str, session: Option<EditingSession>) -> io::Result<()> {
        let editor = self.config.editor.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "No external editor is configured")
        })?;
        let temp_fp = self.temp_file.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Editor file path is not UTF-8")
        })?;

        // A new launch reuses the watched file. Retire the previous target
        // before any write that could be mistaken for a save to that target.
        self.editing = None;
        std::fs::write(&self.temp_file, text)?;

        let args = editor
            .args
            .iter()
            .map(|arg| arg.replace("{glyphlow_temp_file}", temp_fp));
        let mut child = std::process::Command::new(&editor.command)
            .args(args)
            .spawn()?;
        self.editing = session;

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
            selection: None,
            synced_file: Some(initial.clone()),
        };
        assert_eq!(session.sync(initial), Ok(()));
    }

    #[test]
    fn selected_text_stays_scoped_through_repeated_saves() {
        let original = "🦀 alpha beta gamma";
        let mut span = SelectionSpan::new(original, 9, "beta").unwrap();
        let value = RefCell::new(original.to_owned());

        for text in ["beta", "🌏 longer", "", "beta again"] {
            let current = value.borrow().clone();
            let result = apply_ranged_edits(
                Some(&mut span),
                &current,
                text,
                TextChannel::SelectedText,
                || Some(value.borrow().clone()),
                |_, edit| apply(&mut value.borrow_mut(), edit),
            );
            assert_eq!(result, Ok(RangedOutcome::Complete));
            assert_eq!(*value.borrow(), format!("🦀 alpha {text} gamma"));
            assert_eq!(span.current, text);
        }
        assert!(SelectionSpan::new(original, 1, "🦀").is_none());
        assert!(span.text_in("🦀 beta again gamma").is_err());
    }

    #[test]
    fn the_second_channel_uses_offsets_from_partial_readback() {
        let original = "alpha middle omega";
        let value = RefCell::new(original.to_owned());
        let result = apply_ranged_edits(
            None,
            original,
            "++alpha middle OMEGA",
            TextChannel::SelectedText,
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
        assert_eq!(result, Ok(RangedOutcome::Complete));
        assert_eq!(*value.borrow(), "++alpha middle OMEGA");
    }

    #[test]
    fn no_readback_prevents_replaying_the_edits() {
        let result = apply_ranged_edits(
            None,
            "before",
            "after",
            TextChannel::SelectedText,
            || None,
            |channel, _| assert!(matches!(channel, TextChannel::SelectedText)),
        );
        assert!(result.is_err());
    }
}
