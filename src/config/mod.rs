//! Everything the user can configure: the live [`GlyphlowConfig`], the per-app
//! overrides layered on top of it, and the sub-tables it is made of.
//!
//! The sub-modules hold one concern each — [`theme`] the look, [`keys`] the
//! keybindings and hint alphabets, [`workflow`] the bindable actions, [`grid`]
//! the recursive grid — and this module re-exports them, so callers keep writing
//! `config::HintKeys` rather than reaching into the sub-module.

mod grid;
mod keys;
mod theme;
mod workflow;

pub use grid::GridConfig;
pub use keys::{AlphabeticKey, GridKeys, HintKeys, KeyBinding};
pub use theme::{GlyphlowTheme, cgcolor_to_rgba};
pub use workflow::{CommandAction, CustomTarget, RoleOfInterest, WorkFlow, WorkFlowAction};

pub(crate) use keys::BACKSPACE_CHAR;

use grid::default_grid_config;
use keys::default_hint_keys;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use theme::default_theme;
use workflow::default_workflows;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Copy)]
pub enum VisibilityCheckingLevel {
    /// The frame only has to intersect the whole screen. Reserved for limited
    /// targets.
    Loosest,
    /// The frame has to intersect the window frame.
    Loose,
    /// The frame has to intersect its own parent, as well as the window frame.
    Medium,
    /// The frame has to intersect all its ancestors.
    Strict,
}

/// The settings one app overrides, written as an `[apps."<bundle id>"]` table.
///
/// Every field is optional and falls back to the global value, and only
/// settings the engine re-reads can appear here.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AppOverride {
    pub scroll_distance: Option<f64>,
    pub hide_covered_elements: Option<bool>,
    pub element_min_width: Option<u16>,
    pub element_min_height: Option<u16>,
    pub image_min_size: Option<u16>,
    pub colored_frame_min_size: Option<u16>,
    pub visibility_checking_level: Option<VisibilityCheckingLevel>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct GlyphlowConfig {
    #[serde(default = "default_global_keybinding")]
    pub global_trigger_key: KeyBinding,
    pub editor: Option<CommandAction>,
    #[serde(default = "default_theme")]
    pub theme: GlyphlowTheme,
    #[serde(default = "default_text_actions")]
    pub text_actions: Vec<CommandAction>,
    #[serde(default = "default_workflows")]
    pub workflows: Vec<WorkFlow>,
    #[serde(default = "default_scroll_distance")]
    pub scroll_distance: f64,
    #[serde(default = "default_hide_scrolling_menu")]
    pub hide_scrolling_menu: bool,
    #[serde(default = "default_hide_covered_elements")]
    pub hide_covered_elements: bool,
    #[serde(default = "default_element_min_width")]
    pub element_min_width: u16,
    #[serde(default = "default_element_min_height")]
    pub element_min_height: u16,
    #[serde(default = "default_image_min_size")]
    pub image_min_size: u16,
    #[serde(default = "default_frame_min_size")]
    pub colored_frame_min_size: u16,
    #[serde(default = "default_ocr_languages")]
    pub ocr_languages: Vec<String>,
    #[serde(default = "default_dictionaries")]
    pub dictionaries: Vec<String>,
    #[serde(default = "default_vis_level")]
    pub visibility_checking_level: VisibilityCheckingLevel,
    #[serde(default = "default_wait_ms")]
    pub electron_initial_wait_ms: u64,
    #[serde(default = "default_hint_keys")]
    pub hint_keys: HintKeys,
    #[serde(default = "default_grid_config")]
    pub grid: GridConfig,
    /// Per-app overrides, keyed by bundle id — see [`AppOverride`].
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub apps: HashMap<String, AppOverride>,
}

impl GlyphlowConfig {
    /// Reconcile a freshly loaded config (`other`) with the running one (`self`).
    ///
    /// The global trigger, editor, text actions and workflows are baked into the
    /// key listener at startup, so their keys cannot change at runtime: each one
    /// that differs is forced back into `other` and `false` is returned, telling
    /// the caller to ask for a restart.
    pub fn safe_reload(&self, other: &mut GlyphlowConfig) -> bool {
        let mut compatible = true;

        if self.global_trigger_key != other.global_trigger_key {
            compatible = false;
            other.global_trigger_key = self.global_trigger_key.clone();
        }

        match (self.editor.as_ref(), other.editor.as_ref()) {
            (Some(e1), Some(e2)) if e1.key != e2.key => {
                compatible = false;
                other.editor = self.editor.clone();
            }
            (None, Some(_)) | (Some(_), None) => {
                compatible = false;
                other.editor = self.editor.clone();
            }
            _ => (),
        }

        if keys_differ(&self.text_actions, &other.text_actions, |a| &a.key) {
            compatible = false;
            other.text_actions = self.text_actions.clone();
        }

        if keys_differ(&self.workflows, &other.workflows, |w| &w.key) {
            compatible = false;
            other.workflows = self.workflows.clone();
        }
        compatible
    }

