# R1-02 experimental current-config native reader

Date: 2026-11-30. Owner-authorized parallel continuation, agent a03_filesystem,
shell-engineer-windows. Session handoff at 20 assistant turns maximum. Existing
dirty changes are preserved; no commit, merge, push or DONE status is implied.

## Scope and contract review

Architect a01_architect and root approved an experimental read-only current
config slice against the existing R1-02 native specification. Source is
`crates/drape-shell-windows/src/config_filesystem.rs`; root registers its Windows
module. It does not implement FileSystem, select a config location, enable a
capability, issue writer/commit tokens or integrate with App/Guard. The known
backup/quarantine layout conflict is deliberately outside this current-only seam.

Root drive/type and NTFS are checked before opening data. Each literal ancestor
is opened no-follow and retained with read-only sharing, rejecting reparse,
offline/recall, unsupported roots and volume changes. The config.json leaf is
opened through the same retained chain; only a regular disk file with one link
on the expected volume is read. Missing, access, sharing conflict, cancellation
and oversize stay distinct. Reads check limits in chunks and probe EOF without
retaining an extra byte. Identity/metadata are compared before/after the read;
the experimental revision retains exact bytes and cannot authorize replacement.
Owned std File handles provide RAII; synchronous borrowed Win32 handle queries
document their buffer and ownership invariants.

## Tests-first evidence and handoff

Four tests were authored against an explicit Unsupported stub before production
implementation. Sole QA a04_initial_qa confirmed the compiled behavioral RED:
`native_read_exact_bound_missing_and_oversize_are_distinct` ran one test and
failed at the expected open unwrap (Unsupported), config_filesystem.rs line 69.
QA then explicitly released implementation; no verification process was active.

Production implementation follows that RED. Author executed no build, test,
format, Clippy, coverage or native config operation. Sole QA must run scoped
rustfmt, the four `config_filesystem::tests` and integrated gates. In particular,
`native_read_cancelled_request_never_becomes_missing_or_empty`,
`native_read_rejects_hardlinked_current_without_changing_bytes` and
`native_read_rejects_relative_remote_device_and_parent_roots` are pending GREEN.
Synthetic tests create only their own exclusive temporary directory and named
fixture files; cleanup targets those known fixture children without recursion.

## Not determined / limitations

Compilation and GREEN are pending at author handoff. The exact read-sharing
combination, ancestor conversion/replacement resistance, symlink/mount behavior,
Windows 10/11 matrix and native filesystem evidence require independent review
and tests. No claim of production confinement or supported arbitrary storage is
made. A successful read does not prove power-loss durability or compare-and-swap.
Native writes, backups, quarantine, pruning, writer exclusion and full FileSystem
adapter remain unfinished. No Desktop, Explorer, registry, icon visibility,
real user config, process control or user-file mutation was exercised.

### Handoff shell-engineer-windows -> architect / qa

- Done: experimental current-only native reader and four tests; compiled RED
  independently observed before implementation.
- Not done: scoped formatting, focused GREEN, native protection failure matrix,
  different-role source review and integrated verification.
- Contract/interface changed: shell-local read-only API only; no Core change.
- Verify: `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_filesystem::tests`.
- Risks: platform sharing behavior must fail closed; native matrix remains open.
