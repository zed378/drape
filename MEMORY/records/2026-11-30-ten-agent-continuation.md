# Ten-agent implementation continuation

Date: 2026-11-30. Owner requests remaining implementation in parallel with ten
agents, each limited to 20 assistant turns. Root coordinates three concurrent
children at most (four agents including root) and at most three WIP task IDs.
Existing dirty source, historical records and branch are preserved. No commit,
merge, push or DONE status is implied.

## Execution agreement

Root owns shared task, index and changelog files and acts as orchestrator and
architect under ADR-029. Each child counts its turns and persists a handoff
before reaching 20. Only the currently designated QA child executes validation;
implementers write tests first and wait for compiled RED before Core changes.
No native desktop mutation, Explorer termination or user-config access occurs.
Graph tools are absent from the current catalog; bounded RTK reads are used.

## Session allocation

| Agent | Role and scope | Owned source / record | State |
|---|---|---|---|
| a01_architect | Review recovery and filesystem contracts | a01 architecture review record only | Finished within cap |
| a02_recovery | R0-05 pure recovery continuation | drape-core/src/recovery.rs; a02 record | Frozen at turn 19 |
| a03_filesystem | R1-02 fail-closed filesystem continuation | shell config_filesystem.rs; a03 record | Frozen within cap |
| a04_initial_qa | Sole initial QA, tests-first queue | QA record; scoped format handoff | Finished at cap, queue handed off |
| a05_icon_requests | R0-06 non-blocking icon requests and cancellation | shell icon_worker.rs; a05 record | Frozen within cap, later handed to a09 |
| a06_native_review | Independent native/source review | Review record only | Finished within cap |
| a07_continuation_qa | Sole continuation QA | a07 QA record and local evidence | Finished within cap, idle queue handed off |
| a08_reader_hardening | R1-02 fallible buffers and native negative tests | shell config_filesystem.rs; a08 record | Frozen within cap |
| a09_integration_review | Integration review, then explicit icon repair handoff | shell icon_worker.rs; a09 record | Compiled RED confirmed, correction in progress |
| a10_final_qa | Sole final QA | a10 final QA record | Active sequential queue |

Assignments 4–10 are selected from actual readiness and handoffs; unaccepted
native-safety specifications or owner decisions are not bypassed. R0-05 and
R1-02 remain the two inherited WIP tasks. A third task is claimed on its card
and board before implementation and released to REVIEW before another starts.

## Evidence and unresolved work

Sole QA confirmed compiled behavioral RED before both recovery and filesystem
implementation. The recovery subset now passes all 46 recovery tests. Reader
GREEN, independent native source review and icon-request RED remain pending.
Architect approved the pure supersession latch and experimental read-only
reader scopes. Native recovery remains prohibited by ADR-033; the known backup
layout contradiction is recorded in BACKLOG rather than silently resolved.

Root corrected only the reader's misplaced module attribute after author
handoff, before focused native compilation. This is a syntax correction rather
than a native contract change. QA records a transient overlap between a yielded
format wrapper and recovery test wrapper; subsequent verification is serialized.

Previous test totals are historical. Native App/Guard integration, production
icon hiding, Windows 10/11 matrix and forced-kill recovery remain unproven.

## Follow-up source review and tests-first checkpoints

Agent a06 accepts the bounded recovery change but requested fallible reader
allocation and native protection regressions. Agent a08 implemented those only
after a07 confirmed the intended compiled capacity-overflow RED. The reader
now has eight authored tests, including writer conflict, protected-root lifetime
and directory-leaf rejection; current-round GREEN remains with final QA.

Agent a09 found a late-completion icon retention race after cancellation. Root
explicitly handed icon source from completed a05 to a09 under the shell-engineer
role, and root takes independent source review of that correction. Sole a10
confirmed the deterministic compiled RED before the correction. Agent a09 also
records that fixed NTFS drive type does not pin substituted DOS drive mappings;
that limitation remains an explicit production blocker in source and BACKLOG.

Agent a07 rejected the old Superseded-placement mutation and verified exact-byte
restoration before the restored positive regression passed. Source SHA-256 is
`168b8293c50ba05b5e0797fa435987a6d47c88f22e673b3cf885714c118994c1`.
Initial icon API and reader allocation REDs are persisted in the a07 record.
Per-command sandbox TEMP paths proved ephemeral; ongoing QA artifacts use
workspace-local `.tmp/a07-qa/` and `.tmp/a10-qa/` instead.

Final source review, focused GREEN, remaining mutations and full serial gates
are pending in the [final QA record](./2026-11-30-a10-final-qa.md). No current
partial result satisfies the full recovery, persistence or icon-spike task.