    /// Write every field `overrides` sets into `self`, returning the values it
    /// displaced. Passing that record back undoes the write, which is how the
    /// focused app's overrides come off.
    pub fn apply_overrides(&mut self, overrides: &AppOverride) -> AppOverride {
        AppOverride {
            scroll_distance: displace(&mut self.scroll_distance, overrides.scroll_distance),
            hide_covered_elements: displace(
                &mut self.hide_covered_elements,
                overrides.hide_covered_elements,
            ),
            element_min_width: displace(&mut self.element_min_width, overrides.element_min_width),
            element_min_height: displace(
                &mut self.element_min_height,
                overrides.element_min_height,
            ),
            image_min_size: displace(&mut self.image_min_size, overrides.image_min_size),
            colored_frame_min_size: displace(
                &mut self.colored_frame_min_size,
                overrides.colored_frame_min_size,
            ),
            visibility_checking_level: displace(
                &mut self.visibility_checking_level,
                overrides.visibility_checking_level,
            ),
        }
    }
}

/// Whether two lists bind their keys differently, which is what makes them
/// impossible to swap in under a running key listener.
fn keys_differ<T>(old: &[T], new: &[T], key: impl Fn(&T) -> &str) -> bool {
    old.len() != new.len() || old.iter().zip(new).any(|(a, b)| key(a) != key(b))
}

/// Write `value` over `slot` when set, handing back what was there.
fn displace<T>(slot: &mut T, value: Option<T>) -> Option<T> {
    let value = value?;
    Some(std::mem::replace(slot, value))
}

fn default_global_keybinding() -> KeyBinding {
    KeyBinding {
        keys: vec![monio::Key::AltLeft, monio::Key::KeyG],
    }
}
fn default_text_actions() -> Vec<CommandAction> {
    vec![]
}
fn default_scroll_distance() -> f64 {
    0.05
}
fn default_hide_scrolling_menu() -> bool {
    false
}
fn default_hide_covered_elements() -> bool {
    true
}
fn default_element_min_width() -> u16 {
    15
}
fn default_element_min_height() -> u16 {
    15
}
fn default_frame_min_size() -> u16 {
    200
}
fn default_image_min_size() -> u16 {
    20
}
fn default_ocr_languages() -> Vec<String> {
    vec!["en-US".into()]
}
fn default_dictionaries() -> Vec<String> {
    vec!["New Oxford American Dictionary".into()]
}
fn default_vis_level() -> VisibilityCheckingLevel {
    VisibilityCheckingLevel::Loose
}
fn default_wait_ms() -> u64 {
    100
}

impl Default for GlyphlowConfig {
    fn default() -> Self {
        GlyphlowConfig {
            global_trigger_key: default_global_keybinding(),
            editor: None,
            theme: default_theme(),
            text_actions: default_text_actions(),
            workflows: default_workflows(),
            scroll_distance: default_scroll_distance(),
            hide_scrolling_menu: default_hide_scrolling_menu(),
            hide_covered_elements: default_hide_covered_elements(),
            element_min_width: default_element_min_width(),
            element_min_height: default_element_min_height(),
            image_min_size: default_image_min_size(),
            colored_frame_min_size: default_frame_min_size(),
            ocr_languages: default_ocr_languages(),
            dictionaries: default_dictionaries(),
            visibility_checking_level: default_vis_level(),
            electron_initial_wait_ms: default_wait_ms(),
            hint_keys: default_hint_keys(),
            grid: default_grid_config(),
            apps: HashMap::new(),
        }
    }
}

impl GlyphlowConfig {
    /// Index of the first workflow whose display name contains `pattern`
    /// (case-insensitive, surrounding whitespace ignored).
    ///
    /// Returns `None` for an empty pattern or when nothing matches.
    pub fn find_workflow(&self, pattern: &str) -> Option<usize> {
        let pattern = pattern.trim().to_lowercase();
        if pattern.is_empty() {
            return None;
        }
        self.workflows
            .iter()
            .position(|wf| wf.display.to_lowercase().contains(&pattern))
    }

