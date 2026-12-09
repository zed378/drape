//! Slint adapter for the platform-free item grid (R1-04).
#![cfg_attr(not(test), allow(dead_code))]
#![forbid(unsafe_code)]

use crate::generated::ItemCell;
use crate::item_grid::{GridCommand, GridKey, ItemGrid, Modifiers};
use slint::{Model, VecModel};

/// Translate Slint key names into the toolkit-independent grid vocabulary.
pub fn key_to_grid_key(key: &str) -> Option<GridKey> {
    match key {
        "Left" | "ArrowLeft" => Some(GridKey::Left),
        "Right" | "ArrowRight" => Some(GridKey::Right),
        "Up" | "ArrowUp" => Some(GridKey::Up),
        "Down" | "ArrowDown" => Some(GridKey::Down),
        "Home" => Some(GridKey::Home),
        "End" => Some(GridKey::End),
        "PageUp" => Some(GridKey::PageUp),
        "PageDown" => Some(GridKey::PageDown),
        "Enter" => Some(GridKey::Enter),
        "Delete" => Some(GridKey::Delete),
        "Space" => Some(GridKey::Space),
        _ => None,
    }
}

/// UI-facing snapshot of one grid cell.
pub type Cell = ItemCell;

/// Keeps Slint's model synchronized with an [`ItemGrid`] without executing commands.
pub struct ItemGridAdapter<Id> {
    grid: ItemGrid<Id>,
    labels: Vec<String>,
    model: VecModel<ItemCell>,
}

impl<Id: Clone + Eq + std::hash::Hash> ItemGridAdapter<Id> {
    /// Create an adapter with labels in the same order as the grid IDs.
    pub fn new(grid: ItemGrid<Id>, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let labels = labels.into_iter().map(Into::into).collect();
        let mut adapter = Self {
            grid,
            labels,
            model: VecModel::default(),
        };
        adapter.rebuild_model();
        adapter
    }

    /// Current cell snapshots, useful to callers that do not create a window.
    pub fn cells(&self) -> Vec<ItemCell> {
        self.model.iter().collect()
    }

    /// The model owned by this adapter for binding to `ItemGridView`.
    pub fn model(&self) -> &VecModel<ItemCell> {
        &self.model
    }

    /// Current IDs in caller-supplied display order.
    pub fn item_ids(&self) -> &[Id] {
        self.grid.items()
    }

    /// Forward one Slint key callback and return any proposed command to the caller.
    pub fn handle_key(&mut self, key: &str, modifiers: Modifiers) -> Option<GridCommand<Id>> {
        if modifiers.ctrl && key.eq_ignore_ascii_case("a") {
            self.grid.select_all();
            self.rebuild_model();
            return None;
        }
        let command =
            key_to_grid_key(key).and_then(|grid_key| self.grid.handle(grid_key, modifiers));
        self.rebuild_model();
        command
    }

    fn rebuild_model(&mut self) {
        let focused = self.grid.focused_index();
        let selected = self.grid.selected_ids();
        let cells: Vec<ItemCell> = self
            .grid
            .items()
            .iter()
            .enumerate()
            .map(|(index, id)| ItemCell {
                label: self.labels.get(index).cloned().unwrap_or_default().into(),
                selected: selected.iter().any(|selected_id| selected_id == id),
                focused: focused == Some(index),
            })
            .collect();
        self.model.set_vec(cells);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_map_to_grid_keys_and_unknown_keys_are_ignored() {
        assert_eq!(key_to_grid_key("Left"), Some(GridKey::Left));
        assert_eq!(key_to_grid_key("ArrowRight"), Some(GridKey::Right));
        assert_eq!(key_to_grid_key("Home"), Some(GridKey::Home));
        assert_eq!(key_to_grid_key("PageDown"), Some(GridKey::PageDown));
        assert_eq!(key_to_grid_key("Delete"), Some(GridKey::Delete));
        assert_eq!(key_to_grid_key("Enter"), Some(GridKey::Enter));
        assert_eq!(key_to_grid_key("Space"), Some(GridKey::Space));
        assert_eq!(key_to_grid_key("F2"), None);
    }

    #[test]
    fn cells_reflect_focus_and_selection() {
        let grid = ItemGrid::new([10_u32, 20, 30], 300.0, 100.0, 1).unwrap();
        let adapter = ItemGridAdapter::new(grid, ["one", "two", "three"]);
        let cells = adapter.cells();
        assert_eq!(cells.len(), 3);
        assert!(cells[0].focused);
        assert!(cells[0].selected);
        assert!(!cells[1].focused);
        assert!(!cells[1].selected);
    }

    #[test]
    fn commands_are_returned_not_executed() {
        let mut adapter = ItemGridAdapter::new(
            ItemGrid::new([10_u32, 20], 200.0, 100.0, 1).unwrap(),
            ["one", "two"],
        );
        assert_eq!(
            adapter.handle_key("Enter", Modifiers::default()),
            Some(GridCommand::Open(10))
        );
        assert_eq!(adapter.item_ids(), &[10, 20]);
    }
}
