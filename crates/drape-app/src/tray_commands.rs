// R0-09 lifecycle integration will wire this router into main.
#![cfg_attr(not(test), allow(dead_code))]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppCommand {
    OpenSettings,
    RestoreDesktopIcons,
    RequestRearm,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Admission {
    Queued,
    UnknownCommand,
    StaleGeneration,
    Shutdown,
    Duplicate,
    QueueFull,
    DeduplicationFull,
}

/// Serialized App-owned state; enqueue never calls UI or recovery effects.
/// Raw IDs are App-local: 1 = settings, 2 = restore, 3 = quit, 4 = rearm request.
/// Accepted delivery IDs remain reserved until a strictly newer generation.
pub(crate) struct TrayCommandRouter<const PENDING: usize, const DELIVERIES: usize> {
    generation: u64,
    closed: bool,
    pending: [Option<AppCommand>; PENDING],
    head: usize,
    len: usize,
    accepted: [u64; DELIVERIES],
    accepted_len: usize,
}

impl<const PENDING: usize, const DELIVERIES: usize> TrayCommandRouter<PENDING, DELIVERIES> {
    pub(crate) fn new(generation: u64) -> Self {
        Self {
            generation,
            closed: false,
            pending: [None; PENDING],
            head: 0,
            len: 0,
            accepted: [0; DELIVERIES],
            accepted_len: 0,
        }
    }

    /// Refusal leaves both pending work and replay protection unchanged.
    /// A full delivery ledger requires retiring the source generation, not eviction.
    pub(crate) fn enqueue(
        &mut self,
        generation: u64,
        delivery_id: u64,
        command_id: u32,
    ) -> Admission {
        if self.closed {
            return Admission::Shutdown;
        }
        if generation != self.generation {
            return Admission::StaleGeneration;
        }
        let command = match command_id {
            1 => AppCommand::OpenSettings,
            2 => AppCommand::RestoreDesktopIcons,
            3 => AppCommand::Quit,
            4 => AppCommand::RequestRearm,
            _ => return Admission::UnknownCommand,
        };
        if self.accepted[..self.accepted_len].contains(&delivery_id) {
            return Admission::Duplicate;
        }
        if self.len == PENDING {
            return Admission::QueueFull;
        }
        if self.accepted_len == DELIVERIES {
            return Admission::DeduplicationFull;
        }
        self.pending[(self.head + self.len) % PENDING] = Some(command);
        self.len += 1;
        self.accepted[self.accepted_len] = delivery_id;
        self.accepted_len += 1;
        Admission::Queued
    }

    /// The composition root must invoke this only on the App/Slint event loop.
    /// Remove before dispatch so even an unwinding consumer cannot replay an intent.
    pub(crate) fn drain_on_app_event_loop(&mut self, mut deliver: impl FnMut(AppCommand)) {
        while self.len > 0 {
            let command = self.pending[self.head].take();
            self.head = (self.head + 1) % PENDING;
            self.len -= 1;
            if let Some(command) = command {
                deliver(command);
            }
        }
    }

    /// Old queued intents are invalid once the source registration is replaced.
    /// Generation IDs must increase without wrapping for this router's lifetime.
    pub(crate) fn replace_generation(&mut self, generation: u64) -> bool {
        if self.closed || generation <= self.generation {
            return false;
        }
        self.clear_pending();
        self.accepted.fill(0);
        self.accepted_len = 0;
        self.generation = generation;
        true
    }

    pub(crate) fn shutdown(&mut self) {
        self.closed = true;
        self.clear_pending();
    }