    /// Load the config, **creating a default file when none exists**.
    ///
    /// Callers that must not write to disk (e.g. `workflow list`) want
    /// [`Self::load_config_readonly`] instead.
    pub fn load_config(path: &PathBuf) -> Result<Self, String> {
        if let Ok(content) = fs::read_to_string(path) {
            log::info!("Loading config from {path:?}");
            match toml::from_str::<Self>(&content) {
                Ok(existing_config) => Ok(existing_config),
                Err(e) => Err(format!(
                    "Failed to parse config file, using default config instead. Error: {e}"
                )),
            }
        } else {
            log::info!("Saving config to {path:?}");
            let default_config = Self::default();
            if let Err(e) = default_config.save_config(path) {
                log::error!("Failed to save config file. Error: {e}");
            }
            Ok(default_config)
        }
    }

    pub fn load_config_readonly(path: &PathBuf) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(content) => toml::from_str::<Self>(&content)
                .map_err(|e| format!("Failed to parse config file {path:?}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("Failed to read config file {path:?}: {e}")),
        }
    }

    fn save_config(&self, path: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}

/// Path of `config.toml`, creating the containing directory if it is missing.
pub fn get_config_path() -> Result<PathBuf, String> {
    let base_dir = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|dir| PathBuf::from(dir).join(".config")))
        .map_err(|_| {
            "Need environment variable `XDG_CONFIG_HOME` or `HOME` to load a configurtion file."
                .to_string()
        })?;

    let base_dir = base_dir.join("glyphlow");
    if !base_dir.exists() {
        fs::create_dir_all(&base_dir)
            .map_err(|e| format!("Failed to create config directory at {base_dir:?}: {e:?}"))?;
    }
    Ok(base_dir.join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use monio::Key;
    use objc2_app_kit::NSFont;
    use objc2_core_foundation::CFRetained;
    use objc2_core_graphics::CGColor;
    use rstest::rstest;

    /// A config that says nothing about the theme — or only mentions it — must
    /// give `GlyphlowTheme::default()`. With no `[theme]` table the `Default`
    /// impl is used, with an empty one the per-field serde defaults are, and the
    /// two had drifted on `menu_hl_color`.
    #[rstest]
    #[case::no_theme_table("")]
    #[case::empty_theme_table("[theme]\n")]
    #[case::other_settings_only("scroll_distance = 0.3\n")]
    fn omitting_the_theme_gives_the_default_theme(#[case] config_toml: &str) {
        let config: GlyphlowConfig = toml::from_str(config_toml).expect("config should parse");
        let (got, want) = (&config.theme, GlyphlowTheme::default());
        let rgba = |c: &CFRetained<CGColor>| cgcolor_to_rgba(c);

        assert_eq!(
            rgba(&got.hint_bg_color),
            rgba(&want.hint_bg_color),
            "hint_bg_color"
        );
        assert_eq!(
            rgba(&got.hint_fg_color),
            rgba(&want.hint_fg_color),
            "hint_fg_color"
        );
        assert_eq!(
            rgba(&got.hint_hl_color),
            rgba(&want.hint_hl_color),
            "hint_hl_color"
        );
        assert_eq!(
            rgba(&got.menu_bg_color),
            rgba(&want.menu_bg_color),
            "menu_bg_color"
        );
        assert_eq!(
            rgba(&got.menu_fg_color),
            rgba(&want.menu_fg_color),
            "menu_fg_color"
        );
        assert_eq!(
            rgba(&got.menu_hl_color),
            rgba(&want.menu_hl_color),
            "menu_hl_color"
        );
        assert_eq!(
            got.frame_colors.iter().map(rgba).collect::<Vec<_>>(),
            want.frame_colors.iter().map(rgba).collect::<Vec<_>>(),
            "frame_colors"
        );

        let font = |f: &NSFont| (NSFont::fontName(f).to_string(), NSFont::pointSize(f));
        assert_eq!(font(&got.hint_font), font(&want.hint_font), "hint_font");
        assert_eq!(font(&got.menu_font), font(&want.menu_font), "menu_font");

        assert_eq!(got.hint_margin_size, want.hint_margin_size);
        assert_eq!(got.menu_margin_size, want.menu_margin_size);
        assert_eq!(got.enable_animation, want.enable_animation);
    }

    #[test]
    fn test_config_partial_deserialize() {
        let toml_input = r#"
            [theme]
            hint_margin_size = 5

            [global_trigger_key]
            keys = "META + P"
        "#;

        let config: GlyphlowConfig = toml::from_str(toml_input).unwrap();

        assert_eq!(config.theme.hint_margin_size, 5);
        assert_eq!(
            config.global_trigger_key.keys,
            vec![Key::MetaLeft, Key::KeyP]
        );

        assert!(config.theme.enable_animation);
        assert_eq!(config.scroll_distance, 0.05);
        assert_eq!(config.ocr_languages, vec!["en-US".to_string()]);
    }

    #[test]
    fn test_config_global_key_with_space() {
        let toml_input = r#"
            [global_trigger_key]
            keys = "META + SPACE"
        "#;

        let config: GlyphlowConfig = toml::from_str(toml_input).unwrap();

        assert_eq!(
            config.global_trigger_key.keys,
            vec![Key::MetaLeft, Key::Space]
        );
    }

    #[test]
    fn test_safe_reload_compatibility() {
        let mut old_config = GlyphlowConfig::default();
        let mut new_config = GlyphlowConfig::default();

        assert!(new_config.safe_reload(&mut old_config));

        new_config.scroll_distance = 99.9;
        assert!(
            new_config.safe_reload(&mut old_config),
            "Minor settings should be compatible"
        );

        new_config.global_trigger_key = KeyBinding {
            keys: vec![Key::ControlLeft, Key::KeyX],
        };
        assert!(
            !new_config.safe_reload(&mut old_config),
            "Hotkey change should be incompatible"
        );
        assert_eq!(
            old_config.global_trigger_key, new_config.global_trigger_key,
            "Should sync value"
        );

        new_config.editor = Some(CommandAction {
            command: "code".into(),
            args: vec![],
            display: "VSCode".into(),
            key: "E".into(),
        });
        assert!(
            !new_config.safe_reload(&mut old_config),
            "Adding editor should be incompatible"
        );

        // 5. Test change in workflow keys
        new_config.workflows[0].key = "X".into();
        assert!(
            !new_config.safe_reload(&mut old_config),
            "Workflow key change should be incompatible"
        );
    }

    #[test]
    fn test_safe_reload_workflow_len_mismatch() {
        let mut old_config = GlyphlowConfig::default();
        let mut new_config = GlyphlowConfig::default();

        new_config.workflows.pop();

        let compatible = new_config.safe_reload(&mut old_config);
        assert!(!compatible, "Changing workflow count must be incompatible");
        assert_eq!(
            old_config.workflows.len(),
            new_config.workflows.len(),
            "Workflow list should sync"
        );
    }

    #[test]
    fn test_safe_reload_text_actions() {
        let mut old_config = GlyphlowConfig::default();
        let mut new_config = GlyphlowConfig::default();

        new_config.text_actions.push(CommandAction {
            command: "echo".into(),
            args: vec![],
            display: "Echo".into(),
            key: "E".into(),
        });

        assert!(
            !new_config.safe_reload(&mut old_config),
            "New text action should be incompatible"
        );
        assert_eq!(old_config.text_actions.len(), 1);
    }

    /// The record `apply_overrides` returns is the inverse of the write, and a
    /// field the table omits is left alone.
    #[test]
    fn apply_overrides_is_its_own_inverse() {
        let mut config: GlyphlowConfig = toml::from_str(
            "scroll_distance = 0.5\nhint_keys = \"asdf\"\n[theme]\nhint_margin_size = 9\n",
        )
        .expect("config should parse");
        let hint_keys = config.hint_keys.clone();
        let before = toml::to_string_pretty(&config).expect("should serialize");

        let overrides: AppOverride =
            toml::from_str("scroll_distance = 0.05\n").expect("override table should parse");

        let displaced = config.apply_overrides(&overrides);
        assert_eq!(config.scroll_distance, 0.05, "the table wins");
        assert_eq!(
            config.hint_keys, hint_keys,
            "a field the table omits is not displaced"
        );

        config.apply_overrides(&displaced);
        assert_eq!(
            toml::to_string_pretty(&config).expect("should serialize"),
            before,
            "undo restores the whole config"
        );
    }

    fn workflow_with_display(display: &str) -> WorkFlow {
        WorkFlow {
            display: display.into(),
            key: "X".into(),
            valid_app_ids: None,
            starting_role: RoleOfInterest::Generic,
            actions: vec![],
        }
    }

    #[test]
    fn test_find_workflow_substring_case_insensitive() {
        let config = GlyphlowConfig {
            workflows: vec![
                workflow_with_display(" ProofRead"),
                workflow_with_display("⮺ Copy Link"),
            ],
            ..GlyphlowConfig::default()
        };

        // Substring match, ignoring case and surrounding whitespace
        assert_eq!(config.find_workflow("proofread"), Some(0));
        assert_eq!(config.find_workflow("  PROOF  "), Some(0));
        assert_eq!(config.find_workflow("Copy"), Some(1));

        // First match wins when several workflows contain the pattern
        assert_eq!(config.find_workflow("o"), Some(0));

        // No match / empty pattern
        assert_eq!(config.find_workflow("missing"), None);
        assert_eq!(config.find_workflow(""), None);
        assert_eq!(config.find_workflow("   "), None);
    }
}
