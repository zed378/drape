# R0-06 bounded native path admission

Date: 2026-11-30. Role: shell-engineer-windows (`icons_d2`). Session ceiling:
20 assistant turns. Owned source: `icon_worker.rs` only; shared continuity
files remain root-owned. Existing local changes are preserved.

## Scope and evidence

Read the repository rules, R0-06 task and relevant Windows enumeration/icon,
data-model, testing and security references, previous worker handoffs and the
TDD/verification skills. Graph discovery tools are absent from the enabled
catalog; bounded source reads were used.

`submit` admitted paths that the existing native `terminated_path` rejected:
empty paths, embedded NULs and paths at least 32768 UTF-16 code units long.
They could occupy the finite queue before rejection by the native probe.
Root independently approved mirroring that existing policy before enqueue.

The regression `invalid_paths_are_rejected_before_queue_admission` was
written before the production change. It holds a synthetic probe, verifies
empty/NUL inputs return `Unavailable`, oversized inputs return `LimitExceeded`
(including an oversized all-NUL input), and admits a 32767-unit literal path
containing an unpaired surrogate into the retained free queue slot. A
`ReleaseOnDrop` guard releases the synthetic worker on assertion unwinding.

Sole QA `qa_d3` confirmed compiled behavioral RED: the regression failed at
`invalid paths must fail before occupying the queue`, one failed, exit 101.
Only after that confirmation did this author add one bounded, allocation-free
`encode_wide` pass and length-first/NUL checks matching the native policy.
Literal UTF-16 is neither normalized nor converted through Unicode strings.

Source is frozen for sole-QA GREEN, formatting and integrated verification.
A meaningful mutation bypasses the `path_len == 0 || contains_nul` guard;
the empty-path regression must reject that mutation. QA restores exact source
bytes before continuing. This author ran no build, test, format, Clippy,
coverage or mutation commands. GREEN evidence belongs to the QA record.

## Handoff shell-engineer-windows -> architect / QA / orchestrator

- Done: bounded native-compatible path preflight after compiled RED and root
  approval; no Core port, native extraction or pixel semantics change.
- Verify: focused `icon_worker::tests` through the sole sequential QA queue,
  the named regression above and the guard-bypass mutation.
- Not tested by author: native provider/OneDrive hydration, pixel/alpha/overlay
  semantics, UI conversion, performance and Windows 10/11 build/DPI/monitor
  matrix. No actual user paths or desktop mutation were used.
- Full R0-06 remains WIP. No commit, merge, push or DONE status is implied.
