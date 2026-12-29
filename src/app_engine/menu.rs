use super::AppEngine;
use crate::{
    AppSignal, Mode, ScrollAction, TextAction,
    ax_element::Target,
    config::{KeyBindings, MenuLabels, RoleOfInterest},
    signal::MenuScope,
};

/// One keyed row of a menu: what the key is, what it shows and what it runs.
pub(super) struct MenuRow<'a> {
    pub(super) key: &'a str,
    pub(super) display: &'a str,
    pub(super) action: AppSignal,
}

/// What each scope offers, and how a key resolves against it.
impl MenuScope {
    /// The menu's title line.
    pub(super) fn header(self) -> &'static str {
        match self {
            Self::Dashboard => "Pick a Target:",
            Self::Text => "Pick an Action for Text:",
            Self::Image => "Pick an Action for Image:",
            Self::Scroll => "Pick a Scrolling Action:",
        }
    }

    /// Whether the scope offers the configured workflows on top of its own rows.
    fn offers_workflows(self) -> bool {
        self != Self::Scroll
    }

    fn editor_action(self) -> Option<AppSignal> {
        match self {
            Self::Dashboard => Some(AppSignal::Activate(Target::Edit)),
            Self::Text => Some(AppSignal::TextAction(TextAction::Editor)),
            Self::Image | Self::Scroll => None,
        }
    }

    fn builtin_rows<'a>(self, keys: &'a KeyBindings, labels: &'a MenuLabels) -> Vec<MenuRow<'a>> {
        let row = |key: &'a str, display: &'a str, action: AppSignal| MenuRow {
            key,
            display,
            action,
        };
        match self {
            Self::Dashboard => vec![
                row(&keys.text, &labels.text, AppSignal::Activate(Target::Text)),
                row(
                    &keys.press,
                    &labels.press,
                    AppSignal::Activate(Target::Clickable),
                ),
                row(
                    &keys.scroll_bar,
                    &labels.scroll_bar,
                    AppSignal::Activate(Target::Scrollable),
                ),
                row(
                    &keys.input,
                    &labels.input,
                    AppSignal::Activate(Target::Editable),
                ),
                row(
                    &keys.image,
                    &labels.image,
                    AppSignal::Activate(Target::Image),
                ),
                row(
                    &keys.element_explorer,
                    &labels.element_explorer,
                    AppSignal::Activate(Target::ChildElement),
                ),
                row(&keys.image_ocr, &labels.image_ocr, AppSignal::FrameOCR),
            ],
            Self::Text => vec![
                row(
                    &keys.copy,
                    &labels.copy,
                    AppSignal::TextAction(TextAction::Copy),
                ),
                row(
                    &keys.dictionary,
                    &labels.dictionary,
                    AppSignal::TextAction(TextAction::Dictionary),
                ),
                row(
                    &keys.split,
                    &labels.split,
                    AppSignal::TextAction(TextAction::Split),
                ),
            ],
            Self::Image => vec![row(&keys.image_ocr, &labels.image_ocr, AppSignal::FrameOCR)],
            Self::Scroll => vec![
                row(
                    &keys.scroll_down,
                    &labels.scroll_down,
                    AppSignal::ScrollAction(ScrollAction::DownRight),
                ),
                row(
                    &keys.scroll_up,
                    &labels.scroll_up,
                    AppSignal::ScrollAction(ScrollAction::UpLeft),
                ),
                row(
                    &keys.scroll_increase,
                    &labels.scroll_increase,
                    AppSignal::ScrollAction(ScrollAction::IncreaseDistance),
                ),
                row(
                    &keys.scroll_decrease,
                    &labels.scroll_decrease,
                    AppSignal::ScrollAction(ScrollAction::DecreaseDistance),
                ),
                row(
                    &keys.scroll_top,
                    &labels.scroll_top,
                    AppSignal::ScrollAction(ScrollAction::Top),
                ),
                row(
                    &keys.scroll_bottom,
                    &labels.scroll_bottom,
                    AppSignal::ScrollAction(ScrollAction::Bottom),
                ),
            ],
        }
    }
}

impl AppEngine {
    /// The menu a selection of `role` calls for.
    fn menu_scope_for(&self, role: RoleOfInterest) -> MenuScope {
        match role {
            RoleOfInterest::Image => MenuScope::Image,
            RoleOfInterest::ScrollBar => MenuScope::Scroll,
            RoleOfInterest::TextField | RoleOfInterest::StaticText | RoleOfInterest::PseudoText => {
                MenuScope::Text
            }
            _ if self.target == Target::Text => MenuScope::Text,
            _ if self.target == Target::Scrollable => MenuScope::Scroll,
            _ => MenuScope::Dashboard,
        }
    }

