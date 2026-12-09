# R0-07 read-only accessibility settings

Date: 2026-12-09
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/accessibility_settings.rs` only, plus this record.

## What changed

Added owned neutral `HighContrastSettings`, an injectable `HighContrastReader` trait and Windows-only `WindowsHighContrastReader`. The adapter sets `HIGHCONTRASTW.cbSize`, queries `SystemParametersInfoW` with only `SPI_GETHIGHCONTRAST` and zero update flags, and returns native errors. It copies the borrowed system-owned UTF-16 name immediately, stopping at NUL or 256 code units; it never writes to, retains or frees the pointer. Null/empty names become `None`, malformed UTF-16 uses replacement characters, and Debug redacts the name. No native handles are acquired or require release. Unsafe is limited to the Windows adapter with ownership/lifetime/thread SAFETY comments.

The pure conversion uses flags plus an optional borrowed UTF-16 slice so synthetic null, unterminated and oversized inputs need no native pointer dereferences. The reader trait is fakeable without Windows types. App composition is not changed.

## Tests and observed results

Regression tests were written first. The first filtered test command exited 1 with 17 missing-new-API compiler errors, including `RawHighContrast`, `HighContrastReader`, `HighContrastSettings` and `WindowsHighContrastReader`: observed RED before production implementation. After implementation, the full crate run exited 0: 140 passed, 0 failed, 0 ignored; 0 doc tests. All five named accessibility tests below passed, including the real Windows GET-only query. No current setting value or scheme name was printed.

Named tests: `high_contrast_flag_maps_to_neutral_setting`, `null_or_unterminated_scheme_name_is_bounded`, `fake_reader_returns_neutral_settings`, `reading_high_contrast_never_writes_settings`, and Windows-only `reading_current_high_contrast_succeeds`.

Every Cargo command used this shared local toolchain setup from the worktree root in PowerShell (the record uses the required portable path notation):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

Exact commands following that setup and results:

- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked accessibility_settings"` -> exit 1, RED as described above.
- `rtk proxy rustfmt --edition 2024 crates/drape-shell-windows/src/accessibility_settings.rs` -> formatted the owned module before GREEN.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked"` -> exit 0, 140 passed, including all five new tests.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check"` -> exit 1, only the existing `pub mod icons;` ordering in unowned `src/lib.rs` differed. That file was left unchanged.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings"` -> exit 0.
- `rtk proxy rustfmt --edition 2024 --check crates/drape-shell-windows/src/accessibility_settings.rs` -> no diagnostics, passed.
- `rtk git diff --check` -> no diagnostics, passed.
- `rtk git status --short` and `rtk git diff --stat` -> only the owned module modified and this record untracked.
- `rtk proxy powershell -NoProfile -Command "Get-Content crates/drape-shell-windows/src/accessibility_settings.rs -TotalCount 140"` -> final production-source review.

The wrapper repeatedly printed `'vswhere.exe' is not recognized as an internal or external command`, but proceeded through compilation and checks. The recorded individual exit codes above are the observed command outcomes, not an inference from that diagnostic.

Code review note for `reading_high_contrast_never_writes_settings`: the adapter has one native settings call with a literal GET action and zero update flags. The test checks production SPI action tokens are exclusively `SPI_GETHIGHCONTRAST` and checks the update flags are zero. This source guard supplements review; it is not a general proof of arbitrary future code behavior.

## Not tested / open issues

No cross-target non-Windows build, induced native failure, concurrent theme transitions, UIA/Narrator, text scaling, DPI/monitor or Windows 10/11 matrix was tested. OS build, DPI and monitor topology were not collected; the native success result proves only this machine's read-only API call succeeds. Synthetic tests cover flags, null/empty, early NUL, short unterminated, oversized, boundary and invalid UTF-16 names plus fake injection and Debug redaction. No settings writes, desktop-icon operations, Explorer control or real user config access were added. Existing crate tests also ran as explicitly requested.

Open issue: orchestrator must resolve the pre-existing crate-format failure in `src/lib.rs` and obtain independent role review. The task/spec still say draft/TODO on disk; the owner explicitly accepted this bounded native work on 2026-12-09 in the task instructions. Shared status files are orchestrator-owned. No dependency/schema/interface change outside this local shell module and no new architecture decision.

## Handoff shell-engineer-windows -> orchestrator / qa

Ready for review of this bounded reader implementation; full R0-07 is not claimed complete. Orchestrator owns board/index updates and the shared formatting fix. QA should review native pointer lifetime and GET-only behavior, then run the required platform matrix separately. App can inject `HighContrastReader`, with `WindowsHighContrastReader` selected by composition and neutral `HighContrastSettings` passed to presentation. No App wiring was performed. Graph tools were unavailable; discovery used bounded repository reads. No commit, push, branch or worktree commands were run.