    fn clear_pending(&mut self) {
        self.pending.fill(None);
        self.head = 0;
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_rearm_command_routes_to_request_rearm() {
        let mut router = TrayCommandRouter::<1, 2>::new(7);
        assert_eq!(router.enqueue(7, 10, 4), Admission::Queued);
        let mut delivered = Vec::new();
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::RequestRearm]);
        assert_eq!(router.enqueue(7, 10, 4), Admission::Duplicate);
    }

    #[test]
    fn tray_command_is_delivered_once_on_app_event_loop() {
        let mut router = TrayCommandRouter::<2, 8>::new(7);
        let mut delivered = Vec::new();
        assert_eq!(router.enqueue(7, 10, 1), Admission::Queued);
        assert_eq!(router.enqueue(7, 10, 3), Admission::Duplicate);
        assert!(delivered.is_empty());
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::OpenSettings]);
        assert_eq!(router.enqueue(7, 10, 1), Admission::Duplicate);
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::OpenSettings]);
    }

    #[test]
    fn stale_tray_generation_is_ignored() {
        let mut router = TrayCommandRouter::<2, 8>::new(7);
        assert_eq!(router.enqueue(6, 1, 1), Admission::StaleGeneration);
        assert_eq!(router.enqueue(8, 1, 1), Admission::StaleGeneration);
        assert_eq!(router.enqueue(7, 1, 1), Admission::Queued);
        assert!(router.replace_generation(8));
        assert!(!router.replace_generation(7));
        assert!(!router.replace_generation(8));
        assert_eq!(router.enqueue(7, 2, 1), Admission::StaleGeneration);
        assert_eq!(router.enqueue(8, 1, 3), Admission::Queued);
        let mut delivered = Vec::new();
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::Quit]);
    }

    #[test]
    fn unknown_tray_command_fails_closed() {
        let mut router = TrayCommandRouter::<1, 1>::new(7);
        for command_id in [0, 5, u32::MAX] {
            assert_eq!(router.enqueue(7, 1, command_id), Admission::UnknownCommand);
        }
        router.drain_on_app_event_loop(|_| panic!("unknown command delivered"));
        assert_eq!(router.enqueue(7, 1, 2), Admission::Queued);
        let mut delivered = Vec::new();
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::RestoreDesktopIcons]);
    }

    #[test]
    fn commands_after_shutdown_are_ignored() {
        let mut router = TrayCommandRouter::<2, 8>::new(7);
        assert_eq!(router.enqueue(7, 1, 1), Admission::Queued);
        router.shutdown();
        router.shutdown();
        assert_eq!(router.enqueue(7, 2, 2), Admission::Shutdown);
        assert!(!router.replace_generation(8));
        router.drain_on_app_event_loop(|_| panic!("command delivered after shutdown"));
    }

    #[test]
    fn full_queue_refuses_without_blocking() {
        let mut router = TrayCommandRouter::<2, 8>::new(7);
        assert_eq!(router.enqueue(7, 1, 1), Admission::Queued);
        assert_eq!(router.enqueue(7, 2, 2), Admission::Queued);
        for _ in 0..100 {
            assert_eq!(router.enqueue(7, 3, 3), Admission::QueueFull);
        }
        let mut delivered = Vec::new();
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(
            delivered,
            [AppCommand::OpenSettings, AppCommand::RestoreDesktopIcons]
        );
        assert_eq!(router.enqueue(7, 3, 3), Admission::Queued);
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered.last(), Some(&AppCommand::Quit));
    }

    #[test]
    fn unordered_delivery_ids_are_deduplicated_after_drain() {
        let mut router = TrayCommandRouter::<2, 8>::new(7);
        assert_eq!(router.enqueue(7, u64::MAX, 1), Admission::Queued);
        assert_eq!(router.enqueue(7, 0, 3), Admission::Queued);
        let mut delivered = Vec::new();
        router.drain_on_app_event_loop(|command| delivered.push(command));
        assert_eq!(delivered, [AppCommand::OpenSettings, AppCommand::Quit]);
        assert_eq!(router.enqueue(7, u64::MAX, 1), Admission::Duplicate);
        assert_eq!(router.enqueue(7, 0, 3), Admission::Duplicate);
    }

    #[test]
    fn deduplication_capacity_refuses_without_forgetting_deliveries() {
        let mut router = TrayCommandRouter::<1, 1>::new(7);
        assert_eq!(router.enqueue(7, 1, 1), Admission::Queued);
        router.drain_on_app_event_loop(|_| {});
        assert_eq!(router.enqueue(7, 2, 3), Admission::DeduplicationFull);
        assert_eq!(router.enqueue(7, 1, 1), Admission::Duplicate);
        assert!(router.replace_generation(8));
        assert_eq!(router.enqueue(8, 2, 3), Admission::Queued);
    }

    #[test]
    fn zero_capacities_refuse_without_panicking() {
        let mut no_queue = TrayCommandRouter::<0, 1>::new(7);
        assert_eq!(no_queue.enqueue(7, 1, 1), Admission::QueueFull);
        no_queue.drain_on_app_event_loop(|_| panic!("zero capacity delivered"));
        let mut no_history = TrayCommandRouter::<1, 0>::new(7);
        assert_eq!(no_history.enqueue(7, 1, 1), Admission::DeduplicationFull);
        no_history.drain_on_app_event_loop(|_| panic!("zero history delivered"));
    }
}
