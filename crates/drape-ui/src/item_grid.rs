//! Pure item-grid presentation state and reference commands (R1-04).
#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Upper bound on retained item references, independent of rendering/virtualisation.
pub const MAX_ITEMS: usize = 10_000;
/// Upper bound on layout columns, even for extreme supplied dimensions.
pub const MAX_COLUMNS: usize = 256;

/// Invalid inputs leave an existing model unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridError {
    TooManyItems,
    DuplicateId,
    InvalidDimensions,
}

/// Toolkit-independent keyboard input. Ctrl+A adapters call `select_all`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Delete,
    Space,
}

/// Shift extends from an anchor; Ctrl preserves selection during navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
}

/// Requests for the caller; these values perform no opening, persistence or file I/O.
#[derive(Debug, PartialEq, Eq)]
pub enum GridCommand<Id> {
    Open(Id),
    Remove(Vec<Id>),
    Reorder(Vec<Id>),
}

/// Owned presentation state; IDs are opaque (including domain `Guid` values).
/// UI adapters apply the state on the Slint event loop; this model owns no UI objects.
pub struct ItemGrid<Id> {
    items: Vec<Id>,
    columns: usize,
    visible_rows: usize,
    focus: Option<usize>,
    anchor: Option<Id>,
    selected: HashSet<Id>,
}

impl<Id: Clone + Eq + Hash> ItemGrid<Id> {
    /// Focus/select the first item, if any. Dimensions use the same logical unit.
    /// Reject duplicate IDs, more than `MAX_ITEMS`, and invalid dimensions.
    pub fn new(
        items: impl IntoIterator<Item = Id>,
        available_width: f64,
        cell_size: f64,
        visible_rows: usize,
    ) -> Result<Self, GridError> {
        let columns = Self::column_count(available_width, cell_size)?;
        let items = Self::bounded_items(items)?;
        Ok(Self {
            focus: (!items.is_empty()).then_some(0),
            anchor: items.first().cloned(),
            selected: items.first().cloned().into_iter().collect(),
            items,
            columns,
            visible_rows: visible_rows.clamp(1, MAX_ITEMS),
        })
    }

