# R0-05 acquisition succession regression: focused QA

Date: 2026-11-30. Role: sole QA for the tests-first checkpoint. Session
ceiling: 20 assistant turns. No production or test source was edited by QA;
the existing test-only handoff was preserved. No native desktop, Explorer,
user configuration, commit, merge or push was performed.

## Command and result

Command (run serially through the repository Windows wrapper):

```text
rtk proxy powershell -NoProfile -Command 'scripts/cargo-windows.cmd test -p drape-core --locked acquisition_retains_succession_evidence_until_fence 2>&1 | Tee-Object .tmp/a14-qa/acquisition-red.log; exit $LASTEXITCODE'
```

Exit code: `1`.

Named test: `recovery::tests::acquisition_retains_succession_evidence_until_fence`.

The test compiled and failed at the intended behavioral assertion, rather than
at compilation or setup:

```text
thread 'recovery::tests::acquisition_retains_succession_evidence_until_fence' panicked at crates\drape-core\src\recovery.rs:371:13:
assertion `left == right` failed: authenticated succession evidence during acquisition must route to fencing
  left: Some(RequestOwnerRestore)
 right: Some(FenceSnapshot)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 47 filtered out
```

This is the expected RED: matching `OwnerDead`/`ProtocolFenced` evidence that
arrives while acquisition is pending is discarded, so the settled snapshot
requests owner restore instead of fencing. The exact command output is in
`.tmp/a14-qa/acquisition-red.log` (SHA-256 recorded only as local QA artifact).

Source SHA-256 after the run:
`2333D06E24C0BD69A25B257FABDBFC7F9009E331440BBA8B2A7DF2C3F4EAA266`.

## Handoff

The intended compiled RED is proven. The recovery author may now implement the
smallest production change that retains authenticated acquisition-time evidence
through the fence classification. A new focused GREEN and mutation check are
required before broader serial gates. Native recovery, Guard/IPC, forced-kill
paths, Windows matrix and full R0-05 acceptance remain untested.
