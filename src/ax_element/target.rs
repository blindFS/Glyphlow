//! Matching an element against a [`CustomTarget`] from the config.
//!
//! The pattern strings stay strings in the config and on the wire; they are
//! compiled into [`Regex`]es lazily, on the first element that has to be tested
//! against them.

use crate::config::CustomTarget;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Case-insensitive substring test, with `|` separating alternatives.
pub(crate) fn matches_pattern(pattern: &str, value: &impl ToString) -> bool {
    let value = value.to_string().to_lowercase();
    pattern
        .to_lowercase()
        .split('|')
        .any(|t| value.contains(t.trim()))
}
/// A [`CustomTarget`] whose pattern strings are compiled into [`Regex`]es on
/// first use.
///
/// `Target` is deserialised as part of both the config and the wire, so the
/// patterns have to stay strings: compiling in `Deserialize` would link the
/// whole regex engine into `glyphlow-cli`, which only ever reads a config.
#[derive(Debug, Serialize, Deserialize)]
pub struct CompiledTarget {
    pub role: String,
    pub subrole: Option<String>,
    pub label: Option<String>,
    pub value: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub size: Option<(f64, f64)>,
    pub action: Option<String>,
    #[serde(skip)]
    regexes: OnceLock<Option<Regexes>>,
}

/// The pattern fields of a [`CompiledTarget`], compiled.
#[derive(Debug)]
pub(super) struct Regexes {
    pub(super) label: Option<Regex>,
    pub(super) value: Option<Regex>,
    pub(super) title: Option<Regex>,
    pub(super) description: Option<Regex>,
}

impl Regexes {
    fn compile(target: &CompiledTarget) -> Result<Self, regex::Error> {
        let compile = |pattern: &Option<String>| pattern.as_deref().map(Regex::new).transpose();
        Ok(Self {
            label: compile(&target.label)?,
            value: compile(&target.value)?,
            title: compile(&target.title)?,
            description: compile(&target.description)?,
        })
    }
}

impl From<&CustomTarget> for CompiledTarget {
    fn from(ct: &CustomTarget) -> Self {
        Self {
            role: ct.role.clone(),
            subrole: ct.subrole.clone(),
            label: ct.label.clone(),
            value: ct.value.clone(),
            title: ct.title.clone(),
            description: ct.description.clone(),
            size: ct.size,
            action: ct.action.clone(),
            regexes: OnceLock::new(),
        }
    }
}

/// The compiled patterns are a cache, so a clone starts out uncompiled.
impl Clone for CompiledTarget {
    fn clone(&self) -> Self {
        Self {
            role: self.role.clone(),
            subrole: self.subrole.clone(),
            label: self.label.clone(),
            value: self.value.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            size: self.size,
            action: self.action.clone(),
            regexes: OnceLock::new(),
        }
    }
}

/// Compares the patterns as written; the compiled cache is not part of the value.
impl PartialEq for CompiledTarget {
    fn eq(&self, other: &Self) -> bool {
        self.role == other.role
            && self.subrole == other.subrole
            && self.label == other.label
            && self.value == other.value
            && self.title == other.title
            && self.description == other.description
            && self.size == other.size
            && self.action == other.action
    }
}

impl CompiledTarget {
    /// Compiles the patterns up front, so an invalid one is reported before the
    /// traversal starts.
    pub fn new(ct: &CustomTarget) -> Result<Self, regex::Error> {
        let target = Self::from(ct);
        let regexes = Regexes::compile(&target)?;
        Ok(Self {
            regexes: OnceLock::from(Some(regexes)),
            ..target
        })
    }

    /// The compiled patterns, built on first use.
    ///
    /// `None` when a pattern is invalid, which is logged once.
    pub(super) fn compiled(&self) -> Option<&Regexes> {
        self.regexes
            .get_or_init(|| match Regexes::compile(self) {
                Ok(regexes) => Some(regexes),
                Err(e) => {
                    log::error!("Invalid regex in custom target: {e}");
                    None
                }
            })
            .as_ref()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Build a minimal `CustomTarget` with only the `role` field set.
    fn ct_role(role: &str) -> CustomTarget {
        CustomTarget {
            role: role.into(),
            ..Default::default()
        }
    }

    #[rstest]
    #[case::exact_lowercase("Button", "button", true)]
    #[case::pattern_lowercase("BUTTON", "AXButton", true)]
    #[case::both_uppercase("button", "AXBUTTON", true)]
    #[case::substring("menu", "AXMenuItem", true)]
    #[case::empty_pattern_matches_anything("", "anything", true)]
    #[case::empty_pattern_matches_empty("", "", true)]
    #[case::mismatch("image", "AXButton", false)]
    #[case::pipe_first_alternative("button|textfield", "AXButton", true)]
    #[case::pipe_second_alternative("button|textfield", "AXTextField", true)]
    #[case::pipe_tolerates_spaces("button | textfield", "AXTextField", true)]
    fn matches_pattern_is_case_insensitive_substring_with_pipe_alternatives(
        #[case] pattern: &str,
        #[case] value: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(matches_pattern(pattern, &value), expected);
    }

    #[test]
    fn compiled_target_new_valid() {
        let ct = CustomTarget {
            role: "MenuItem".into(),
            subrole: Some("AXContentList".into()),
            label: Some(r"Save.*".into()),
            value: Some(r"\d+".into()),
            title: Some("File".into()),
            description: Some("desc".into()),
            size: Some((100.0, 50.0)),
            action: Some("AXPress".into()),
        };

        let compiled = CompiledTarget::new(&ct).expect("Valid regexes should compile");

        assert_eq!(compiled.role, "MenuItem");
        assert_eq!(compiled.subrole.as_deref(), Some("AXContentList"));
        assert!(compiled.label.is_some());
        assert!(compiled.value.is_some());
        assert!(compiled.title.is_some());
        assert!(compiled.description.is_some());
        assert_eq!(compiled.size, Some((100.0, 50.0)));
        assert_eq!(compiled.action.as_deref(), Some("AXPress"));
    }

    #[test]
    fn compiled_target_new_none_fields() {
        let ct = ct_role("AXButton");
        let compiled = CompiledTarget::new(&ct).expect("Should compile with all-None optionals");

        assert_eq!(compiled.role, "AXButton");
        assert!(compiled.subrole.is_none());
        assert!(compiled.label.is_none());
        assert!(compiled.value.is_none());
        assert!(compiled.title.is_none());
        assert!(compiled.description.is_none());
        assert!(compiled.size.is_none());
        assert!(compiled.action.is_none());
    }

    #[test]
    fn compiled_target_new_invalid_regex_returns_err() {
        // An unclosed bracket is an invalid regex pattern.
        let ct = CustomTarget {
            role: "Button".into(),
            title: Some("[invalid".into()),
            ..Default::default()
        };

        assert!(
            CompiledTarget::new(&ct).is_err(),
            "Invalid regex should produce an Err"
        );
    }

    /// `action` names an accessibility action to perform, not a pattern, so a
    /// `|` in it must survive verbatim instead of being read as alternatives.
    #[test]
    fn action_is_kept_verbatim_and_not_split_on_pipe() {
        let ct = CustomTarget {
            role: "MenuItem".into(),
            action: Some("press | highlight".into()),
            ..Default::default()
        };

        let compiled = CompiledTarget::new(&ct).unwrap();
        assert_eq!(compiled.action.as_deref(), Some("press | highlight"));
    }
}