    fn bounded_items(items: impl IntoIterator<Item = Id>) -> Result<Vec<Id>, GridError> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        for id in items {
            if result.len() == MAX_ITEMS {
                return Err(GridError::TooManyItems);
            }
            if !seen.insert(id.clone()) {
                return Err(GridError::DuplicateId);
            }
            result.push(id);
        }
        Ok(result)
    }

    fn column_count(width: f64, cell: f64) -> Result<usize, GridError> {
        if !width.is_finite() || width < 0.0 || !cell.is_finite() || cell <= 0.0 {
            return Err(GridError::InvalidDimensions);
        }
        Ok((width / cell).clamp(1.0, MAX_COLUMNS as f64) as usize)
    }

    /// Current caller-supplied order; command proposals do not change it.
    pub fn items(&self) -> &[Id] {
        &self.items
    }

    /// Number of columns, always within `1..=MAX_COLUMNS`.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Index of keyboard focus, absent only for an empty grid.
    pub fn focused_index(&self) -> Option<usize> {
        self.focus
    }

    /// Identity of keyboard focus, independent of selection.
    pub fn focused_id(&self) -> Option<&Id> {
        self.focus.and_then(|index| self.items.get(index))
    }

    /// Selected IDs in display order, never hash iteration order.
    pub fn selected_ids(&self) -> Vec<Id> {
        self.items
            .iter()
            .filter(|id| self.selected.contains(*id))
            .cloned()
            .collect()
    }

    /// Recompute columns without changing identity, focus, selection or anchor.
    pub fn resize(&mut self, available_width: f64, cell_size: f64) -> Result<(), GridError> {
        self.columns = Self::column_count(available_width, cell_size)?;
        Ok(())
    }

    /// Set page-navigation distance; zero means one row, large values are bounded.
    pub fn set_visible_rows(&mut self, rows: usize) {
        self.visible_rows = rows.clamp(1, MAX_ITEMS);
    }

    /// Reconcile membership/order atomically. Retain focus by ID; otherwise choose
    /// the nearest surviving old neighbour, preferring the next item on ties.
    /// If no old item survives, use the previous position clamped to the new list.
    /// Selection only loses missing IDs. A missing anchor resets to the new focus.
    pub fn replace_items(&mut self, items: impl IntoIterator<Item = Id>) -> Result<(), GridError> {
        let replacement = Self::bounded_items(items)?;
        let positions: HashMap<_, _> = replacement
            .iter()
            .enumerate()
            .map(|(index, id)| (id, index))
            .collect();
        let previous = self.focus.unwrap_or(0);
        let mut focus = self.focused_id().and_then(|id| positions.get(id).copied());
        if focus.is_none() {
            for distance in 1..self.items.len() {
                focus = self
                    .items
                    .get(previous.saturating_add(distance))
                    .and_then(|id| positions.get(id).copied())
                    .or_else(|| {
                        previous
                            .checked_sub(distance)
                            .and_then(|index| positions.get(&self.items[index]).copied())
                    });
                if focus.is_some() {
                    break;
                }
            }
        }
        self.focus = focus.or_else(|| {
            replacement
                .len()
                .checked_sub(1)
                .map(|last| previous.min(last))
        });
        self.selected.retain(|id| positions.contains_key(id));
        if self
            .anchor
            .as_ref()
            .is_none_or(|id| !positions.contains_key(id))
        {
            self.anchor = self.focus.map(|index| replacement[index].clone());
        }
        self.items = replacement;
        Ok(())
    }

    /// Select/focus a valid index. Ctrl toggles; Shift replaces a contiguous range;
    /// Ctrl+Shift adds that range. Invalid indices have no effect.
    pub fn select(&mut self, index: usize, modifiers: Modifiers) {
        let Some(id) = self.items.get(index).cloned() else {
            return;
        };
        if modifiers.shift {
            let anchor = self
                .anchor
                .as_ref()
                .and_then(|id| self.items.iter().position(|item| item == id))
                .unwrap_or(self.focus.unwrap_or(index));
            self.anchor = Some(self.items[anchor].clone());
            if !modifiers.ctrl {
                self.selected.clear();
            }
            self.selected.extend(
                self.items[anchor.min(index)..=anchor.max(index)]
                    .iter()
                    .cloned(),
            );
        } else {
            if modifiers.ctrl {
                if !self.selected.remove(&id) {
                    self.selected.insert(id.clone());
                }
            } else {
                self.selected.clear();
                self.selected.insert(id.clone());
            }
            self.anchor = Some(id);
        }
        self.focus = Some(index);
    }

    /// Select all references without moving focus or its range anchor.
    pub fn select_all(&mut self) {
        self.selected.extend(self.items.iter().cloned());
    }

    /// Handle navigation or produce a command. Horizontal arrows never wrap rows;
    /// vertical arrows clamp to the final item in an incomplete destination row.
    /// Ctrl+arrows move only focus; Space applies selection at the focused item.
    pub fn handle(&mut self, key: GridKey, modifiers: Modifiers) -> Option<GridCommand<Id>> {
        let index = self.focus?;
        let last = self.items.len() - 1;
        let target = match key {
            GridKey::Enter => return Some(GridCommand::Open(self.items[index].clone())),
            GridKey::Delete => {
                let ids = self.selected_ids();
                return (!ids.is_empty()).then_some(GridCommand::Remove(ids));
            }
            GridKey::Space => {
                self.select(index, modifiers);
                return None;
            }
            GridKey::Left if !index.is_multiple_of(self.columns) => index - 1,
            GridKey::Right if index % self.columns != self.columns - 1 => (index + 1).min(last),
            GridKey::Up if index >= self.columns => index - self.columns,
            GridKey::Down if index / self.columns < last / self.columns => {
                (index + self.columns).min(last)
            }
            GridKey::Home => 0,
            GridKey::End => last,
            GridKey::PageUp => index.saturating_sub(self.visible_rows * self.columns),
            GridKey::PageDown => (index + self.visible_rows * self.columns).min(last),
            _ => index,
        };
        if modifiers.ctrl && !modifiers.shift {
            self.focus = Some(target);
        } else {
            self.select(target, modifiers);
        }
        None
    }

    /// Propose a stable move. `to_index` is the insertion position in the list
    /// after removing selected items, clamped to its length. Apply an accepted
    /// proposal through `replace_items`; this method never persists or mutates.
    pub fn move_selected(&self, to_index: usize) -> Option<GridCommand<Id>> {
        let selected = self.selected_ids();
        if selected.is_empty() {
            return None;
        }
        let mut order: Vec<_> = self
            .items
            .iter()
            .filter(|id| !self.selected.contains(*id))
            .cloned()
            .collect();
        let target = to_index.min(order.len());
        order.splice(target..target, selected);
        Some(GridCommand::Reorder(order))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> ItemGrid<u32> {
        ItemGrid::new(0..8, 300.0, 100.0, 2).unwrap()
    }

    #[test]
    fn arrow_navigation_clamps_at_edges_for_any_column_count() {
        for columns in 1..=MAX_COLUMNS {
            let mut model = ItemGrid::new(0..17, columns as f64, 1.0, 2).unwrap();
            for index in 0_usize..17 {
                for (key, expected) in [
                    (
                        GridKey::Left,
                        if index.is_multiple_of(columns) {
                            index
                        } else {
                            index - 1
                        },
                    ),
                    (
                        GridKey::Right,
                        if index % columns == columns - 1 {
                            index
                        } else {
                            (index + 1).min(16)
                        },
                    ),
                    (
                        GridKey::Up,
                        if index < columns {
                            index
                        } else {
                            index - columns
                        },
                    ),
                    (
                        GridKey::Down,
                        if index / columns == 16 / columns {
                            index
                        } else {
                            (index + columns).min(16)
                        },
                    ),
                ] {
                    model.select(index, Modifiers::default());
                    assert_eq!(model.handle(key, Modifiers::default()), None);
                    assert_eq!(
                        model.focused_index(),
                        Some(expected),
                        "{columns}/{index}/{key:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn focus_moves_to_neighbour_after_removal() {
        let mut model = grid();
        model.select(3, Modifiers::default());
        model.select(
            4,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        model.replace_items([0, 1, 2, 3, 5, 6, 7]).unwrap();
        assert_eq!(model.focused_id(), Some(&5));
        assert_eq!(model.selected_ids(), vec![3]);
        model.replace_items([7, 5, 3]).unwrap();
        assert_eq!(model.focused_id(), Some(&5));
        model.select(2, Modifiers::default());
        model.replace_items([7, 5]).unwrap();
        assert_eq!(model.focused_id(), Some(&5));
        model.replace_items([]).unwrap();
        assert_eq!(model.focused_index(), None);
        assert!(model.selected_ids().is_empty());
        model.replace_items([42]).unwrap();
        assert_eq!(model.focused_id(), Some(&42));
    }

    #[test]
    fn shift_range_and_ctrl_toggle_selection() {
        let mut model = grid();
        model.select(2, Modifiers::default());
        model.select(
            5,
            Modifiers {
                shift: true,
                ctrl: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![2, 3, 4, 5]);
        model.select(
            1,
            Modifiers {
                shift: true,
                ctrl: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![1, 2]);
        model.select(
            2,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![1]);
        model.select(
            7,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![1, 7]);
        model.select(0, Modifiers::default());
        assert_eq!(model.selected_ids(), vec![0]);
    }

    #[test]
    fn move_selected_preserves_relative_order() {
        let mut model = grid();
        model.select(4, Modifiers::default());
        model.select(
            1,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(
            model.move_selected(3),
            Some(GridCommand::Reorder(vec![0, 2, 3, 1, 4, 5, 6, 7]))
        );
        assert_eq!(
            model.move_selected(0),
            Some(GridCommand::Reorder(vec![1, 4, 0, 2, 3, 5, 6, 7]))
        );
        assert_eq!(
            model.move_selected(usize::MAX),
            Some(GridCommand::Reorder(vec![0, 2, 3, 5, 6, 7, 1, 4]))
        );
        assert_eq!(model.items(), &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(model.focused_id(), Some(&1));
        model.select_all();
        assert_eq!(
            model.move_selected(8),
            Some(GridCommand::Reorder((0..8).collect()))
        );
    }

    #[test]
    fn enter_and_delete_emit_reference_commands_only() {
        let mut model = grid();
        model.select(3, Modifiers::default());
        model.select(
            1,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(
            model.handle(GridKey::Enter, Modifiers::default()),
            Some(GridCommand::Open(1))
        );
        assert_eq!(
            model.handle(GridKey::Delete, Modifiers::default()),
            Some(GridCommand::Remove(vec![1, 3]))
        );
        assert_eq!(model.items().len(), 8);
        assert_eq!(model.selected_ids(), vec![1, 3]);
        model.select(
            1,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        model.select(
            3,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.handle(GridKey::Delete, Modifiers::default()), None);
        assert_eq!(model.move_selected(0), None);
    }

    #[test]
    fn resize_recomputes_columns_without_losing_focus() {
        let mut model = grid();
        model.select(5, Modifiers::default());
        for (width, cell, expected) in [
            (90.0, 100.0, 1),
            (450.0, 100.0, 4),
            (0.0, 1.0, 1),
            (f64::MAX, f64::MIN_POSITIVE, MAX_COLUMNS),
        ] {
            model.resize(width, cell).unwrap();
            assert_eq!(model.columns(), expected);
            assert_eq!(model.focused_id(), Some(&5));
            assert_eq!(model.selected_ids(), vec![5]);
        }
    }

    #[test]
    fn home_end_and_pages_use_visible_rows_and_saturate() {
        let mut model = ItemGrid::new(0..23, 3.0, 1.0, 2).unwrap();
        for (key, expected) in [
            (GridKey::PageDown, 6),
            (GridKey::PageDown, 12),
            (GridKey::PageUp, 6),
            (GridKey::End, 22),
            (GridKey::PageDown, 22),
            (GridKey::Home, 0),
            (GridKey::PageUp, 0),
        ] {
            model.handle(key, Modifiers::default());
            assert_eq!(model.focused_index(), Some(expected));
        }
        model.set_visible_rows(usize::MAX);
        model.handle(GridKey::PageDown, Modifiers::default());
        assert_eq!(model.focused_index(), Some(22));
        model.set_visible_rows(0);
        model.handle(GridKey::PageUp, Modifiers::default());
        assert_eq!(model.focused_index(), Some(19));
    }

    #[test]
    fn invalid_replacements_and_dimensions_leave_state_unchanged() {
        let mut model = grid();
        assert!(matches!(
            ItemGrid::new(0..=MAX_ITEMS, 1.0, 1.0, 1),
            Err(GridError::TooManyItems)
        ));
        assert_eq!(
            model.replace_items(0..=MAX_ITEMS as u32),
            Err(GridError::TooManyItems)
        );
        assert_eq!(model.replace_items([2, 2]), Err(GridError::DuplicateId));
        for (width, cell) in [
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
            (-1.0, 1.0),
            (1.0, 0.0),
            (1.0, -1.0),
            (1.0, f64::NAN),
            (1.0, f64::INFINITY),
        ] {
            assert_eq!(model.resize(width, cell), Err(GridError::InvalidDimensions));
        }
        model.select(usize::MAX, Modifiers::default());
        assert_eq!(model.items(), &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(model.focused_id(), Some(&0));
        assert_eq!(model.columns(), 3);
        assert_eq!(
            ItemGrid::new(0..MAX_ITEMS, 1.0, 1.0, 1)
                .unwrap()
                .items()
                .len(),
            MAX_ITEMS
        );
    }

    #[test]
    fn empty_grid_has_no_focus_selection_or_commands() {
        let mut model = ItemGrid::<u32>::new([], 0.0, 1.0, 0).unwrap();
        for key in [
            GridKey::Left,
            GridKey::Right,
            GridKey::Up,
            GridKey::Down,
            GridKey::Home,
            GridKey::End,
            GridKey::PageUp,
            GridKey::PageDown,
            GridKey::Enter,
            GridKey::Delete,
            GridKey::Space,
        ] {
            assert_eq!(model.handle(key, Modifiers::default()), None);
            assert_eq!(model.focused_id(), None);
        }
        model.select_all();
        model.select(0, Modifiers::default());
        assert!(model.selected_ids().is_empty());
        assert_eq!(model.move_selected(0), None);
    }

    #[test]
    fn keyboard_modifiers_preserve_anchor_and_allow_focus_only_movement() {
        let mut model = grid();
        model.select(1, Modifiers::default());
        model.handle(
            GridKey::Right,
            Modifiers {
                shift: true,
                ctrl: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![1, 2]);
        model.handle(
            GridKey::Right,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.focused_id(), Some(&2)); // Right clamps at the row edge.
        model.handle(
            GridKey::Down,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.focused_id(), Some(&5));
        assert_eq!(model.selected_ids(), vec![1, 2]);
        model.handle(
            GridKey::Space,
            Modifiers {
                ctrl: true,
                shift: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![1, 2, 5]);
        model.replace_items([0, 1, 2, 6, 7]).unwrap();
        model.select(
            4,
            Modifiers {
                shift: true,
                ctrl: false,
            },
        );
        assert_eq!(model.selected_ids(), vec![6, 7]);
    }
}
