//! User tweaks stored as a minimal patch on top of a base preset.
//!
//! When the base preset changes upstream, the user's patched values still win
//! and everything they didn't touch follows the new base.

use crate::contrast::{check_contrast, ContrastIssue};
use crate::theme::{Theme, ThemeError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeOverride {
    /// Id of the preset this patch applies to.
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Changed leaves only, in theme-file layout (e.g. `palette.accent`).
    #[serde(default)]
    pub patch: toml::Table,
}

fn theme_table(t: &Theme) -> toml::Table {
    toml::Table::try_from(t).expect("theme converts to a TOML table")
}

fn merge(into: &mut toml::Table, patch: &toml::Table) {
    for (k, v) in patch {
        match (into.get_mut(k), v) {
            (Some(toml::Value::Table(dst)), toml::Value::Table(src)) => merge(dst, src),
            _ => {
                into.insert(k.clone(), v.clone());
            }
        }
    }
}

fn diff_tables(base: &toml::Table, edited: &toml::Table) -> toml::Table {
    let mut out = toml::Table::new();
    for (k, v) in edited {
        match (base.get(k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(e)) => {
                let d = diff_tables(b, e);
                if !d.is_empty() {
                    out.insert(k.clone(), toml::Value::Table(d));
                }
            }
            (Some(b), e) if b == e => {}
            _ => {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

impl ThemeOverride {
    pub fn from_toml_str(s: &str) -> Result<Self, ThemeError> {
        toml::from_str(s).map_err(|e| ThemeError::Parse(e.to_string()))
    }

    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("override serializes")
    }

    /// Merge the patch onto `base`, validate, and report readability problems
    /// (applied, not rejected: the user decides).
    pub fn apply(&self, base: &Theme) -> Result<(Theme, Vec<ContrastIssue>), ThemeError> {
        let mut table = theme_table(base);
        merge(&mut table, &self.patch);
        let text = toml::to_string(&table).map_err(|e| ThemeError::Parse(e.to_string()))?;
        let mut theme = Theme::from_toml_str(&text)?;
        if let Some(n) = &self.name {
            theme.meta.name = n.clone();
        }
        let issues = check_contrast(&theme.palette);
        Ok((theme, issues))
    }
}

/// The smallest patch that turns `base` into `edited`.
pub fn diff(base: &Theme, edited: &Theme) -> ThemeOverride {
    ThemeOverride {
        base: base.meta.id.clone(),
        name: None,
        patch: diff_tables(&theme_table(base), &theme_table(edited)),
    }
}
