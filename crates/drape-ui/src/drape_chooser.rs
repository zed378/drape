//! Keyboard chooser for explicit cross-window focus requests (R0-07).
#![forbid(unsafe_code)]

/// Maximum display title length in Unicode scalar values, including the ellipsis.
pub const MAX_DISPLAY_TITLE_CHARS: usize = 128;

/// Keyboard input, independent of toolkit key codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooserAction {
    Up,
    Down,
    Home,
    End,
    Enter,
    Escape,
    /// Append a character to the title prefix; control characters are ignored.
    TypeAhead(char),
}

/// Requests for the caller; the model never activates or closes a native window.
#[derive(Debug, PartialEq, Eq)]
pub enum ChooserOutcome<Id> {
    None,
    Focus(Id),
    /// Close the chooser and restore previous focus where possible.
    Cancelled,
}

/// Read-only row with an opaque identity and a bounded display title.
pub struct DrapeEntry<Id> {
    id: Id,
    title: String,
    search_title: String,
}

impl<Id> DrapeEntry<Id> {
    /// Return the identity supplied by the caller, without interpreting it.
    pub fn id(&self) -> &Id {
        &self.id
    }

    /// Return the display title, truncated with an ellipsis if necessary.
    /// The bound counts scalar values, not grapheme clusters or rendered width.
    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Selection model for a chooser entered through tray or Settings.
/// Arrow keys clamp at either end; independent windows are not traversed by Tab.
/// The caller must supply unique IDs. Duplicate titles are allowed.
pub struct DrapeChooser<Id> {
    entries: Vec<DrapeEntry<Id>>,
    selected: Option<usize>,
    prefix: String,
}

impl<Id: Clone + Eq> DrapeChooser<Id> {
    /// Build rows in caller-supplied order, selecting the first row if present.
    pub fn new(entries: impl IntoIterator<Item = (Id, String)>) -> Self {
        let entries: Vec<_> = entries
            .into_iter()
            .map(|(id, title)| {
                let mut chars = title.chars();
                let mut display: String = chars.by_ref().take(MAX_DISPLAY_TITLE_CHARS).collect();
                if chars.next().is_some() {
                    display.pop();
                    display.push('\u{2026}');
                }
                DrapeEntry {
                    id,
                    title: display,
                    search_title: title.to_lowercase(),
                }
            })
            .collect();
        Self {
            selected: (!entries.is_empty()).then_some(0),
            entries,
            prefix: String::new(),
        }
    }

    /// Return rows for presentation; mutation goes through `replace_entries`.
    pub fn entries(&self) -> &[DrapeEntry<Id>] {
        &self.entries
    }

    /// Return a valid row index, or `None` when the chooser is empty.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Preserve the selected ID across reordering and renaming. If it disappears,
    /// select its previous row position, clamped to the new last row.
    /// Replacing all rows also resets type-ahead.
    pub fn replace_entries(&mut self, entries: impl IntoIterator<Item = (Id, String)>) {
        let mut replacement = Self::new(entries);
        if !replacement.entries.is_empty() {
            replacement.selected = self
                .selected
                .and_then(|index| self.entries.get(index))
                .and_then(|old| {
                    replacement
                        .entries
                        .iter()
                        .position(|entry| entry.id == old.id)
                })
                .or_else(|| {
                    Some(
                        self.selected
                            .unwrap_or(0)
                            .min(replacement.entries.len() - 1),
                    )
                });
        }
        *self = replacement;
    }

    /// Reset a typing sequence, for example after a caller-controlled timeout.
    /// The model itself reads no clock.
    pub fn clear_type_ahead(&mut self) {
        self.prefix.clear();
    }

    /// Apply input and emit an explicit request only on Enter or Escape.
    /// Navigation, Enter and Escape reset the typing sequence. A failed prefix
    /// restarts with the latest character; no match preserves the selection.
    /// Matching uses Unicode lowercase, not locale-specific full case folding.
    pub fn handle(&mut self, action: ChooserAction) -> ChooserOutcome<Id> {
        if !matches!(action, ChooserAction::TypeAhead(_)) {
            self.clear_type_ahead();
        }
        match action {
            ChooserAction::Up => {
                self.selected = self.selected.map(|index| index.saturating_sub(1));
            }
            ChooserAction::Down => {
                self.selected = self
                    .selected
                    .map(|index| (index + 1).min(self.entries.len() - 1));
            }
            ChooserAction::Home => self.selected = (!self.entries.is_empty()).then_some(0),
            ChooserAction::End => self.selected = self.entries.len().checked_sub(1),
            ChooserAction::Enter => {
                return self
                    .selected
                    .and_then(|index| self.entries.get(index))
                    .map_or(ChooserOutcome::None, |entry| {
                        ChooserOutcome::Focus(entry.id.clone())
                    });
            }
            ChooserAction::Escape => return ChooserOutcome::Cancelled,
            ChooserAction::TypeAhead(character) => {
                if character.is_control() {
                    return ChooserOutcome::None;
                }
                let remaining = MAX_DISPLAY_TITLE_CHARS - self.prefix.chars().count();
                if remaining == 0 {
                    return ChooserOutcome::None;
                }
                self.prefix.extend(character.to_lowercase().take(remaining));
                let mut found = self.prefix_match();
                if found.is_none() {
                    self.prefix = character.to_lowercase().collect();
                    found = self.prefix_match();
                }
                if let Some(index) = found {
                    self.selected = Some(index);
                }
            }
        }
        ChooserOutcome::None
    }

    fn prefix_match(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.search_title.starts_with(&self.prefix))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chooser() -> DrapeChooser<u32> {
        DrapeChooser::new([
            (42, "Work".into()),
            (7, "Personal".into()),
            (99, "Reference".into()),
        ])
    }

