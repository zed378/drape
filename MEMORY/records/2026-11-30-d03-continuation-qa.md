# Parallel continuation: compiled RED and QA handoff

Date: 2026-11-30. Role: sole QA, qa_d3. Session ceiling: 20 assistant turns.

The full assignment was received. Both test-only regressions compiled and failed at their intended assertions before production permission:

- invalid_paths_are_rejected_before_queue_admission: exit 101, one failed; assertion invalid paths must fail before occupying the queue.
- zero_owner_snapshot_never_adopts_terminal_or_authority_evidence: exit 101, one failed; assertion zero owner must not establish terminal Safe.

Exact commands, durations and suite result lines persist in .tmp/d03-qa/results.json; named logs are beside it. Native build environment is the existing Windows/MSVC wrapper with locked dependencies and CARGO_INCREMENTAL=0. Both authors were notified of compiled RED and permitted their minimal approved changes. No build/test process remains active after the two RED commands.

The icon author reports source frozen after the fix; recovery author was just notified and must freeze before GREEN. No focused GREEN, mutations or integrated gates have run in this session. Successor QA must not replay completed RED stages. It owns the only serial verification queue after this session ends, using .tmp/d03-qa/run.py or a successor runner. Pending: author freeze, focused suites, scoped format correction if required, two behavioral mutations with exact whole-byte restoration, locked Release/format/Clippy/workspace/recovery-feature/boundary/Core coverage gates, and final docs checks. Root independently source-reviews.

Icon mutation target suggested by author: bypass if path_len == 0 || contains_nul and run its named regression; expect invalid-path admission assertion. Recovery mutation target is pending final author handoff.

No native desktop mutation, Explorer termination, user config/publication operation, commit, merge, push, DONE or native acceptance is implied. Windows 10/11 build/DPI/monitor evidence, actual recovery/Guard/IPC and icon provider semantics remain untested. This session ends at or below 20 turns.
