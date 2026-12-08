# R0-06 asynchronous icon request handoff

Date: 2026-11-30. Owner session: a05_icon_requests, shell-engineer-windows.
The owner requested ten agent sessions, each capped at 20 assistant turns.
Root owns task/index/changelog updates. Existing dirty changes are preserved.

## Scope and contract

This bounded R0-06 continuation adds a shell-local pending-request handle to
the existing single-threaded icon worker. Submission uses the existing finite
queue and does not wait for COM extraction. Polling observes one response
without blocking; explicit cancellation and handle abandonment reject stale
work. Queued cancellation avoids the probe; an in-flight probe retains its
native owners until it returns. The synchronous load API remains available.

No Core interface, capability, dependency, native icon visibility or UI image
conversion changes. Responses remain owned raw DIB bytes with unverified pixel
semantics; operation/item identities are preserved. Worker destruction still
joins and must occur after desktop restoration. This introduces no safe
interruption mechanism for arbitrary COM/native shell extensions.

Spec refs: [Windows enumeration/icons](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[testing](../../docs/TESTING/00-TESTING-STRATEGY.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[task](../../TASKS/RUST-MIGRATION.md).

## Tests-first handoff

Four regressions were authored before implementation; the initial public
submission/polling scaffold returns Unavailable so the first test can fail at
a compiled behavioral assertion rather than missing API names:

- asynchronous_submission_returns_before_probe_and_preserves_identity
- pending_cancellation_and_drop_skip_queued_native_probes
- pending_in_flight_cancellation_does_not_wait_for_native_release
- asynchronous_submission_preserves_pre_cancellation_and_queue_bounds

The test probe is synthetic and never invokes COM or a real user file. Release
guards ensure assertion unwinding cannot strand a blocked synthetic probe.
Sole QA a04_initial_qa receives the exact RED command before production edits:
`rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked icon_worker::tests::asynchronous_submission_returns_before_probe_and_preserves_identity`.
Initial QA reached its session ceiling with the compiled RED process live;
sole successor a07_continuation_qa confirmed compilation succeeded and the
test failed at the intended submission assertion with Unavailable. Only after
that message, the author implemented submit/poll/cancel/Drop abandonment and
routed synchronous load through the same bounded submit path. Source is now
frozen for QA; no author test/build/format/Clippy/coverage command was run.

QA has explicit scoped rustfmt delegation for icon_worker.rs. Required focused
GREEN: `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked icon_worker::tests`.
A meaningful mutation removes `self.cancel()` from PendingShellIcon::drop;
pending_cancellation_and_drop_skip_queued_native_probes must then fail its
probe-call count assertion. Restore exact source bytes before integrated gates.
GREEN, mutation, source review and integrated evidence remain QA obligations.
Author implementation/handoff completes within the 20-turn session cap.

## Limits and remaining acceptance

The pending handle has one bounded response slot; caller-retained results and
request limits remain caller-owned resources, not a globally bounded pixel
cache. No busy polling policy or UI timer is installed. Native provider
hydration, overlay/pixel quality, cold/warm throughput, COM lifetime fault
matrix and the Windows 10/11 DPI/monitor evidence remain pending. Full R0-06
acceptance, commit/merge and DONE are not claimed.
