# R0-05 specification revision rounds

Date: 2026-11-26. Coordinator: Claude Code session. Authors and reviewers: separate read-only `codex exec` sessions with the governing documents inlined. Status: the [revised spec](../specs/R0-05-native-icon-recovery.md) is a draft, not accepted. No code or native experiment exists for it.

## Rounds

| Draft | Safety review | Core implementability review |
|---|---|---|
| 1 | REJECT, 2 findings | REJECT, 8 findings |
| 2 | ACCEPT | REJECT, 7 findings |
| 3 | ACCEPT | REJECT, 4 findings, one of them a safety defect |
| 4 | ACCEPT | REJECT, 5 findings |
| 5 | ACCEPT WITH CHANGES, 1 finding | REJECT, 3 findings; the five from draft 4 resolved |

The safety defect in draft 3: after a restoration committed `Safe`, a failed Guard disarm could re-enter recovery and use the old hide certificate to undo a later user choice. Draft 4 makes `Safe` terminal for visibility. The safety reviewer had not reported it.

## Decisions applied

- Owner, [ADR-032](../DECISIONS.md): after a monitoring gap, restore only a hide Drape had verified.
- Coordinator, within existing documents: no atomic native operation is required, because the task card asks to record residual windows; uninstall wording in the Security document was aligned with ADR-032.
- Coordinator, **not an owner decision**: an explicit user restore opens one new bounded retry episode, so that exhausted retries cannot strand a desktop permanently. Automatic recovery never replenishes budgets. The owner may overrule this.

The coordinator stopped after the fourth round as announced, rather than iterate without a bound.

## Open findings on draft 4

Remaining or new blockers, ranked:

1. **Rearm can bypass an outstanding terminal cleanup obligation.**  
   **Location:** Transition rows `Cleanup(Release) + Failed` and `Suspended + Fresh App Rearm`; acquisition mapping `Safe / Rearm`.  
   Failed release enters `Suspended`, retains `Safe`, and explicitly permits “no new generation.” Nevertheless, that state satisfies the rearm row when the failed effect is settled. Acquisition can then reserve and commit a new generation. The table neither gates rearm on completed cleanup nor defines how the old cleanup obligation survives replacement of its record.  
   **Smallest change:** require successful matching disarm and authority release before accepting rearm. While either obligation remains, route requests through terminal cleanup and reject rearm.

2. **Acquisition has no classification for the current actor remaining the responsible owner.**  
   **Location:** Acquisition mapping; `S(x)` shorthand; `Write(Budget) + Failed`; `Suspended/Ambiguous + Restore`.  
   For example, a budget-write failure enters `Suspended` without releasing held authority. A subsequent restore acquires again. A snapshot identifying that same actor as the live responsible owner matches neither “Other validated live responsible owner” nor “No responsible owner.” The required `Acquire + Done` transition is undefined.  
   **Smallest change:** add a same-actor/current-authority classification and its routes, including retained suspension, terminal cleanup, and unfinished recovery. Specify whether reacquisition validates retained authority or replaces it.

3. **Wrong-session records lack a safe acquisition route.**  
   **Location:** Restart classification `Wrong session or unvalidated identity`; acquisition mapping `supported unfinished phase / Any`; dispatch rule 1.  
   An authenticated acquisition reply can contain a structurally valid supported record from another session. That is different from an unauthenticated or wrong-scope event. Restart classification prohibits cross-session action, but acquisition supplies no corresponding branch; its supported-phase row otherwise directs a write.  
   **Smallest change:** classify record scope/session mismatch and unvalidated record identity explicitly before supported-phase routing. Enter `Ambiguous`, preserve the record without writes or process control, and return `Pending` with manual guidance.

4. **`HostLost` has conflicting immediate transitions.**  
   **Location:** Dispatch rules 4, 6 and 9; `Owned + relevant loss`.  
   In `Owned`, with authority and no outstanding effect, rule 6 requires `Write(RestorePending)`. Rule 9 instead requires a bounded wait for acquisition or a recovery read. No precedence or sequencing selects the next state and ordered effects.  
   **Smallest change:** specify that this case first attempts `RestorePending`, then enters `Wait(RestoreRead)`; specify `Wait(Acquire)` when authority is absent. State explicitly how this specialization interacts with rule 6.

