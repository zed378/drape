# Ten-agent continuation: sole continuation QA

Date: 2026-11-30. Agent a07_continuation_qa (7 of 10) owns the sole sequential
verification queue after a04's 20-turn handoff. This session also ends within
20 assistant turns. Existing dirty work is preserved; no commit/merge/DONE.

## Prior process completion and icon tests-first RED

The predecessor's process handle 40303 was not inherited (`Unknown process id`).
A read-only CIM command-line query was unavailable (access denied); ordinary
Get-Process enumeration succeeded and found no cargo/rustc/Drape process.
Only after confirming no active verifier did this sole QA rerun the still-needed
icon RED command. No historical result was presented as a new test result.

`rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked
icon_worker::tests::asynchronous_submission_returns_before_probe_and_preserves_identity`
compiled and failed at the intended assertion, icon_worker.rs:231:
`submission must not wait for the blocked native probe: Unavailable`.
One test failed, none passed; wrapper exit 1. Incremental hardlink-copy fallback
warnings were present. Author a05 was notified only after this behavioral RED
and released to implement. The queue was idle at that notification.

## Next queue and limits

Recovery source is frozen; its supersession-placement behavioral mutation is
next, with complete source backup, finally restoration and matching hashes.
Reader source belongs to a08_reader_hardening and icon source to a05; neither
may be mutated while its author is active. Reader focused GREEN will follow
author coordination. Agent a10 will own final integrated gates.

No desktop visibility, live hook, Explorer, registry or user-config operation
is performed. Synthetic filesystem fixtures are isolated; their results do
not prove production publication, power-loss durability or Windows matrix.

## Recovery mutation and restored GREEN

The mutation moves accepted Superseded latching below owner mediation. The
compiled positive regression rejects it with Other(11), Normal, Done (exit101).
The first runner detector expected generic assertion text, while this test
uses a custom assertion message; finally restoration still ran. Its temporary
evidence vanished between per-command sandbox TEMP roots. Only this incomplete
evidence collection was repeated, saving persistent local logs in .tmp/a07-qa.
Before, backup and restored SHA-256 all match: 168b8293c50ba05b5e0797fa435987a6d47c88f22e673b3cf885714c118994c1.
After restoration the focused positive regression passed 1 test, exit0.
No verifier is active after this serial runner completes.

## Reader allocation tests-first handoff

At a08 tests-only freeze, ran read_allocation_capacity_overflow_returns_typed_error_without_panicking.
Wrapper exit 101; intended compiled behavioral RED=True.
Log and metadata persist in .tmp/a07-qa/reader-allocation-red.log/json.
No verifier is active after this command; a10 receives icon/reader GREEN,
scoped formatting, remaining mutations and integrated workspace gates.
Agent a07 ends within20 turns with no active process and unchanged restored Core.
