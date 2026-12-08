# R0-06 icon request admission continuation

Date: 2026-11-30. Role: shell-engineer-windows. Session ceiling: 20 assistant
turns. Source ownership is limited to `icon_worker.rs`; root owns the task
board, index and changelog. The inherited dirty baseline is preserved.

## Scope and tests-first checkpoint

Reviewed the R0-06 card and its Windows section 4, data-model and testing spec
references, security/coding rules and the a05/a09/a10/a13 worker handoffs.
Graph tools are absent from the tool catalog; bounded RTK reads were used.

`ShellIconWorker::submit` checks only nonzero dimensions/budget before queue
admission. Requests exceeding the signed native-size range, overflowing pixel
stride or exceeding their supplied byte budget still consume a queue slot.
The native probe already rejects these requests, so the bounded correction
proposed to the architect mirrors its existing preflight before dispatch.
No pixel-format, alpha, hydration or UI semantics are selected by this work.

The regression
`icon_worker::tests::invalid_pixel_requests_are_rejected_before_queue_admission`
was authored before production changes. A synchronized synthetic probe holds
the worker while invalid requests must reject with `LimitExceeded`, leaving
the queue slot available for a valid exact-budget request. No real native
probe, user file or desktop mutation is involved. A `ReleaseOnDrop` guard
unblocks the synthetic worker on assertion unwinding.

The architect approved mirroring the existing preflight and requested an
additional signed-valid stride-overflow boundary, which was added before RED.
Sole QA confirmed the compiled regression failed at its intended assertion
(`impossible pixel requests must fail before occupying the queue`), exit 101,
zero passed/one failed; its log is `.tmp/b03-qa/invalid-icon-request-red.log`.
Only after that confirmation did the author replace the nonzero-only check
with checked signed-size conversion, checked stride multiplication and the
existing `IconBitmap::required_bytes` validation before enqueue. Referencing
this arithmetic helper does not interpret raw DIB pixels as a Core bitmap.

Source is frozen for sole-QA focused GREEN, scoped formatting and integrated
gates. A meaningful mutation replaces the preflight's supplied byte budget
with `usize::MAX`; the 32-pixel/4095-byte case must then reject the mutation.
QA must restore exact complete source bytes before continuing. This author
has run no test/build/format/Clippy, coverage or mutation command. Pending
GREEN and integrated results belong to the sole-QA evidence record.

## Handoff shell-engineer-windows -> architect / QA / orchestrator

- Done: architect-approved admission preflight after compiled behavioral RED;
  regression covers signed-size rejection, signed-valid stride overflow,
  insufficient supplied budget and retained valid queue admission.
- Contract/interface changed: shell-local earlier rejection only; no Core
  port, native probe, capability, pixel semantics or UI conversion change.
- How to verify: `scripts/cargo-windows.cmd test -p drape-shell-windows
  --locked icon_worker::tests`; named regression above and supplied-budget
  mutation, followed by the sole sequential integrated queue.
- Not done: full R0-06 acceptance and the native matrix below. Root owns
  shared continuity updates and independent source review.

## Remaining acceptance

Full R0-06 remains partial: verified pixel/alpha/overlay semantics, provider
hydration, Core/UI conversion, cache limits/performance and the Windows 10/11
build/DPI/monitor matrix remain outstanding. No commit, merge, push or DONE
status is implied.
