use serde::{Deserialize, Serialize};
use tabled::Tabled;

use super::keys::KeyBinding;
use crate::ax_element::Target;

/// What kind of element a target or a workflow is about.
///
/// [`Any`](Self::Any), [`Some`](Self::Some), [`Generic`](Self::Generic) and
/// [`CustomTarget`](Self::CustomTarget) are sentinels a workflow may use as its
/// `starting_role`; they get progressively stricter. The rest mirror
/// accessibility roles.
#[derive(Debug, Default, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum RoleOfInterest {
    Button,
    CheckBox,
    /// Default. A selection that has an accessibility element, whatever its role.
    #[default]
    Generic,
    /// Unconditional: matches even with nothing selected.
    Any,
    /// Something is selected, but it may be a pseudo element with no accessibility
    /// element behind it (clipboard, OCR).
    Some,
    Image,
    MenuItem,
    ScrollBar,
    StaticText,
    TextField,
    /// Text with no accessibility element behind it (clipboard, OCR).
    PseudoText,
    Cell,
    /// The focused window. Satisfied by a window selection, or by no selection
    /// at all — the dashboard is already on a window before anything is picked.
    Window,
    /// Result of a `SearchFor` action.
    CustomTarget,
}

/// Custom target element to search for in a workflow.
#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Clone)]
pub struct CustomTarget {
    pub role: String,
    pub subrole: Option<String>,
    pub label: Option<String>,
    pub value: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub size: Option<(f64, f64)>,
    pub action: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum WorkFlowAction {
    /// Print the element's attributes as a notification.
    Debug,
    /// Select the current text context: the whole element, or the piece the
    /// selection has been narrowed to.
    #[serde(alias = "SelectAll", alias = "SelectTextPiece")]
    Select,
    GoParent,
    Focus,
    Press,
    Hover,
    Move(f64, f64),
    GridMove,
    GridDrag,
    Click,
    RightClick,
    MiddleClick,
    ShowMenu,
    /// Open the action menu for the current selection.
    GlyphlowMenu,
    KeyCombo(KeyBinding),
    KeyDown(KeyBinding),
    KeyUp(KeyBinding),
    /// Search for a [`CustomTarget`] and continue with whatever it finds.
    SearchFor(CustomTarget),
    /// Poll for a [`CustomTarget`] up to this many milliseconds, then continue
    /// like `SearchFor`.
    WaitFor(CustomTarget, u64),
    Sleep(u64),
    Activate(Target),
    /// Open the app with this bundle id, or switch to it when it is already running.
    OpenApp(String),
    /// Open this URL with the default handler; bare hosts get `https://`.
    OpenUrl(String),
    ReadClipboard,
    ScreenShot,
    Repeat(usize, Box<[WorkFlowAction]>),
}

impl WorkFlowAction {
    /// Whether this works on the focused window rather than on the picked element
    pub(crate) fn reads_front_window(&self) -> bool {
        matches!(
            self,
            Self::Activate(_)
                | Self::SearchFor(_)
                | Self::WaitFor(..)
                | Self::GridMove
                | Self::GridDrag
        )
    }
}

/// A pre-defined workflow: a key, the apps it applies to and the actions it runs.
///
/// [`Tabled`] is what lets `glyphlow-cli workflow list` print these directly;
/// three fields need a `display` function because their stored shape is not
/// worth showing.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Tabled)]
pub struct WorkFlow {
    #[tabled(rename = "NAME", order = 0)]
    pub display: String,
    #[tabled(rename = "KEY", order = 1)]
    pub key: String,
    #[tabled(rename = "ROLE", order = 2, display = "role_label")]
    #[serde(default)]
    pub starting_role: RoleOfInterest,
    #[tabled(rename = "APPS", order = 3, display = "apps_label")]
    pub valid_app_ids: Option<Vec<String>>,
    #[tabled(rename = "STEPS", order = 4, display = "step_count")]
    pub actions: Vec<WorkFlowAction>,
}

/// Table cell for [`WorkFlow::starting_role`].
///
/// The variant name doubles as the `config.toml` spelling: there is no
/// `#[serde(rename)]`, so this `Debug` output and what the parser accepts are
/// the same text, and renaming a variant must move both.
fn role_label(role: &RoleOfInterest) -> String {
    format!("{role:?}")
}

/// Table cell for [`WorkFlow::valid_app_ids`]: the apps a workflow is limited
/// to, or `any` when it applies everywhere.
fn apps_label(ids: &Option<Vec<String>>) -> String {
    match ids {
        Some(ids) if !ids.is_empty() => ids.join(", "),
        _ => "any".to_owned(),
    }
}

/// Table cell for [`WorkFlow::actions`]: how many steps the workflow runs.
///
/// Takes a slice so it does not trip `clippy::ptr_arg`; the derive's
/// `&self.actions` coerces.
fn step_count(actions: &[WorkFlowAction]) -> String {
    actions.len().to_string()
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct CommandAction {
    pub command: String,
    pub args: Vec<String>,
    pub display: String,
    pub key: String,
}

pub(super) fn default_workflows() -> Vec<WorkFlow> {
    vec![
        WorkFlow {
            key: "PR".into(),
            display: " ProofRead".into(),
            starting_role: RoleOfInterest::TextField,
            valid_app_ids: None,
            actions: vec![
                WorkFlowAction::Focus,
                WorkFlowAction::Select,
                WorkFlowAction::ShowMenu,
                WorkFlowAction::WaitFor(
                    CustomTarget {
                        role: "MenuItem".into(),
                        title: Some("Proofread".into()),
                        ..Default::default()
                    },
                    1000,
                ),
                WorkFlowAction::Press,
            ],
        },
        WorkFlow {
            key: "C".into(),
            display: "⮺ Copy".into(),
            starting_role: RoleOfInterest::Image,
            valid_app_ids: None,
            actions: vec![
                WorkFlowAction::ShowMenu,
                WorkFlowAction::WaitFor(
                    CustomTarget {
                        role: "MenuItem".into(),
                        title: Some("Copy Image$".into()),
                        ..Default::default()
                    },
                    1000,
                ),
                WorkFlowAction::Press,
            ],
        },
        WorkFlow {
            key: "L".into(),
            display: " Copy Link".into(),
            starting_role: RoleOfInterest::Image,
            valid_app_ids: None,
            actions: vec![
                WorkFlowAction::ShowMenu,
                WorkFlowAction::WaitFor(
                    CustomTarget {
                        role: "MenuItem".into(),
                        title: Some("Copy Image Address".into()),
                        ..Default::default()
                    },
                    1000,
                ),
                WorkFlowAction::Press,
            ],
        },
        WorkFlow {
            key: "[".into(),
            display: "󰳽 Press [Left Click]".into(),
            starting_role: RoleOfInterest::Generic,
            valid_app_ids: None,
            actions: vec![WorkFlowAction::Press],
        },
        WorkFlow {
            key: "]".into(),
            display: " Menu [Right Click]".into(),
            starting_role: RoleOfInterest::Generic,
            valid_app_ids: None,
            actions: vec![
                WorkFlowAction::ShowMenu,
                WorkFlowAction::WaitFor(
                    CustomTarget {
                        role: "MenuItem".into(),
                        title: Some(".+".into()),
                        ..Default::default()
                    },
                    1000,
                ),
                WorkFlowAction::Press,
            ],
        },
        WorkFlow {
            key: "G".into(),
            display: "󰋁 Grid Click".into(),
            starting_role: RoleOfInterest::Window,
            valid_app_ids: None,
            actions: vec![WorkFlowAction::GridMove, WorkFlowAction::Click],
        },
        WorkFlow {
            key: "R".into(),
            display: "󰆟 ScreenShot".into(),
            starting_role: RoleOfInterest::Any,
            valid_app_ids: None,
            actions: vec![WorkFlowAction::ScreenShot],
        },
        WorkFlow {
            key: "C".into(),
            display: "󰅇 Read Clipboard".into(),
            starting_role: RoleOfInterest::Window,
            valid_app_ids: None,
            actions: vec![WorkFlowAction::ReadClipboard],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GlyphlowConfig;

    /// `SelectAll` and `SelectTextPiece` were merged into [`WorkFlowAction::Select`].
    /// Old configs still spell either one, and new saves use the merged name.
    #[test]
    fn select_action_reads_old_spellings_and_saves_as_select() {
        for spelling in ["SelectAll", "SelectTextPiece"] {
            let toml_input = format!(
                r#"
                [[workflows]]
                display = "Old"
                key = "x"
                starting_role = "Generic"
                actions = ["{spelling}"]
                "#
            );

            let config: GlyphlowConfig = toml::from_str(&toml_input).unwrap();
            assert_eq!(config.workflows[0].actions, [WorkFlowAction::Select]);
        }

        let default = toml::to_string_pretty(&GlyphlowConfig::default()).unwrap();
        assert!(default.contains("\"Select\""));
        assert!(!default.contains("SelectAll") && !default.contains("SelectTextPiece"));
    }

    /// An `OpenApp` step is a bundle id, and it must survive a save and reload
    /// unchanged — the shape users write in `config.toml` is the one the server
    /// writes back.
    #[test]
    fn open_app_action_round_trips_through_toml() {
        let toml_input = r#"
            [[workflows]]
            display = "Safari"
            key = "s"
            starting_role = "Any"
            actions = [{ OpenApp = "com.apple.Safari" }]
        "#;

        let config: GlyphlowConfig = toml::from_str(toml_input).unwrap();
        assert_eq!(
            config.workflows[0].actions,
            [WorkFlowAction::OpenApp("com.apple.Safari".into())]
        );

        let saved = toml::to_string_pretty(&config).unwrap();
        let reloaded: GlyphlowConfig = toml::from_str(&saved).unwrap();
        assert_eq!(reloaded.workflows[0].actions, config.workflows[0].actions);
    }

    /// `OpenUrl` takes a URL string, and it must survive a save and reload
    /// unchanged.
    #[test]
    fn open_url_action_round_trips_through_toml() {
        let toml_input = r#"
            [[workflows]]
            display = "GitHub"
            key = "g"
            starting_role = "Any"
            actions = [{ OpenUrl = "https://github.com" }]
        "#;

        let config: GlyphlowConfig = toml::from_str(toml_input).unwrap();
        assert_eq!(
            config.workflows[0].actions,
            [WorkFlowAction::OpenUrl("https://github.com".into())]
        );

        let saved = toml::to_string_pretty(&config).unwrap();
        let reloaded: GlyphlowConfig = toml::from_str(&saved).unwrap();
        assert_eq!(reloaded.workflows[0].actions, config.workflows[0].actions);
    }

    /// `WaitFor` takes a target and a timeout, and both must survive a save and
    /// reload unchanged.
    #[test]
    fn wait_for_action_round_trips_through_toml() {
        let toml_input = r#"
            [[workflows]]
            display = "Wait"
            key = "w"
            starting_role = "Any"
            actions = [{ WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1500] }]
        "#;

        let config: GlyphlowConfig = toml::from_str(toml_input).unwrap();
        assert_eq!(
            config.workflows[0].actions,
            [WorkFlowAction::WaitFor(
                CustomTarget {
                    role: "MenuItem".into(),
                    title: Some("Rewrite".into()),
                    ..Default::default()
                },
                1500
            )]
        );

        let saved = toml::to_string_pretty(&config).unwrap();
        let reloaded: GlyphlowConfig = toml::from_str(&saved).unwrap();
        assert_eq!(reloaded.workflows[0].actions, config.workflows[0].actions);
    }

    /// The three table cells the [`Tabled`] derive cannot infer. They live here
    /// rather than in the CLI because `#[tabled(display = "…")]` names them by
    /// path in this module.
    #[test]
    fn test_workflow_table_cells() {
        assert_eq!(role_label(&RoleOfInterest::StaticText), "StaticText");
        assert_eq!(step_count(&[]), "0");
        assert_eq!(
            step_count(&[WorkFlowAction::Click, WorkFlowAction::Press]),
            "2"
        );

        assert_eq!(apps_label(&None), "any");
        assert_eq!(apps_label(&Some(vec![])), "any");
        assert_eq!(
            apps_label(&Some(vec!["com.apple.Safari".into(), "Notes".into()])),
            "com.apple.Safari, Notes"
        );
    }

    /// The column order and headings the CLI prints come from the derive, so
    /// assert them here rather than only through the rendered table.
    #[test]
    fn test_workflow_table_headers_and_order() {
        let headers: Vec<String> = WorkFlow::headers()
            .into_iter()
            .map(|h| h.into_owned())
            .collect();
        assert_eq!(headers, ["NAME", "KEY", "ROLE", "APPS", "STEPS"]);

        let wf = WorkFlow {
            display: "ProofRead".into(),
            key: "p".into(),
            valid_app_ids: Some(vec!["Notes".into()]),
            starting_role: RoleOfInterest::TextField,
            actions: vec![WorkFlowAction::Click],
        };
        let fields: Vec<String> = wf.fields().into_iter().map(|f| f.into_owned()).collect();
        assert_eq!(fields, ["ProofRead", "p", "TextField", "Notes", "1"]);
        assert_eq!(WorkFlow::LENGTH, headers.len());
        assert_eq!(fields.len(), headers.len());
    }
}