5. **Explicit-episode authorization is absent from the closed input contract.**  
   **Location:** External event `Restore(requestId,cause)`; `NextRead`/`Write(Episode)` rules; Bounds and retries, explicit user-action token and sequence requirements.  
   Episode opening requires a fresh authenticated user-action token and a monotonic sequence, but neither is defined in `Restore`, a specified authentication envelope, or a typed effect reply. Consequently, the function cannot determine whether to open an episode or construct its required durable sequence from the declared inputs. `cause=Explicit` alone does not establish the required authorization.  
   **Smallest change:** add optional typed explicit authorization to `Restore`, including the authenticated action token and sequence, and define its validation and preservation through acquisition, fencing and owner mediation. Define absent authorization as ordinary recovery using existing counters.

## Round 5

The owner asked for one more round to close the five findings above. The Core reviewer reports them resolved. The round raised four further findings, which are open.

### Safety finding

**1. Confirmed owner death during owner mediation does not trigger fencing and recovery.**

**State and sequence:** A committed `Active` transaction has hidden icons, no supersession and remaining recovery budgets. CLI enters `LiveRequest` and dispatches `RequestOwnerRestore` to the validated live owner. The App and Guard then die. CLI receives authenticated `OwnerDead` evidence for the responsible owner. Dispatch rule 5 retains `LiveRequest`; the outstanding request subsequently returns definite `Failed`. The `LiveRequest` failure row unconditionally executes `Finish(Pending)`, despite the positive succession evidence already received. No actor remains to restore the icons.

This leaves established owned icons hidden even when fencing could positively settle the old work and fresh validation could safely authorize restoration. It also conflicts with the prose distinction that rejection **without** succession evidence ends `Pending`.

**Smallest spec change:** Require retained acquisition/mediation states to preserve authenticated owner-death or protocol-fence evidence. Specialize the `LiveRequest` failure/indeterminate row: when such evidence has already been received, enter `Fence` instead of finishing. Permit local recovery only after successful `FenceSnapshot`, using the existing eligibility and budget gates. Preserve terminal `Safe` precedence.

### Core findings

Remaining blockers, ranked:

1. **Successful fencing does not specify how lost authority is reacquired.**  
   **Location:** Coordination and ownership, `FenceSnapshot` contract; dispatch rule 7; `Fence + Done` transition.  
   From `Owned + AuthorityLost`, the machine fences. A positive settled snapshot then applies acquisition mapping directly, potentially entering `Write(RestorePending)`. However, `FenceSnapshot` promises revocation, settlement and classifications, not a new authority grant or revalidation. Settlement alone cannot supply the current authority required to construct that write.  
   **Smallest change:** require a successful fencing payload to identify either newly granted authority, positively revalidated retained authority, or no local authority. Apply mutation-producing acquisition routes only to the first two; otherwise enter `Acquire`.

2. **Read-only record rejection is not preserved by subsequent interruption routing.**  
   **Location:** Acquisition rejection rows; dispatch rules 8 and 9; requirement that legacy, invalid and unsupported bytes remain read-only.  
   Acquisition can enter `Ambiguous` with an invalid or unsupported record without releasing the acquired authority. A subsequent authenticated `HostLost`, with authority and no outstanding effect, selects `Write(RestorePending)` under rule 9. Rule 8 similarly selects persistence after positive supersession when authorized. These routes conflict with the permanent read-only requirement; no precedence specifies the replacement transition.  
   **Smallest change:** retain an explicit record-mutation prohibition in state and give it precedence over rules 8 and 9. Such interruptions may retain evidence, fence unsettled local work and report `Pending`/manual guidance, but must not emit `WriteRecord` against the rejected record.

3. **“Supported unfinished phase” cannot consistently classify `Superseded`.**  
   **Location:** Acquisition mapping, same-actor revalidation row; no-responsible-owner “supported unfinished phase / Any” row; later `Superseded` rows.  
   The phase set denoted by “unfinished” is never defined. If it includes `Superseded`, the ordered catch-all row consumes `Hide` and `Rearm` before their explicit rejection rows. If it excludes `Superseded`, the same-actor revalidation row has no specified route for a supported `Superseded` record: its listed branches cover `Safe`, unfinished/absent, and invalid/unsupported/legacy only.  
   **Smallest change:** define unfinished explicitly as `{Prepared, HidePending, Active, RestorePending}`. Add `Superseded` to the same-actor row’s restore-only branch, explicitly retaining supersession and requiring visible-only recovery. Keep the distinct no-owner `Superseded` purpose rows.

## Draft 6 and the prototype

The owner chose a prototype over another text round ([ADR-033](../DECISIONS.md)). Draft 6 edits the four findings above: succession evidence retained during mediation, an explicit authority outcome from fencing, a record-write prohibition for rejected records, and a defined unfinished phase set with its own Superseded route. No reviewer has checked draft 6. The findings stay open until the joint review of spec and prototype.