    #[test]
    fn chooser_selects_any_drape_without_mouse() {
        let mut model = chooser();
        for id in [42, 7, 99] {
            assert_eq!(
                model.handle(ChooserAction::Enter),
                ChooserOutcome::Focus(id)
            );
            assert_eq!(model.handle(ChooserAction::Down), ChooserOutcome::None);
        }
        model.handle(ChooserAction::Home);
        assert_eq!(
            model.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(42)
        );
        model.handle(ChooserAction::End);
        assert_eq!(
            model.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(99)
        );
    }

    #[test]
    fn arrow_keys_wrap_or_clamp_consistently() {
        let mut model = chooser();
        for _ in 0..5 {
            model.handle(ChooserAction::Up);
            assert_eq!(model.selected_index(), Some(0));
        }
        model.handle(ChooserAction::Down);
        assert_eq!(model.selected_index(), Some(1));
        model.handle(ChooserAction::End);
        for _ in 0..5 {
            model.handle(ChooserAction::Down);
            assert_eq!(model.selected_index(), Some(2));
        }
        model.handle(ChooserAction::Up);
        assert_eq!(model.selected_index(), Some(1));
        let mut single = DrapeChooser::new([(5, "Only".into())]);
        single.handle(ChooserAction::Up);
        single.handle(ChooserAction::Down);
        assert_eq!(
            single.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(5)
        );
    }

    #[test]
    fn type_ahead_selects_by_title_prefix_case_insensitively() {
        let mut model = DrapeChooser::new([
            (1, "Personal".into()),
            (2, "Projects".into()),
            (3, "\u{c9}tudes".into()),
        ]);
        model.handle(ChooserAction::TypeAhead('p'));
        assert_eq!(model.selected_index(), Some(0));
        model.handle(ChooserAction::TypeAhead('R'));
        assert_eq!(model.handle(ChooserAction::Enter), ChooserOutcome::Focus(2));
        model.handle(ChooserAction::TypeAhead('\u{e9}'));
        assert_eq!(model.handle(ChooserAction::Enter), ChooserOutcome::Focus(3));
        model.handle(ChooserAction::TypeAhead('x'));
        assert_eq!(model.selected_index(), Some(2));
    }

    #[test]
    fn removed_selected_drape_moves_selection_safely() {
        let mut model = chooser();
        model.handle(ChooserAction::Down);
        model.replace_entries([(42, "Work".into()), (99, "Reference".into())]);
        assert_eq!(
            model.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(99)
        );
        model.replace_entries([(42, "Work".into())]);
        assert_eq!(
            model.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(42)
        );
        model.replace_entries([]);
        assert_eq!(model.selected_index(), None);
        assert_eq!(model.handle(ChooserAction::Enter), ChooserOutcome::None);
        model.replace_entries([(8, "New".into())]);
        assert_eq!(model.handle(ChooserAction::Enter), ChooserOutcome::Focus(8));
    }

    #[test]
    fn empty_chooser_yields_no_focus_request() {
        let mut model = DrapeChooser::<u32>::new([]);
        for action in [
            ChooserAction::Up,
            ChooserAction::Down,
            ChooserAction::Home,
            ChooserAction::End,
            ChooserAction::TypeAhead('a'),
            ChooserAction::Enter,
        ] {
            assert_eq!(model.handle(action), ChooserOutcome::None);
            assert_eq!(model.selected_index(), None);
        }
        assert_eq!(
            model.handle(ChooserAction::Escape),
            ChooserOutcome::Cancelled
        );
    }

    #[test]
    fn reordered_and_renamed_selection_preserves_opaque_id() {
        let mut model = chooser();
        model.handle(ChooserAction::Down);
        model.replace_entries([(7, "Renamed".into()), (42, "Work".into())]);
        assert_eq!(model.selected_index(), Some(0));
        assert_eq!(model.entries()[0].id(), &7);
        assert_eq!(model.entries()[0].title(), "Renamed");
        assert_eq!(model.handle(ChooserAction::Enter), ChooserOutcome::Focus(7));
    }

    #[test]
    fn display_titles_are_bounded_without_changing_focus_identity() {
        let long_title = "\u{1f980}".repeat(MAX_DISPLAY_TITLE_CHARS + 10);
        let mut model = DrapeChooser::new([(77, long_title), (88, "Short".into())]);
        let title = model.entries()[0].title();
        assert_eq!(title.chars().count(), MAX_DISPLAY_TITLE_CHARS);
        assert!(title.ends_with('\u{2026}'));
        assert_eq!(model.entries()[1].title(), "Short");
        assert_eq!(
            model.handle(ChooserAction::Enter),
            ChooserOutcome::Focus(77)
        );
        let exact = "x".repeat(MAX_DISPLAY_TITLE_CHARS);
        model.replace_entries([(77, exact.clone())]);
        assert_eq!(model.entries()[0].title(), exact);
    }

    #[test]
    fn escape_cancels_and_navigation_resets_type_ahead() {
        let mut model = chooser();
        model.handle(ChooserAction::TypeAhead('p'));
        assert_eq!(
            model.handle(ChooserAction::Escape),
            ChooserOutcome::Cancelled
        );
        model.handle(ChooserAction::TypeAhead('w'));
        assert_eq!(model.selected_index(), Some(0));
        model.handle(ChooserAction::End);
        model.handle(ChooserAction::TypeAhead('p'));
        assert_eq!(model.selected_index(), Some(1));
        model.clear_type_ahead();
        model.handle(ChooserAction::TypeAhead('r'));
        assert_eq!(model.selected_index(), Some(2));
    }
}
