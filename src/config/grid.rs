//! The recursive grid's geometry and look.

use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGColor;
use serde::{Deserialize, Serialize};

use super::keys::GridKeys;
use super::theme::{
    cgcolor_format, color_from_hex, default_hint_bg, default_hint_fg, default_hint_font,
    nsfont_format,
};

/// The look and the size of the recursive grid used by
/// [`WorkFlowAction::GridMove`](crate::config::WorkFlowAction::GridMove) and
/// [`WorkFlowAction::GridDrag`](crate::config::WorkFlowAction::GridDrag).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GridConfig {
    #[serde(default = "default_grid_rows")]
    pub rows: u8,
    #[serde(default = "default_grid_cols")]
    pub cols: u8,
    /// Keys labelling the cells, in reading order.
    #[serde(default = "default_grid_keys")]
    pub keys: GridKeys,
    #[serde(with = "nsfont_format", default = "default_hint_font")]
    pub font: Retained<NSFont>,
    #[serde(with = "cgcolor_format", default = "default_grid_bg")]
    pub grid_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_hint_bg")]
    pub badge_bg_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_hint_fg")]
    pub badge_fg_color: CFRetained<CGColor>,
}

impl GridConfig {
    /// A homerow block: `uio` / `jkl` / `nm/`, which reads as a 3x3 grid on the
    /// keyboard it is typed on.
    pub const DEFAULT_KEYS: &'static str = "UIOJKLNM/";

    /// The size the config asks for, before [`Self::dims`] trims it.
    fn wanted(&self) -> (usize, usize) {
        (self.rows.max(1) as usize, self.cols.max(1) as usize)
    }

    /// The grid as it will be drawn. One key addresses one cell, so a grid
    /// needing more cells than the alphabet has keys is trimmed.
    pub fn dims(&self) -> (usize, usize) {
        let (rows, cols) = self.wanted();
        let base = self.keys.base();
        if rows * cols <= base {
            return (rows, cols);
        }
        let trimmed_rows = rows.min(base);
        (trimmed_rows, (base / trimmed_rows).max(1))
    }

    /// The configured keys, trimmed to one per cell, in reading order.
    fn cell_keys(&self) -> impl Iterator<Item = char> + '_ {
        let (rows, cols) = self.dims();
        self.keys.as_str().chars().take(rows * cols)
    }

    /// One label per cell, in reading order. The trim is reported here rather
    /// than in [`Self::dims`], which a run reads on every key.
    pub fn labels(&self) -> Vec<char> {
        let labels: Vec<char> = self.cell_keys().collect();
        let (rows, cols) = self.wanted();
        if labels.len() < rows * cols {
            let (trimmed_rows, trimmed_cols) = self.dims();
            log::warn!(
                "grid: {rows}x{cols} needs {} keys but only {} are configured, \
                 using {trimmed_rows}x{trimmed_cols}",
                rows * cols,
                self.keys.base()
            );
        }
        labels
    }

    /// The index of the cell `key` labels, if it labels one.
    pub fn label_index(&self, key: char) -> Option<usize> {
        self.cell_keys().position(|c| c == key)
    }
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            rows: default_grid_rows(),
            cols: default_grid_cols(),
            keys: default_grid_keys(),
            font: default_hint_font(),
            grid_color: default_grid_bg(),
            badge_bg_color: default_hint_bg(),
            badge_fg_color: default_hint_fg(),
        }
    }
}

fn default_grid_rows() -> u8 {
    3
}
fn default_grid_cols() -> u8 {
    3
}
fn default_grid_keys() -> GridKeys {
    GridKeys::from(GridConfig::DEFAULT_KEYS)
}
fn default_grid_bg() -> CFRetained<CGColor> {
    color_from_hex("#c0caf560")
}
pub(super) fn default_grid_config() -> GridConfig {
    GridConfig::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GlyphlowConfig;
    use rstest::rstest;

    /// A grid needing more cells than the alphabet has keys is trimmed: whole rows
    /// are kept, columns are dropped. Every case is over the default nine keys.
    #[rstest]
    #[case::exactly_fits(3, 3, (3, 3))]
    #[case::one_row_past_the_alphabet(4, 4, (4, 2))]
    #[case::wide_keeps_a_single_row(1, 20, (1, 9))]
    #[case::tall_keeps_a_single_column(5, 5, (5, 1))]
    #[case::nothing_configured_is_one_cell(0, 0, (1, 1))]
    fn grid_dims_trim_to_the_keys_available(
        #[case] rows: u8,
        #[case] cols: u8,
        #[case] expected: (usize, usize),
    ) {
        let grid = GridConfig {
            rows,
            cols,
            ..Default::default()
        };
        assert_eq!(grid.dims(), expected);

        // Whatever it settles on, the grid must stay drawable.
        let (rows, cols) = grid.dims();
        assert!(rows * cols <= grid.keys.base());
        assert_eq!(grid.labels().len(), rows * cols);
    }

    /// `labels` is what the overlay draws and `label_index` is what a keystroke
    /// looks up: a key the trim left over must address nothing.
    #[test]
    fn grid_labels_and_label_index_agree() {
        // 4x4 over nine keys trims to 4x2, which leaves a key unused.
        let grid = GridConfig {
            rows: 4,
            cols: 4,
            ..Default::default()
        };

        let labels = grid.labels();
        let keys = grid.keys.as_str().chars().collect::<Vec<_>>();
        let unused = &keys[labels.len()..];
        assert!(!unused.is_empty(), "the trim should leave a key over");

        for (idx, label) in labels.iter().enumerate() {
            assert_eq!(grid.label_index(*label), Some(idx));
        }
        for key in unused {
            assert_eq!(grid.label_index(*key), None, "{key:?} labels no cell");
        }
    }

    /// `/` starts a search in the hint modes but means nothing to the grid, which
    /// is why `HintKeys` carries its usable set as a const parameter.
    #[test]
    fn grid_keys_keep_the_slash_that_hint_keys_drop() {
        assert!(
            GridKeys::from(GridConfig::DEFAULT_KEYS)
                .as_str()
                .contains('/')
        );
        assert!(
            !super::super::HintKeys::new(GridConfig::DEFAULT_KEYS)
                .as_str()
                .contains('/')
        );

        // A partial table is enough, and the slash survives the round trip.
        let config: GlyphlowConfig = toml::from_str("[grid]\nkeys = \"uio/jkl\"").unwrap();
        assert_eq!(config.grid.keys.as_str(), "UIO/JKL");
        assert_eq!((config.grid.rows, config.grid.cols), (3, 3));

        let config: GlyphlowConfig = toml::from_str("[grid]\nrows = 4").unwrap();
        assert_eq!((config.grid.rows, config.grid.cols), (4, 3));

        let default = GlyphlowConfig::default();
        let toml_str = toml::to_string(&default).unwrap();
        let reloaded: GlyphlowConfig = toml::from_str(&toml_str).unwrap();
        assert_eq!(reloaded.grid.keys, default.grid.keys);
        assert!(reloaded.grid.keys.as_str().contains('/'));
    }
}