    /// Whether `scope` has a menu to show at all.
    pub(super) fn menu_visible(&self, scope: MenuScope) -> bool {
        scope != MenuScope::Scroll || !self.config.hide_scrolling_menu
    }

    /// The rows `scope` offers the current selection that `prefix` can still
    /// reach, in resolution order.
    pub(super) fn menu_rows<'a>(
        &'a self,
        scope: MenuScope,
        prefix: &'a str,
    ) -> impl Iterator<Item = MenuRow<'a>> + 'a {
        let offers_workflows = scope.offers_workflows();
        let workflows = self
            .config
            .workflows
            .iter()
            .enumerate()
            // Prefix before applicability: the prefix is the cheaper test, and a
            // row it cannot complete never needs the dearer one.
            .filter(move |(_, wf)| {
                offers_workflows && wf.key.starts_with(prefix) && self.is_workflow_valid(wf)
            })
            .map(|(idx, wf)| MenuRow {
                key: &wf.key,
                display: &wf.display,
                action: AppSignal::RunWorkFlow(idx),
            });

        let text_actions = (scope == MenuScope::Text)
            .then(|| {
                self.config
                    .text_actions
                    .iter()
                    .enumerate()
                    .map(|(idx, action)| MenuRow {
                        key: &action.key,
                        display: &action.display,
                        action: AppSignal::TextAction(TextAction::UserDefined(idx)),
                    })
            })
            .into_iter()
            .flatten();

        let editor = self
            .config
            .editor
            .as_ref()
            .zip(scope.editor_action())
            .into_iter()
            .map(|(editor, action)| MenuRow {
                key: &editor.key,
                display: &editor.display,
                action,
            });

        let builtins = scope
            .builtin_rows(&self.config.keybindings, &self.config.menu_labels)
            .into_iter();

        builtins
            .chain(text_actions)
            .chain(editor)
            .filter(move |row| row.key.starts_with(prefix))
            .chain(workflows)
    }

    /// A character typed while a menu is up.
    pub(super) fn menu_key(&mut self, key_char: char) {
        let (scope, drawn) = match self.mode() {
            Mode::Menu(scope) => (scope, true),
            Mode::DictionaryScrolling => (MenuScope::Scroll, false),
            _ => return,
        };

        self.menu_prefix.push(key_char);

        let (action, reachable) = {
            let mut partial_rows = Vec::new();
            let mut reachable = false;
            // An exact key owns the prefix even if a longer key appears first.
            let action = self.menu_rows(scope, &self.menu_prefix).find_map(|row| {
                if row.key == self.menu_prefix {
                    return Some(row.action);
                }
                reachable = true;
                if drawn {
                    partial_rows.push(row);
                }
                None
            });
            if action.is_none() && drawn {
                self.set_mode(Mode::Menu(scope));
                self.draw_menu_rows(scope, &self.menu_prefix, &partial_rows);
            }
            (action, reachable)
        };

        match action {
            Some(action) => {
                self.menu_prefix.clear();
                self.run_menu_action(action);
            }
            // A key that reaches no row is not kept: the prefix is left alone.
            None if !reachable => {
                self.menu_prefix.pop();
            }
            None => (),
        }
    }

    /// Backspace while a menu is up: undo one key, or go back a menu level.
    pub(super) fn menu_backspace(&mut self) {
        self.menu_prefix.pop();
        match self.mode() {
            Mode::Menu(scope) => self.show_menu(scope, &self.menu_prefix),
            Mode::DictionaryScrolling => self.show_menu(MenuScope::Text, ""),
            _ => (),
        }
    }

    fn run_menu_action(&self, action: AppSignal) {
        if let Err(e) = self.signal_sender.try_send(action) {
            log::error!("Failed to queue menu action: {e}");
        }
    }

    pub(super) fn show_element_menu(&self, role: RoleOfInterest) {
        self.show_menu(self.menu_scope_for(role), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_rows_take_keys_and_labels_from_config() {
        let keys = KeyBindings {
            text: "X".into(),
            ..Default::default()
        };
        let labels = MenuLabels {
            text: "Read".into(),
            ..Default::default()
        };
        let rows = MenuScope::Dashboard.builtin_rows(&keys, &labels);

        let text = rows.iter().find(|row| row.key == "X").expect("custom key");
        assert_eq!(text.display, "Read");
        assert_eq!(text.action, AppSignal::Activate(Target::Text));
        assert_eq!(rows.len(), 7);
    }
}
