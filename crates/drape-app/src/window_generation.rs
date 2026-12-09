#![cfg_attr(not(test), allow(dead_code))]
// R0-07 will wire generation checks into window completion dispatch.

use std::collections::BTreeMap;

/// Identifies the window instance for which a completion was issued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowTicket {
    pub(crate) window: u64,
    pub(crate) generation: u64,
}

/// The window ID has consumed all generations and cannot be registered again.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct GenerationExhausted;

#[derive(Default)]
struct WindowState {
    generation: u64,
    active: bool,
}

/// Keep one registry alive across window close/recreate cycles.
///
/// Retired entries retain their generation so pending tickets cannot become
/// valid again when the same opaque window ID is reused.
#[derive(Default)]
pub(crate) struct WindowGenerations {
    windows: BTreeMap<u64, WindowState>,
}

impl WindowGenerations {
    /// Replaces any active instance with a fresh generation.
    ///
    /// Exhaustion retires the ID permanently and invalidates its last ticket.
    pub(crate) fn register(&mut self, window: u64) -> Result<WindowTicket, GenerationExhausted> {
        let state = self.windows.entry(window).or_default();
        state.active = false;
        state.generation = state.generation.checked_add(1).ok_or(GenerationExhausted)?;
        state.active = true;
        Ok(WindowTicket {
            window,
            generation: state.generation,
        })
    }

    /// Invalidates outstanding completions; unknown IDs are harmless.
    pub(crate) fn retire(&mut self, window: u64) {
        if let Some(state) = self.windows.get_mut(&window) {
            state.active = false;
        }
    }

    /// Check on the event loop immediately before applying a completion.
    pub(crate) fn accept(&self, ticket: WindowTicket) -> bool {
        self.windows
            .get(&ticket.window)
            .is_some_and(|state| state.active && state.generation == ticket.generation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_recreate_rejects_stale_completion() {
        let mut windows = WindowGenerations::default();
        let old = windows.register(7).unwrap();
        let pending = [(old, "icon"), (old, "drop"), (old, "effect")];
        assert!(windows.accept(old));

        windows.retire(7);
        let current = windows.register(7).unwrap();
        let mut applied = Vec::new();
        for (ticket, result) in pending {
            if windows.accept(ticket) {
                applied.push(result);
            }
        }
        assert!(applied.is_empty());
        assert_eq!(current.window, old.window);
        assert!(current.generation > old.generation);
        assert!(windows.accept(current));
    }

    #[test]
    fn retired_window_rejects_all_tickets() {
        let mut windows = WindowGenerations::default();
        let first = windows.register(7).unwrap();
        let latest = windows.register(7).unwrap();
        windows.retire(7);
        windows.retire(7);
        assert!(!windows.accept(first));
        assert!(!windows.accept(latest));
    }

    #[test]
    fn unknown_window_ticket_is_rejected() {
        let mut windows = WindowGenerations::default();
        let known = windows.register(7).unwrap();
        windows.retire(99);
        assert!(!windows.accept(WindowTicket {
            window: 99,
            generation: known.generation,
        }));
        assert!(windows.accept(known));
    }

    #[test]
    fn generation_overflow_fails_closed() {
        let mut windows = WindowGenerations::default();
        windows.windows.insert(
            7,
            WindowState {
                generation: u64::MAX - 1,
                active: false,
            },
        );
        let last = windows.register(7).unwrap();
        assert_eq!(last.generation, u64::MAX);
        assert!(windows.accept(last));
        assert_eq!(windows.register(7), Err(GenerationExhausted));
        assert!(!windows.accept(last));
        assert!(!windows.accept(WindowTicket {
            window: 7,
            generation: 0,
        }));
        windows.retire(7);
        assert_eq!(windows.register(7), Err(GenerationExhausted));
        let other = windows.register(8).unwrap();
        assert!(windows.accept(other));
    }

    #[test]
    fn registration_replaces_even_an_active_generation() {
        let mut windows = WindowGenerations::default();
        let old = windows.register(7).unwrap();
        let current = windows.register(7).unwrap();
        assert!(!windows.accept(old));
        assert!(windows.accept(current));
    }

    #[test]
    fn retiring_one_window_preserves_another() {
        let mut windows = WindowGenerations::default();
        let first = windows.register(7).unwrap();
        let second = windows.register(8).unwrap();
        windows.retire(7);
        assert!(!windows.accept(first));
        assert!(windows.accept(second));
    }
}
