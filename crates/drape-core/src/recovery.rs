//! Experimental, pure recovery coordination under ADR-033; not a production port.
//!
//! This subset ends at a durable recovery handoff. It never hides, restores,
//! reads visibility, parses records, grants authority or authenticates evidence.
//! Inputs are classifications a future reviewed adapter must establish, not proofs
//! manufactured by this module. No application, Guard or shell calls this prototype.

#[cfg(test)]
mod budget_integration_tests {
    use super::*;

    fn ready() -> RecoveryPrototype {
        let mut kernel = RecoveryPrototype::new(7, 3);
        let effect = kernel.step(Event::Start(Purpose::Restore)).effect.unwrap();
        let effect = kernel
            .step(Event::Reply {
                id: effect.id,
                reply: Reply::Snapshot(Snapshot {
                    record: RecordClass::Active,
                    owner: OwnerClass::Absent,
                    authority: Authority::NewlyGranted(3),
                    settled: true,
                }),
            })
            .effect
            .unwrap();
        assert_eq!(
            kernel
                .step(Event::Reply {
                    id: effect.id,
                    reply: Reply::Done
                })
                .result,
            Some(Outcome::ReadyForRecovery)
        );
        kernel
    }

    fn integrated() -> BudgetedRecovery {
        ready()
            .into_budgeted_reads(
                11,
                RecoveryReadLimits {
                    episode_reads: 3,
                    lifetime_reads: 10,
                    elapsed: 100,
                },
                RecoveryReadCounters {
                    episode_reads: 1,
                    lifetime_reads: 4,
                },
                0,
            )
            .unwrap()
    }

    fn write(value: RecoveryReadStep) -> RecoveryBudgetWrite {
        let RecoveryReadStep::WriteBudget(write) = value else {
            panic!("expected write")
        };
        write
    }

    #[test]
    fn budget_integration_requires_settled_ready_authority_and_host() {
        let limits = RecoveryReadLimits {
            episode_reads: 3,
            lifetime_reads: 10,
            elapsed: 100,
        };
        let counts = RecoveryReadCounters {
            episode_reads: 0,
            lifetime_reads: 0,
        };
        let mut rejected = vec![RecoveryPrototype::new(7, 3)];
        for variant in 0..5 {
            let mut kernel = ready();
            match variant {
                0 => kernel.host_wait = true,
                1 => kernel.authority = Authority::None,
                2 => kernel.write_prohibited = true,
                3 => kernel.terminal_safe = true,
                _ => {
                    kernel.pending = Some(Effect {
                        id: 99,
                        kind: EffectKind::WriteRestorePending,
                    })
                }
            }
            rejected.push(kernel);
        }
        for kernel in rejected {
            assert!(kernel.into_budgeted_reads(11, limits, counts, 0).is_none());
        }
        let mut kernel = ready();
        kernel.visible_only = true;
        let mut joined = kernel.into_budgeted_reads(11, limits, counts, 0).unwrap();
        let pending = write(joined.request_read(1));
        assert_eq!(
            pending.binding,
            RecoveryBudgetBinding {
                transaction: 7,
                authority_epoch: 3,
                attempt_id: 11
            }
        );
        assert!(joined.visible_only());
    }

    #[test]
    fn budget_integration_commit_precedes_read_and_duplicate_restore_keeps_it() {
        let mut joined = integrated();
        let pending = write(joined.request_read(1));
        assert_eq!(joined.step(Event::Restore, 2), Transition::default());
        assert_eq!(
            joined.step(
                Event::Reply {
                    id: 999,
                    reply: Reply::Done
                },
                3
            ),
            Transition::default()
        );
        assert_eq!(
            joined.step(Event::Start(Purpose::Restore), 3),
            Transition::default()
        );
        assert_eq!(joined.request_read(3), RecoveryReadStep::Ignored);
        let result = joined.complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 4);
        assert_eq!(result.coordination, Transition::default());
        let RecoveryReadStep::ReadProof(read) = result.read else {
            panic!("expected read")
        };
        assert!(joined.settle_read(read, 5));
        let second = write(joined.request_read(6));
        assert_eq!(
            second.counters,
            RecoveryReadCounters {
                episode_reads: 3,
                lifetime_reads: 6
            }
        );
    }

    #[test]
    fn budget_integration_losses_fence_pending_write_and_read() {
        for loss in [
            Event::HostLost,
            Event::AuthorityLost,
            Event::ExternalChange,
            Event::ProtocolFenced {
                transaction: 7,
                owner: None,
            },
        ] {
            for during_read in [false, true] {
                let mut joined = integrated();
                let pending = write(joined.request_read(1));
                let read = if during_read {
                    let RecoveryReadStep::ReadProof(read) = joined
                        .complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 2)
                        .read
                    else {
                        panic!("read")
                    };
                    Some(read)
                } else {
                    None
                };
                let transition = joined.step(loss, 3);
                assert_eq!(transition.effect.unwrap().kind, EffectKind::FenceSnapshot);
                assert_eq!(joined.request_read(4), RecoveryReadStep::Pending);
                assert_eq!(
                    joined
                        .complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 4)
                        .read,
                    RecoveryReadStep::Ignored
                );
                if let Some(read) = read {
                    assert!(!joined.settle_read(read, 4));
                }
                assert_eq!(joined.step(Event::Restore, 5), Transition::default());
                assert_eq!(joined.request_read(5), RecoveryReadStep::Pending);
            }
        }
    }

    #[test]
    fn budget_integration_uncertain_budget_fences_failed_budget_stops() {
        for reply in [
            RecoveryBudgetReply::Failed,
            RecoveryBudgetReply::Indeterminate,
        ] {
            let mut joined = integrated();
            let pending = write(joined.request_read(1));
            let stale =
                joined.complete_budget(pending.effect_id + 1, RecoveryBudgetReply::Committed, 2);
            assert_eq!(stale.read, RecoveryReadStep::Ignored);
            assert_eq!(stale.coordination, Transition::default());
            let result = joined.complete_budget(pending.effect_id, reply, 3);
            if reply == RecoveryBudgetReply::Indeterminate {
                assert_eq!(
                    result.coordination.effect.unwrap().kind,
                    EffectKind::FenceSnapshot
                );
                assert_eq!(result.read, RecoveryReadStep::FenceRequired);
            } else {
                assert_eq!(result.coordination, Transition::default());
                assert_eq!(result.read, RecoveryReadStep::Pending);
            }
            assert_eq!(joined.request_read(4), RecoveryReadStep::Pending);
        }
    }

    #[test]
    fn budget_integration_elapsed_and_invalidations_never_replenish_gate() {
        let mut joined = integrated();
        let pending = write(joined.request_read(1));
        joined.step(Event::Hide, 100);
        assert_eq!(
            joined
                .complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 0)
                .read,
            RecoveryReadStep::Pending
        );
        assert_eq!(joined.request_read(0), RecoveryReadStep::Pending);
        let mut joined = integrated();
        let pending = write(joined.request_read(1));
        let fence = joined.step(Event::AuthorityLost, 2).effect.unwrap();
        let write_pending = joined
            .step(
                Event::Reply {
                    id: fence.id,
                    reply: Reply::Snapshot(Snapshot {
                        record: RecordClass::Active,
                        owner: OwnerClass::Absent,
                        authority: Authority::NewlyGranted(4),
                        settled: true,
                    }),
                },
                3,
            )
            .effect
            .unwrap();
        joined.step(
            Event::Reply {
                id: write_pending.id,
                reply: Reply::Done,
            },
            4,
        );
        assert_eq!(joined.request_read(4), RecoveryReadStep::Pending);
        assert_eq!(
            joined
                .complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 5)
                .read,
            RecoveryReadStep::Ignored
        );
    }

    #[test]
    fn budget_integration_unrelated_succession_does_not_cancel_pending_commit() {
        let mut joined = integrated();
        let pending = write(joined.request_read(1));
        for event in [
            Event::OwnerDead {
                transaction: 7,
                owner: 9,
            },
            Event::ProtocolFenced {
                transaction: 8,
                owner: None,
            },
        ] {
            assert_eq!(joined.step(event, 2), Transition::default());
        }
        assert!(matches!(
            joined
                .complete_budget(pending.effect_id, RecoveryBudgetReply::Committed, 3)
                .read,
            RecoveryReadStep::ReadProof(_)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> RecoveryPrototype {
        RecoveryPrototype::new(7, 3)
    }

    fn snapshot(record: RecordClass, owner: OwnerClass, authority: Authority) -> Snapshot {
        Snapshot {
            record,
            owner,
            authority,
            settled: true,
        }
    }

    fn acquire(m: &mut RecoveryPrototype, value: Snapshot) -> Transition {
        let start = m.step(Event::Start(Purpose::Restore));
        m.step(Event::Reply {
            id: start.effect.unwrap().id,
            reply: Reply::Snapshot(value),
        })
    }

    fn reply(m: &mut RecoveryPrototype, value: Reply) -> Transition {
        m.step(Event::Reply {
            id: m.pending.unwrap().id,
            reply: value,
        })
    }

    #[test]
    fn owner_death_during_live_request_recovery() {
        for failure in [Reply::Failed, Reply::Indeterminate] {
            let mut m = machine();
            let t = acquire(
                &mut m,
                snapshot(RecordClass::Active, OwnerClass::Other(11), Authority::None),
            );
            assert_eq!(t.effect.unwrap().kind, EffectKind::RequestOwnerRestore);
            let request = m.pending;
            assert_eq!(
                m.step(Event::OwnerDead {
                    transaction: 7,
                    owner: 11
                })
                .effect,
                None
            );
            assert_eq!(m.pending, request);
            let t = reply(&mut m, failure);
            assert_eq!(t.effect.unwrap().kind, EffectKind::FenceSnapshot);
            assert_eq!(m.state(), State::Fence);
        }
    }

    #[test]
    fn acquisition_retains_succession_evidence_until_fence() {
        for evidence in [
            Event::OwnerDead {
                transaction: 7,
                owner: 11,
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: Some(11),
            },
        ] {
            let mut m = machine();
            let acquire = m.step(Event::Start(Purpose::Restore)).effect.unwrap();

            assert_eq!(m.step(evidence), Transition::default());
            assert_eq!(m.pending, Some(acquire));

            let classified = m.step(Event::Reply {
                id: acquire.id,
                reply: Reply::Snapshot(snapshot(
                    RecordClass::Active,
                    OwnerClass::Other(11),
                    Authority::None,
                )),
            });

            assert_eq!(
                classified.effect.map(|effect| effect.kind),
                Some(EffectKind::FenceSnapshot),
                "authenticated succession evidence during acquisition must route to fencing"
            );
            assert_eq!(m.state(), State::Fence);
        }
    }

    #[test]
    fn acquisition_succession_with_unresolved_owner_fences_before_mediation() {
        for evidence in [
            Event::OwnerDead {
                transaction: 7,
                owner: 11,
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: Some(11),
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: None,
            },
        ] {
            for owner in [
                OwnerClass::Absent,
                OwnerClass::Other(12),
                OwnerClass::Uncertain,
            ] {
                let mut m = machine();
                let acquire = m.step(Event::Start(Purpose::Restore)).effect.unwrap();
                assert_eq!(m.step(evidence), Transition::default());

                let classified = m.step(Event::Reply {
                    id: acquire.id,
                    reply: Reply::Snapshot(snapshot(RecordClass::Active, owner, Authority::None)),
                });

                assert_eq!(
                    classified.effect.map(|effect| effect.kind),
                    Some(EffectKind::FenceSnapshot),
                    "unreconciled acquisition succession evidence must fence before owner routing"
                );
                assert_eq!(m.state(), State::Fence);
            }
        }
    }

    #[test]
    fn acquisition_failure_fences_retained_succession_before_retry() {
        for evidence in [
            Event::OwnerDead {
                transaction: 7,
                owner: 11,
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: Some(11),
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: None,
            },
        ] {
            for failure in [Reply::Failed, Reply::Indeterminate, Reply::Done] {
                let mut m = machine();
                let acquire = m.step(Event::Start(Purpose::Restore)).effect.unwrap();
                assert_eq!(m.step(evidence), Transition::default());
                assert_eq!(m.pending, Some(acquire));

                let failed = m.step(Event::Reply {
                    id: acquire.id,
                    reply: failure,
                });

                assert_eq!(
                    failed.effect.map(|effect| effect.kind),
                    Some(EffectKind::FenceSnapshot),
                    "acquisition failure must reconcile retained succession before retry"
                );
                assert_eq!(m.state(), State::Fence);
            }
        }
    }

    #[test]
    fn acquisition_failure_without_matching_succession_keeps_retry_policy() {
        for evidence in [
            None,
            Some(Event::OwnerDead {
                transaction: 8,
                owner: 11,
            }),
            Some(Event::ProtocolFenced {
                transaction: 8,
                owner: None,
            }),
        ] {
            for failure in [Reply::Failed, Reply::Indeterminate, Reply::Done] {
                let mut m = machine();
                let acquire = m.step(Event::Start(Purpose::Restore)).effect.unwrap();
                if let Some(evidence) = evidence {
                    assert_eq!(m.step(evidence), Transition::default());
                }
                let failed = m.step(Event::Reply {
                    id: acquire.id,
                    reply: failure,
                });
                if failure == Reply::Failed {
                    assert_eq!(
                        failed.effect.map(|effect| effect.kind),
                        Some(EffectKind::AcquireSnapshot)
                    );
                    assert_eq!(m.acquire_remaining, 1);
                } else {
                    assert_eq!(failed.effect, None);
                    assert_eq!(failed.result, Some(Outcome::Pending));
                    assert_eq!(m.state(), State::Ambiguous);
                }
            }
        }
    }

    #[test]
    fn mediation_without_succession_never_takes_over() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(RecordClass::Active, OwnerClass::Other(11), Authority::None),
        );
        m.step(Event::OwnerDead {
            transaction: 8,
            owner: 11,
        });
        m.step(Event::OwnerDead {
            transaction: 7,
            owner: 12,
        });
        let t = reply(&mut m, Reply::Failed);
        assert_eq!(t.effect, None);
        assert_eq!(t.result, Some(Outcome::Pending));
    }

    #[test]
    fn fence_authority_outcome_matrix() {
        for authority in [
            Authority::None,
            Authority::NewlyGranted(21),
            Authority::RevalidatedRetained(22),
        ] {
            let mut m = machine();
            let held = match authority {
                Authority::RevalidatedRetained(epoch) => Authority::NewlyGranted(epoch),
                _ => Authority::None,
            };
            acquire(
                &mut m,
                snapshot(RecordClass::Active, OwnerClass::Uncertain, held),
            );
            m.step(Event::ProtocolFenced {
                transaction: 7,
                owner: None,
            });
            reply(&mut m, Reply::Failed);
            let t = reply(
                &mut m,
                Reply::Snapshot(snapshot(RecordClass::Active, OwnerClass::Absent, authority)),
            );
            let expected = if authority == Authority::None {
                EffectKind::AcquireSnapshot
            } else {
                EffectKind::WriteRestorePending
            };
            assert_eq!(t.effect.unwrap().kind, expected);
        }
    }

    #[test]
    fn rejected_record_write_prohibition_all_events() {
        for record in [
            RecordClass::Invalid,
            RecordClass::Unsupported,
            RecordClass::Legacy,
            RecordClass::WrongIdentity,
        ] {
            for event in events() {
                let mut m = machine();
                acquire(
                    &mut m,
                    snapshot(record, OwnerClass::Absent, Authority::NewlyGranted(2)),
                );
                let t = m.step(event);
                assert!(m.record_write_prohibited());
                assert_ne!(
                    t.effect.map(|e| e.kind),
                    Some(EffectKind::WriteRestorePending)
                );
                assert_ne!(t.result, Some(Outcome::ReadyForRecovery));
            }
        }
    }

    #[test]
    fn rejected_record_identity_precedes_live_owner_control() {
        let mut m = machine();
        let t = acquire(
            &mut m,
            snapshot(
                RecordClass::WrongIdentity,
                OwnerClass::Other(11),
                Authority::NewlyGranted(2),
            ),
        );
        assert_eq!(t.effect, None);
        assert_eq!(m.state(), State::Ambiguous);
    }

    #[test]
    fn superseded_acquisition_purpose_matrix() {
        for owner in [OwnerClass::Absent, OwnerClass::SameActorRevalidated] {
            let mut m = machine();
            m.authority = Authority::NewlyGranted(2);
            let t = acquire(
                &mut m,
                snapshot(
                    RecordClass::Superseded,
                    owner,
                    Authority::RevalidatedRetained(2),
                ),
            );
            assert_eq!(t.effect.unwrap().kind, EffectKind::WriteRestorePending);
            assert!(m.visible_only());
            let t = reply(&mut m, Reply::Done);
            assert_eq!(t.result, Some(Outcome::ReadyForRecovery));
            assert!(m.visible_only());
            assert_eq!(m.step(Event::Hide).result, Some(Outcome::Failed));
            assert_eq!(m.step(Event::Rearm).result, Some(Outcome::Failed));
        }
    }

    #[test]
    fn safe_terminal_after_cleanup_failure_all_events() {
        for event in events() {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Safe,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            reply(&mut m, Reply::Failed);
            let t = m.step(event);
            assert!(m.terminal_safe);
            assert_ne!(
                t.effect.map(|e| e.kind),
                Some(EffectKind::WriteRestorePending)
            );
            assert_ne!(t.result, Some(Outcome::ReadyForRecovery));
        }
    }

    #[test]
    fn uncertain_cleanup_release_reacquires_before_retry() {
        for uncertain in [
            Reply::Indeterminate,
            Reply::Snapshot(snapshot(
                RecordClass::Safe,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            )),
        ] {
            for event in [Event::Restore, Event::HostLost, Event::ExternalChange] {
                let mut m = machine();
                acquire(
                    &mut m,
                    snapshot(
                        RecordClass::Safe,
                        OwnerClass::Absent,
                        Authority::NewlyGranted(2),
                    ),
                );
                assert_eq!(
                    reply(&mut m, Reply::Done).effect.unwrap().kind,
                    EffectKind::ReleaseAuthority
                );
                assert_eq!(reply(&mut m, uncertain).result, Some(Outcome::Pending));
                assert!(m.terminal_safe && m.disarmed);
                assert_eq!(m.state(), State::Ambiguous);
                let retry = m.step(event);
                assert_eq!(retry.effect.unwrap().kind, EffectKind::AcquireSnapshot);
                assert!(m.terminal_safe && m.disarmed);
                let resumed = reply(
                    &mut m,
                    Reply::Snapshot(snapshot(
                        RecordClass::Safe,
                        OwnerClass::Absent,
                        Authority::NewlyGranted(3),
                    )),
                );
                assert_eq!(resumed.effect.unwrap().kind, EffectKind::ReleaseAuthority);
                assert!(m.terminal_safe && m.disarmed);
                assert_eq!(
                    reply(&mut m, Reply::Done).result,
                    Some(Outcome::AlreadySafe)
                );
            }
        }
    }

    #[test]
    fn uncertain_cleanup_release_rejects_retained_epoch_and_exhausted_acquisition() {
        for authority in [Authority::None, Authority::RevalidatedRetained(2)] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Safe,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            reply(&mut m, Reply::Done);
            reply(&mut m, Reply::Indeterminate);
            assert_eq!(
                m.step(Event::Restore).effect.unwrap().kind,
                EffectKind::AcquireSnapshot
            );
            let retry = reply(
                &mut m,
                Reply::Snapshot(snapshot(RecordClass::Safe, OwnerClass::Absent, authority)),
            );
            let expected = if authority == Authority::None {
                EffectKind::AcquireSnapshot
            } else {
                EffectKind::FenceSnapshot
            };
            assert_eq!(retry.effect.unwrap().kind, expected);
            assert!(m.terminal_safe && m.disarmed);
        }

        let mut m = RecoveryPrototype::new(7, 1);
        acquire(
            &mut m,
            snapshot(
                RecordClass::Safe,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        reply(&mut m, Reply::Done);
        reply(&mut m, Reply::Indeterminate);
        for _ in 0..3 {
            let retry = m.step(Event::Restore);
            assert_eq!(retry.effect, None);
            assert_eq!(retry.result, Some(Outcome::Pending));
            assert!(m.terminal_safe && m.disarmed);
        }
    }

    #[test]
    fn terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner() {
        for owner in [OwnerClass::Other(11), OwnerClass::Uncertain] {
            for entry in [Event::Restore, Event::Start(Purpose::Normal)] {
                let mut m = machine();
                acquire(
                    &mut m,
                    snapshot(
                        RecordClass::Safe,
                        OwnerClass::Absent,
                        Authority::NewlyGranted(2),
                    ),
                );
                reply(&mut m, Reply::Done);
                let old_release = m.pending.unwrap();
                reply(&mut m, Reply::Indeterminate);
                let acquisition = m.step(entry).effect.unwrap();
                assert_eq!(acquisition.kind, EffectKind::AcquireSnapshot);
                let mediated = reply(
                    &mut m,
                    Reply::Snapshot(snapshot(RecordClass::Safe, owner, Authority::None)),
                );
                let request = mediated.effect.unwrap();
                assert_eq!(request.kind, EffectKind::RequestOwnerRestore, "{owner:?}");
                assert!(m.terminal_safe && m.disarmed);
                assert_eq!(m.authority, Authority::None);
                assert_eq!(m.purpose, Purpose::Restore);
                assert_eq!(
                    m.step(Event::Reply {
                        id: old_release.id,
                        reply: Reply::Done,
                    }),
                    Transition::default()
                );
                assert_eq!(m.pending, Some(request));
                assert_eq!(reply(&mut m, Reply::Done).result, Some(Outcome::Pending));
                assert!(m.terminal_safe && m.disarmed);
                assert_eq!(m.step(Event::Rearm).result, Some(Outcome::Failed));
            }
        }
    }

    #[test]
    fn newly_observed_safe_survives_owner_mediation_and_record_regression() {
        for owner in [OwnerClass::Other(11), OwnerClass::Uncertain] {
            for purpose in [Purpose::Normal, Purpose::Restore] {
                for completion in [Reply::Done, Reply::Failed, Reply::Indeterminate] {
                    let mut m = machine();
                    m.step(Event::Start(purpose));
                    let mediated = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(RecordClass::Safe, owner, Authority::None)),
                    );
                    let expected =
                        if purpose == Purpose::Normal && matches!(owner, OwnerClass::Other(_)) {
                            EffectKind::SignalOwner
                        } else {
                            EffectKind::RequestOwnerRestore
                        };
                    assert_eq!(mediated.effect.unwrap().kind, expected);
                    reply(&mut m, completion);
                    assert_eq!(
                        m.step(Event::Restore).effect.unwrap().kind,
                        EffectKind::AcquireSnapshot
                    );
                    let acquired = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            RecordClass::Active,
                            OwnerClass::Absent,
                            Authority::NewlyGranted(2),
                        )),
                    );
                    assert_eq!(
                        acquired.effect.unwrap().kind,
                        EffectKind::DisarmGuard,
                        "{owner:?}, {purpose:?}, {completion:?}"
                    );
                    assert!(m.terminal_safe && m.restore_only);
                    assert_eq!(m.step(Event::Rearm).result, Some(Outcome::Failed));
                }
            }
        }
    }

    #[test]
    fn unaccepted_safe_snapshot_never_establishes_terminal_cleanup() {
        for owner in [OwnerClass::Other(11), OwnerClass::Uncertain] {
            for invalid_epoch in [false, true] {
                let mut m = machine();
                m.step(Event::Start(Purpose::Restore));
                let mut value = snapshot(RecordClass::Safe, owner, Authority::None);
                if invalid_epoch {
                    value.authority = Authority::NewlyGranted(0);
                } else {
                    value.settled = false;
                }
                assert_eq!(
                    reply(&mut m, Reply::Snapshot(value)).effect.unwrap().kind,
                    EffectKind::FenceSnapshot
                );
                assert!(!m.terminal_safe);
                assert_eq!(
                    reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            RecordClass::Active,
                            OwnerClass::Absent,
                            Authority::NewlyGranted(2),
                        )),
                    )
                    .effect
                    .unwrap()
                    .kind,
                    EffectKind::WriteRestorePending
                );
            }
        }
    }

    #[test]
    fn superseded_snapshot_survives_owner_mediation_and_record_regression() {
        for owner in [OwnerClass::Other(11), OwnerClass::Uncertain] {
            for purpose in [Purpose::Normal, Purpose::Restore] {
                for completion in [Reply::Done, Reply::Failed, Reply::Indeterminate] {
                    let mut m = machine();
                    m.step(Event::Start(purpose));
                    let mediated = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(RecordClass::Superseded, owner, Authority::None)),
                    );
                    let expected =
                        if purpose == Purpose::Normal && matches!(owner, OwnerClass::Other(_)) {
                            EffectKind::SignalOwner
                        } else {
                            EffectKind::RequestOwnerRestore
                        };
                    assert_eq!(mediated.effect.unwrap().kind, expected);
                    reply(&mut m, completion);
                    assert_eq!(
                        m.step(Event::Restore).effect.unwrap().kind,
                        EffectKind::AcquireSnapshot
                    );
                    let acquired = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            RecordClass::Active,
                            OwnerClass::Absent,
                            Authority::NewlyGranted(2),
                        )),
                    );
                    assert_eq!(
                        acquired.effect.unwrap().kind,
                        EffectKind::WriteRestorePending
                    );
                    assert!(m.visible_only(), "{owner:?}, {purpose:?}, {completion:?}");
                    assert_eq!(
                        reply(&mut m, Reply::Done).result,
                        Some(Outcome::ReadyForRecovery)
                    );
                    assert!(m.visible_only());
                    assert!(
                        m.into_budgeted_reads(
                            11,
                            RecoveryReadLimits {
                                episode_reads: 2,
                                lifetime_reads: 3,
                                elapsed: 10
                            },
                            RecoveryReadCounters {
                                episode_reads: 0,
                                lifetime_reads: 0
                            },
                            0,
                        )
                        .unwrap()
                        .visible_only()
                    );
                }
            }
        }
    }

    #[test]
    fn zero_owner_snapshot_never_adopts_terminal_or_authority_evidence() {
        for record in [RecordClass::Safe, RecordClass::Superseded] {
            for retained in [false, true] {
                for fenced in [false, true] {
                    let mut m = machine();
                    if retained {
                        acquire(
                            &mut m,
                            snapshot(
                                RecordClass::Absent,
                                OwnerClass::Absent,
                                Authority::NewlyGranted(2),
                            ),
                        );
                        reply(&mut m, Reply::Failed);
                        m.step(Event::Restore);
                    } else {
                        m.step(Event::Start(Purpose::Restore));
                    }
                    if fenced {
                        m.step(Event::AuthorityLost);
                    }
                    let before_authority = m.authority;
                    let invalid = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            record,
                            OwnerClass::Other(0),
                            Authority::NewlyGranted(3),
                        )),
                    );
                    assert!(
                        !m.terminal_safe,
                        "zero owner must not establish terminal Safe"
                    );
                    assert!(
                        !m.visible_only(),
                        "zero owner must not establish supersession"
                    );
                    assert_eq!(m.authority, before_authority);
                    if fenced {
                        assert_eq!(invalid.effect, None);
                        assert_eq!(invalid.result, Some(Outcome::Pending));
                        assert_eq!(m.state(), State::Ambiguous);
                        m.step(Event::Restore);
                    } else {
                        assert_eq!(invalid.effect.unwrap().kind, EffectKind::FenceSnapshot);
                    }
                    let valid = reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            RecordClass::Active,
                            OwnerClass::Absent,
                            Authority::NewlyGranted(4),
                        )),
                    );
                    assert_eq!(valid.effect.unwrap().kind, EffectKind::WriteRestorePending);
                    assert!(!m.terminal_safe && !m.visible_only());
                }
            }
        }
    }

    #[test]
    fn unaccepted_superseded_snapshot_never_latches_visible_only() {
        for owner in [OwnerClass::Other(11), OwnerClass::Uncertain] {
            for invalid_epoch in [false, true] {
                let mut m = machine();
                m.step(Event::Start(Purpose::Restore));
                let mut value = snapshot(RecordClass::Superseded, owner, Authority::None);
                if invalid_epoch {
                    value.authority = Authority::NewlyGranted(0);
                } else {
                    value.settled = false;
                }
                assert_eq!(
                    reply(&mut m, Reply::Snapshot(value)).effect.unwrap().kind,
                    EffectKind::FenceSnapshot
                );
                assert!(!m.visible_only());
                assert_eq!(
                    reply(
                        &mut m,
                        Reply::Snapshot(snapshot(
                            RecordClass::Active,
                            OwnerClass::Absent,
                            Authority::NewlyGranted(2),
                        )),
                    )
                    .effect
                    .unwrap()
                    .kind,
                    EffectKind::WriteRestorePending
                );
                assert!(!m.visible_only());
            }
        }
    }

    #[test]
    fn definite_cleanup_release_failure_retains_authorized_retry() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(
                RecordClass::Safe,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        reply(&mut m, Reply::Done);
        assert_eq!(reply(&mut m, Reply::Failed).result, Some(Outcome::Pending));
        assert_eq!(
            m.step(Event::Restore).effect.unwrap().kind,
            EffectKind::ReleaseAuthority
        );
        assert!(m.terminal_safe && m.disarmed);
    }

    #[test]
    fn safe_disarm_precedes_release_and_rearm_stays_disabled() {
        let mut m = machine();
        assert_eq!(
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Safe,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2)
                )
            )
            .effect
            .unwrap()
            .kind,
            EffectKind::DisarmGuard
        );
        assert_eq!(
            reply(&mut m, Reply::Done).effect.unwrap().kind,
            EffectKind::ReleaseAuthority
        );
        assert_eq!(
            reply(&mut m, Reply::Done).result,
            Some(Outcome::AlreadySafe)
        );
        assert_eq!(m.step(Event::Rearm).result, Some(Outcome::Failed));
    }

    #[test]
    fn stale_replies_and_duplicate_restore_preserve_pending_effect() {
        let mut m = machine();
        m.step(Event::Start(Purpose::Restore));
        let p = m.pending;
        assert_eq!(m.step(Event::Restore).effect, None);
        assert_eq!(
            m.step(Event::Reply {
                id: 999,
                reply: Reply::Done
            })
            .effect,
            None
        );
        assert_eq!(m.pending, p);
    }

    #[test]
    fn replayed_disarm_acknowledgement_never_completes_pending_release() {
        let mut m = machine();
        let disarm = acquire(
            &mut m,
            snapshot(
                RecordClass::Safe,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        )
        .effect
        .unwrap();
        assert_eq!(disarm.kind, EffectKind::DisarmGuard);
        let acknowledgement = Event::Reply {
            id: disarm.id,
            reply: Reply::Done,
        };
        let transition = m.step(acknowledgement);
        let release = transition.effect.unwrap();
        assert_eq!(release.kind, EffectKind::ReleaseAuthority);
        assert_ne!(release.id, disarm.id);
        assert_eq!(transition.result, None);
        assert_eq!(m.state(), State::CleanupRelease);
        let before = m;

        for _ in 0..3 {
            assert_eq!(m.step(acknowledgement), Transition::default());
            assert_eq!(m, before);
        }

        let completion = Event::Reply {
            id: release.id,
            reply: Reply::Done,
        };
        assert_eq!(
            m.step(completion),
            Transition {
                effect: None,
                result: Some(Outcome::AlreadySafe),
            }
        );
        assert_eq!(m.state(), State::Suspended);
        assert_eq!(m.authority, Authority::None);
        assert_eq!(m.pending, None);
        let completed = m;
        for replay in [acknowledgement, completion] {
            assert_eq!(m.step(replay), Transition::default());
            assert_eq!(m, completed);
        }
    }

    #[test]
    fn duplicate_restore_preserves_pending_suspension_write() {
        let mut m = machine();
        let started = acquire(
            &mut m,
            snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        let write = started.effect.unwrap();
        assert_eq!(write.kind, EffectKind::WriteRestorePending);
        let before = m;
        for _ in 0..3 {
            assert_eq!(m.step(Event::Restore), Transition::default());
            assert_eq!(m, before);
        }
        let completed = m.step(Event::Reply {
            id: write.id,
            reply: Reply::Done,
        });
        assert_eq!(completed.result, Some(Outcome::ReadyForRecovery));
        assert_eq!(completed.effect, None);
    }

    #[test]
    fn simultaneous_restore_and_startup_keeps_single_pending_recovery() {
        let mut m = machine();
        let started = acquire(
            &mut m,
            snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        let pending = started.effect.expect("recovery write must be pending");
        assert_eq!(pending.kind, EffectKind::WriteRestorePending);

        let before = m;
        for event in [Event::Restore, Event::Start(Purpose::Normal)] {
            assert_eq!(m.step(event), Transition::default());
            assert_eq!(m, before);
        }

        assert_eq!(
            m.step(Event::Reply {
                id: pending.id,
                reply: Reply::Done,
            })
            .result,
            Some(Outcome::ReadyForRecovery)
        );
    }

    #[test]
    fn duplicate_restore_preserves_ready_recovery_handoff() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        assert_eq!(
            reply(&mut m, Reply::Done).result,
            Some(Outcome::ReadyForRecovery)
        );
        let before = m;
        for _ in 0..3 {
            assert_eq!(m.step(Event::Restore), Transition::default());
            assert_eq!(m, before);
        }
    }

    #[test]
    fn host_loss_suspension_survives_restore_and_restart() {
        let mut m = machine();
        let started = acquire(
            &mut m,
            snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        let write = started.effect.unwrap();
        assert_eq!(write.kind, EffectKind::WriteRestorePending);

        let fence = m.step(Event::HostLost).effect.unwrap();
        assert_eq!(fence.kind, EffectKind::FenceSnapshot);
        assert!(m.host_wait_required());
        assert!(m.restore_only);
        assert_eq!(m.purpose, Purpose::Restore);

        // The loss fences the old write; its late acknowledgement cannot clear
        // the suspension or authorize a new visibility operation.
        assert_eq!(
            m.step(Event::Reply {
                id: write.id,
                reply: Reply::Done,
            }),
            Transition::default()
        );
        assert_eq!(m.pending, Some(fence));

        let next = m.step(Event::Reply {
            id: fence.id,
            reply: Reply::Snapshot(snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(3),
            )),
        });
        let write = next.effect.unwrap();
        assert_eq!(write.kind, EffectKind::WriteRestorePending);
        assert!(m.host_wait_required());
        assert_eq!(m.purpose, Purpose::Restore);

        assert_eq!(
            m.step(Event::Reply {
                id: write.id,
                reply: Reply::Done,
            })
            .result,
            Some(Outcome::ReadyForRecovery)
        );
        let before_restart = m;
        assert_eq!(m.step(Event::Restore), Transition::default());
        assert_eq!(m, before_restart);

        let restarted = m.step(Event::Start(Purpose::Normal));
        assert_eq!(restarted.effect.unwrap().kind, EffectKind::AcquireSnapshot);
        assert!(m.host_wait_required());
        assert!(m.restore_only);
        assert_eq!(m.purpose, Purpose::Restore);
        assert_eq!(m.step(Event::Hide).result, Some(Outcome::Failed));
        assert_eq!(m.step(Event::Rearm).result, Some(Outcome::Failed));
    }

    #[test]
    fn duplicate_restore_keeps_matching_write_failure_observable() {
        let mut m = machine();
        let started = acquire(
            &mut m,
            snapshot(
                RecordClass::Absent,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        let write = started.effect.unwrap();
        m.step(Event::Restore);
        let failed = m.step(Event::Reply {
            id: write.id,
            reply: Reply::Failed,
        });
        assert_eq!(failed.result, Some(Outcome::Pending));
        assert_eq!(failed.effect, None);
        assert_eq!(m.state(), State::Suspended);
        assert_eq!(
            m.step(Event::Restore).effect.unwrap().kind,
            EffectKind::AcquireSnapshot
        );
    }

    #[test]
    fn restore_retry_reacquires_before_using_retained_authority() {
        for ambiguous in [false, true] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Absent,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            if ambiguous {
                reply(&mut m, Reply::Indeterminate);
                reply(&mut m, Reply::Failed);
                assert_eq!(m.state(), State::Ambiguous);
            } else {
                reply(&mut m, Reply::Failed);
                assert_eq!(m.state(), State::Suspended);
            }
            let stale = m.next_effect - 1;
            assert_eq!(m.authority, Authority::NewlyGranted(2));
            let reacquire = m.step(Event::Restore).effect.unwrap();
            assert_eq!(reacquire.kind, EffectKind::AcquireSnapshot);
            assert_eq!(m.acquire_remaining, 1);
            assert_eq!(m.purpose, Purpose::Restore);
            assert_eq!(m.step(Event::Restore), Transition::default());
            assert_eq!(
                m.step(Event::Reply {
                    id: stale,
                    reply: Reply::Done,
                }),
                Transition::default()
            );
            assert_eq!(m.pending, Some(reacquire));
        }
    }

    #[test]
    fn restore_retry_uses_fresh_owner_and_authority_classification() {
        for fresh in [
            snapshot(RecordClass::Active, OwnerClass::Other(11), Authority::None),
            snapshot(RecordClass::Active, OwnerClass::Absent, Authority::None),
            snapshot(
                RecordClass::Active,
                OwnerClass::SameActorRevalidated,
                Authority::RevalidatedRetained(2),
            ),
            snapshot(
                RecordClass::Active,
                OwnerClass::SameActorRevalidated,
                Authority::RevalidatedRetained(3),
            ),
            snapshot(
                RecordClass::WrongIdentity,
                OwnerClass::Absent,
                Authority::NewlyGranted(3),
            ),
        ] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Absent,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            reply(&mut m, Reply::Failed);
            assert_eq!(
                m.step(Event::Restore).effect.unwrap().kind,
                EffectKind::AcquireSnapshot
            );
            let classified = reply(&mut m, Reply::Snapshot(fresh));
            let expected = match (fresh.record, fresh.owner, fresh.authority) {
                (RecordClass::WrongIdentity, _, _) => None,
                (_, OwnerClass::Other(_), _) => Some(EffectKind::RequestOwnerRestore),
                (_, _, Authority::None) => Some(EffectKind::AcquireSnapshot),
                (_, _, Authority::RevalidatedRetained(2)) => Some(EffectKind::WriteRestorePending),
                _ => Some(EffectKind::FenceSnapshot),
            };
            assert_eq!(classified.effect.map(|effect| effect.kind), expected);
            if fresh.authority == Authority::None {
                assert_eq!(m.authority, Authority::None);
            }
            if fresh.record == RecordClass::WrongIdentity {
                assert!(m.record_write_prohibited());
                assert_eq!(classified.result, Some(Outcome::Pending));
            }
        }
    }

    #[test]
    fn restore_retry_cannot_replenish_exhausted_acquisition_allowance() {
        let mut m = RecoveryPrototype::new(7, 1);
        acquire(
            &mut m,
            snapshot(
                RecordClass::Absent,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        reply(&mut m, Reply::Failed);
        let result = m.step(Event::Restore);
        assert_eq!(result.effect, None);
        assert_eq!(result.result, Some(Outcome::Pending));
        assert_eq!(m.acquire_remaining, 0);
        assert_eq!(m.state(), State::Suspended);
    }

    #[test]
    fn suspended_host_and_external_loss_keep_specialized_restore_route() {
        for loss in [Event::HostLost, Event::ExternalChange] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Absent,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            assert_eq!(reply(&mut m, Reply::Failed).result, Some(Outcome::Pending));
            assert_eq!(m.state(), State::Suspended);

            assert_eq!(
                m.step(loss).effect.unwrap().kind,
                EffectKind::WriteRestorePending
            );
            assert_eq!(m.purpose, Purpose::Restore);
            if loss == Event::HostLost {
                assert!(m.host_wait_required());
                assert!(!m.visible_only());
            } else {
                assert!(m.visible_only());
                assert!(!m.host_wait_required());
            }
        }
    }

    #[test]
    fn definite_suspension_failure_retains_prior_durable_recovery_handoff() {
        for record in [
            RecordClass::Prepared,
            RecordClass::HidePending,
            RecordClass::Active,
            RecordClass::RestorePending,
            RecordClass::Superseded,
        ] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(record, OwnerClass::Absent, Authority::NewlyGranted(2)),
            );
            let failed = reply(&mut m, Reply::Failed);
            assert_eq!(failed.effect, None);
            assert_eq!(failed.result, Some(Outcome::ReadyForRecovery), "{record:?}");
            assert_eq!(m.state(), State::ReadyForRecovery);
            assert_eq!(m.visible_only(), record == RecordClass::Superseded);
        }
    }

    #[test]
    fn definite_suspension_failure_without_durable_record_stays_pending() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(
                RecordClass::Absent,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        assert_eq!(reply(&mut m, Reply::Failed).result, Some(Outcome::Pending));
        assert_eq!(m.state(), State::Suspended);
    }

    #[test]
    fn suspension_commit_establishes_prior_durable_record_without_prior_snapshot_record() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(
                RecordClass::Absent,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        reply(&mut m, Reply::Done);
        assert_eq!(
            m.step(Event::HostLost).effect.unwrap().kind,
            EffectKind::WriteRestorePending
        );
        assert_eq!(
            reply(&mut m, Reply::Failed).result,
            Some(Outcome::ReadyForRecovery)
        );
        assert!(m.host_wait_required());
    }

    #[test]
    fn authority_loss_and_rejected_fence_discard_prior_durable_evidence() {
        for record in [
            RecordClass::Invalid,
            RecordClass::Unsupported,
            RecordClass::Legacy,
            RecordClass::WrongIdentity,
        ] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Active,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            assert!(m.prior_durable_recovery);
            m.step(Event::AuthorityLost);
            assert!(!m.prior_durable_recovery);
            let rejected = reply(
                &mut m,
                Reply::Snapshot(snapshot(
                    record,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(3),
                )),
            );
            assert_eq!(rejected.result, Some(Outcome::Pending));
            assert!(m.record_write_prohibited());
            assert!(!m.prior_durable_recovery);
            assert_eq!(m.step(Event::Restore).result, Some(Outcome::Pending));
        }
    }

    #[test]
    fn indeterminate_suspension_write_fences_despite_prior_durable_record() {
        let mut m = machine();
        acquire(
            &mut m,
            snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::NewlyGranted(2),
            ),
        );
        let uncertain = reply(&mut m, Reply::Indeterminate);
        assert_eq!(uncertain.effect.unwrap().kind, EffectKind::FenceSnapshot);
        assert_eq!(uncertain.result, None);
        let fresh = reply(
            &mut m,
            Reply::Snapshot(snapshot(
                RecordClass::Absent,
                OwnerClass::Absent,
                Authority::NewlyGranted(3),
            )),
        );
        assert_eq!(fresh.effect.unwrap().kind, EffectKind::WriteRestorePending);
        assert_eq!(reply(&mut m, Reply::Failed).result, Some(Outcome::Pending));
    }

    #[test]
    fn failed_suspension_handoff_preserves_host_wait_and_refreshes_fenced_evidence() {
        for record in [RecordClass::Active, RecordClass::Absent] {
            let mut m = machine();
            acquire(
                &mut m,
                snapshot(
                    RecordClass::Active,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            m.step(Event::HostLost);
            reply(
                &mut m,
                Reply::Snapshot(snapshot(
                    record,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(3),
                )),
            );
            let failed = reply(&mut m, Reply::Failed);
            assert!(m.host_wait_required());
            let expected = if record == RecordClass::Active {
                Outcome::ReadyForRecovery
            } else {
                Outcome::Pending
            };
            assert_eq!(failed.result, Some(expected));
        }
    }

    #[test]
    fn recovery_losses_still_fence_pending_suspension_write() {
        for event in [Event::HostLost, Event::AuthorityLost, Event::ExternalChange] {
            let mut m = machine();
            let started = acquire(
                &mut m,
                snapshot(
                    RecordClass::Active,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                ),
            );
            let write = started.effect.unwrap();
            let fenced = m.step(event).effect.unwrap();
            assert_eq!(fenced.kind, EffectKind::FenceSnapshot);
            assert!(fenced.id > write.id);
            assert_eq!(
                m.step(Event::Reply {
                    id: write.id,
                    reply: Reply::Done
                }),
                Transition::default()
            );
            assert_eq!(m.pending, Some(fenced));
            if event == Event::HostLost {
                assert!(m.host_wait_required());
            }
            if event == Event::ExternalChange {
                assert!(m.visible_only());
            }
        }
    }

    #[test]
    fn acquisition_is_bounded_and_never_writes_without_authority() {
        let mut m = RecoveryPrototype::new(7, 1);
        m.step(Event::Start(Purpose::Restore));
        let t = reply(
            &mut m,
            Reply::Snapshot(snapshot(
                RecordClass::Active,
                OwnerClass::Absent,
                Authority::None,
            )),
        );
        assert_eq!(t.effect, None);
        assert_eq!(t.result, Some(Outcome::Pending));
        assert_eq!(m.state(), State::Suspended);
    }

    #[test]
    fn acquisition_none_never_reuses_retained_authority() {
        for record in [RecordClass::Active, RecordClass::Safe] {
            let mut m = machine();
            m.authority = Authority::NewlyGranted(15);
            let t = acquire(
                &mut m,
                snapshot(record, OwnerClass::Absent, Authority::None),
            );
            assert_eq!(t.effect.unwrap().kind, EffectKind::AcquireSnapshot);
            assert_eq!(m.authority, Authority::None);
        }
    }

    fn events() -> [Event; 11] {
        [
            Event::Start(Purpose::Normal),
            Event::Start(Purpose::Restore),
            Event::Restore,
            Event::Hide,
            Event::Rearm,
            Event::HostLost,
            Event::AuthorityLost,
            Event::ExternalChange,
            Event::OwnerDead {
                transaction: 7,
                owner: 11,
            },
            Event::ProtocolFenced {
                transaction: 7,
                owner: None,
            },
            Event::Reply {
                id: 999,
                reply: Reply::Indeterminate,
            },
        ]
    }

    #[test]
    fn transition_matrix_coordination_subset_all_pairs_is_deterministic() {
        let mut starts = vec![machine()];
        for record in [
            RecordClass::Absent,
            RecordClass::Active,
            RecordClass::Superseded,
            RecordClass::Safe,
            RecordClass::Invalid,
        ] {
            for owner in [
                OwnerClass::Absent,
                OwnerClass::Other(11),
                OwnerClass::Uncertain,
                OwnerClass::SameActorUnvalidated,
            ] {
                let mut m = machine();
                m.step(Event::Start(Purpose::Restore));
                starts.push(m);
                reply(
                    &mut m,
                    Reply::Snapshot(snapshot(record, owner, Authority::NewlyGranted(2))),
                );
                starts.push(m);
                if m.pending.is_some() {
                    reply(&mut m, Reply::Failed);
                    starts.push(m);
                }
            }
        }
        for state in [
            State::Idle,
            State::Acquire,
            State::Signal,
            State::LiveRequest,
            State::Fence,
            State::WriteRestorePending,
            State::ReadyForRecovery,
            State::CleanupDisarm,
            State::CleanupRelease,
            State::Suspended,
            State::Ambiguous,
        ] {
            let mut m = machine();
            m.state = state;
            m.authority = Authority::NewlyGranted(2);
            let kind = match state {
                State::Acquire => Some(EffectKind::AcquireSnapshot),
                State::Signal => Some(EffectKind::SignalOwner),
                State::LiveRequest => Some(EffectKind::RequestOwnerRestore),
                State::Fence => Some(EffectKind::FenceSnapshot),
                State::WriteRestorePending => Some(EffectKind::WriteRestorePending),
                State::CleanupDisarm => Some(EffectKind::DisarmGuard),
                State::CleanupRelease => Some(EffectKind::ReleaseAuthority),
                _ => None,
            };
            m.pending = kind.map(|kind| Effect { id: 1, kind });
            m.next_effect = 2;
            if matches!(state, State::CleanupDisarm | State::CleanupRelease) {
                m.terminal_safe = true;
            }
            starts.push(m);
        }
        for m in starts {
            let mut cases = events().to_vec();
            for reply in [
                Reply::Done,
                Reply::Failed,
                Reply::Indeterminate,
                Reply::Snapshot(snapshot(
                    RecordClass::Active,
                    OwnerClass::Absent,
                    Authority::NewlyGranted(2),
                )),
            ] {
                cases.push(Event::Reply {
                    id: m.pending.map_or(999, |p| p.id),
                    reply,
                });
            }
            for event in cases {
                let mut a = m;
                let mut b = m;
                assert_eq!(a.step(event), b.step(event));
                assert_eq!(a, b);
                if let Some(effect) = a.pending {
                    assert!(effect.id > 0);
                    if effect.kind == EffectKind::WriteRestorePending {
                        assert_ne!(a.authority, Authority::None);
                        assert!(!a.write_prohibited && !a.terminal_safe);
                    }
                }
            }
        }
    }
}

/// Opaque experimental binding. Adapters must establish current scoped authority;
/// nonzero numbers alone do not authenticate a transaction or authority epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryBudgetBinding {
    pub transaction: u64,
    pub authority_epoch: u64,
    /// Unique adapter-issued recovery attempt within the transaction and epoch.
    pub attempt_id: u64,
}

/// Caller-selected probe bounds, not reviewed production retry parameters.
/// Elapsed values use one caller-selected monotonic unit from first recovery entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryReadLimits {
    pub episode_reads: u64,
    pub lifetime_reads: u64,
    pub elapsed: u64,
}

/// Previously committed read consumption. No automatic event replenishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryReadCounters {
    pub episode_reads: u64,
    pub lifetime_reads: u64,
}

/// Proposed exact budget commit. Persistence must retain every other record field,
/// including suspension, hide certificates, supersession and attempt counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryBudgetWrite {
    pub effect_id: u64,
    pub binding: RecoveryBudgetBinding,
    pub counters: RecoveryReadCounters,
}

/// Classification of the exact correlated write, under execution-time authority.
/// Committed requires positive confirmation of its exact durable revision.
/// Malformed matching success must be classified Indeterminate by the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryBudgetReply {
    Committed,
    Failed,
    Indeterminate,
}

/// One non-cloneable budgeted observation handoff, never visibility permission.
/// A future adapter must consume it once, revalidate authority and enforce the
/// process-local elapsed deadline at execution. No production adapter exists.
#[derive(Debug, PartialEq, Eq)]
pub struct RecoveryBudgetRead {
    effect_id: u64,
    binding: RecoveryBudgetBinding,
}

impl RecoveryBudgetRead {
    pub const fn effect_id(&self) -> u64 {
        self.effect_id
    }

    pub const fn binding(&self) -> RecoveryBudgetBinding {
        self.binding
    }
}

/// Budget-only effect/result. ReadProof supplies no ownership, host, settlement,
/// eligibility or observation evidence and can never authorize Change(Visible).
#[derive(Debug, PartialEq, Eq)]
pub enum RecoveryReadStep {
    WriteBudget(RecoveryBudgetWrite),
    ReadProof(RecoveryBudgetRead),
    FenceRequired,
    Pending,
    Ignored,
}

/// Experimental prerequisite for NextRead / Write(Budget), isolated from the
/// coordination prototype. It performs no observation, write or visibility action.
///
/// Construct only after coordinated suspension with compatible nonterminal record,
/// current authority and no write prohibition. Retain one gate for this episode;
/// reconstructing one with stale counters or a new elapsed origin bypasses bounds.
/// Host waits, explicit episodes, attempt budgets and native effects are excluded.
/// Failed/uncertain commits and invalidation stop this instance permanently. A
/// fresh coordinated reconciliation is required outside this isolated subset.
#[derive(Debug)]
pub struct RecoveryReadBudget {
    binding: RecoveryBudgetBinding,
    limits: RecoveryReadLimits,
    counters: RecoveryReadCounters,
    elapsed_high_water: u64,
    next_effect: u64,
    pending: Option<RecoveryBudgetWrite>,
    reading: Option<u64>,
    stopped: bool,
}

impl RecoveryReadBudget {
    /// Receives already committed counters and total process-local elapsed time.
    /// Rejects inconsistent data; no numeric production defaults are selected.
    pub fn new(
        binding: RecoveryBudgetBinding,
        limits: RecoveryReadLimits,
        counters: RecoveryReadCounters,
        elapsed: u64,
    ) -> Option<Self> {
        if binding.transaction == 0
            || binding.authority_epoch == 0
            || binding.attempt_id == 0
            || limits.episode_reads == 0
            || limits.lifetime_reads == 0
            || limits.elapsed == 0
            || counters.episode_reads > limits.episode_reads
            || counters.lifetime_reads > limits.lifetime_reads
            || counters.episode_reads > counters.lifetime_reads
        {
            return None;
        }
        Some(Self {
            binding,
            limits,
            counters,
            elapsed_high_water: elapsed,
            next_effect: 1,
            pending: None,
            reading: None,
            stopped: false,
        })
    }

    pub const fn counters(&self) -> RecoveryReadCounters {
        self.counters
    }

    /// Loss, supersession, terminal Safe or write prohibition must invalidate this
    /// gate before another effect is dispatched. This does not settle native work.
    pub fn invalidate(&mut self) {
        self.stopped = true;
        self.pending = None;
        self.reading = None;
    }

    /// Consume the exact handoff only after positive read settlement. Dropping a
    /// handoff leaves this gate occupied; cancellation alone is not settlement.
    /// An indeterminate observation instead requires invalidation and recovery.
    pub fn settle_read(&mut self, read: RecoveryBudgetRead, elapsed: u64) -> bool {
        self.elapsed_high_water = self.elapsed_high_water.max(elapsed);
        if self.stopped || read.binding != self.binding || self.reading != Some(read.effect_id) {
            return false;
        }
        self.reading = None;
        if self.elapsed_high_water >= self.limits.elapsed {
            self.stopped = true;
        }
        true
    }

    /// Reserves the next budget increment before requesting a persistent commit.
    /// Repeated requests retain one outstanding commit and never reset elapsed time.
    pub fn request(&mut self, elapsed: u64) -> RecoveryReadStep {
        self.elapsed_high_water = self.elapsed_high_water.max(elapsed);
        if self.stopped {
            return RecoveryReadStep::Pending;
        }
        if self.pending.is_some() || self.reading.is_some() {
            return RecoveryReadStep::Ignored;
        }
        let proposed = self
            .counters
            .episode_reads
            .checked_add(1)
            .zip(self.counters.lifetime_reads.checked_add(1));
        let next_effect = self.next_effect.checked_add(1);
        let (Some((episode_reads, lifetime_reads)), Some(next_effect)) = (proposed, next_effect)
        else {
            self.stopped = true;
            return RecoveryReadStep::Pending;
        };
        if self.elapsed_high_water >= self.limits.elapsed
            || episode_reads > self.limits.episode_reads
            || lifetime_reads > self.limits.lifetime_reads
        {
            self.stopped = true;
            return RecoveryReadStep::Pending;
        }
        let write = RecoveryBudgetWrite {
            effect_id: self.next_effect,
            binding: self.binding,
            counters: RecoveryReadCounters {
                episode_reads,
                lifetime_reads,
            },
        };
        self.next_effect = next_effect;
        self.pending = Some(write);
        RecoveryReadStep::WriteBudget(write)
    }

    /// Only a matching exact committed write can expose one read handoff. A late
    /// commit still consumes counters but cannot extend the elapsed-time deadline.
    pub fn complete(
        &mut self,
        effect_id: u64,
        reply: RecoveryBudgetReply,
        elapsed: u64,
    ) -> RecoveryReadStep {
        self.elapsed_high_water = self.elapsed_high_water.max(elapsed);
        let Some(write) = self.pending else {
            return RecoveryReadStep::Ignored;
        };
        if write.effect_id != effect_id {
            return RecoveryReadStep::Ignored;
        }
        self.pending = None;
        match reply {
            RecoveryBudgetReply::Committed => {
                self.counters = write.counters;
                if self.elapsed_high_water >= self.limits.elapsed {
                    self.stopped = true;
                    return RecoveryReadStep::Pending;
                }
                self.reading = Some(write.effect_id);
                RecoveryReadStep::ReadProof(RecoveryBudgetRead {
                    effect_id: write.effect_id,
                    binding: write.binding,
                })
            }
            RecoveryBudgetReply::Failed => {
                self.stopped = true;
                RecoveryReadStep::Pending
            }
            RecoveryBudgetReply::Indeterminate => {
                self.stopped = true;
                RecoveryReadStep::FenceRequired
            }
        }
    }
}

#[cfg(test)]
mod read_budget_tests {
    use super::*;

    fn gate() -> RecoveryReadBudget {
        RecoveryReadBudget::new(
            RecoveryBudgetBinding {
                transaction: 7,
                authority_epoch: 3,
                attempt_id: 11,
            },
            RecoveryReadLimits {
                episode_reads: 3,
                lifetime_reads: 10,
                elapsed: 100,
            },
            RecoveryReadCounters {
                episode_reads: 1,
                lifetime_reads: 4,
            },
            0,
        )
        .unwrap()
    }

    fn write(step: RecoveryReadStep) -> RecoveryBudgetWrite {
        match step {
            RecoveryReadStep::WriteBudget(value) => value,
            other => panic!("expected budget write, got {other:?}"),
        }
    }

    #[test]
    fn recovery_read_budget_commit_precedes_every_read() {
        let mut gate = gate();
        let first = write(gate.request(1));
        assert_eq!(
            first.binding,
            RecoveryBudgetBinding {
                transaction: 7,
                authority_epoch: 3,
                attempt_id: 11
            }
        );
        assert_eq!(
            first.counters,
            RecoveryReadCounters {
                episode_reads: 2,
                lifetime_reads: 5
            }
        );
        assert_eq!(gate.counters().episode_reads, 1);
        let RecoveryReadStep::ReadProof(proof) =
            gate.complete(first.effect_id, RecoveryBudgetReply::Committed, 2)
        else {
            panic!("committed budget must expose exactly one read handoff")
        };
        assert_eq!(proof.binding(), first.binding);
        assert_eq!(proof.effect_id(), first.effect_id);
        assert_eq!(gate.counters(), first.counters);
        assert_eq!(
            gate.complete(first.effect_id, RecoveryBudgetReply::Committed, 2),
            RecoveryReadStep::Ignored
        );
        assert_eq!(gate.request(3), RecoveryReadStep::Ignored);
        assert!(gate.settle_read(proof, 3));
        let second = write(gate.request(3));
        assert!(second.effect_id > first.effect_id);
        assert_eq!(
            second.counters,
            RecoveryReadCounters {
                episode_reads: 3,
                lifetime_reads: 6
            }
        );
        assert!(matches!(
            gate.complete(second.effect_id, RecoveryBudgetReply::Committed, 4),
            RecoveryReadStep::ReadProof(_)
        ));
        assert_eq!(gate.request(5), RecoveryReadStep::Ignored);
    }

    #[test]
    fn recovery_read_budget_failed_uncertain_and_stale_replies_never_read() {
        for reply in [
            RecoveryBudgetReply::Failed,
            RecoveryBudgetReply::Indeterminate,
        ] {
            let mut gate = gate();
            let pending = write(gate.request(1));
            assert_eq!(
                gate.complete(pending.effect_id + 1, RecoveryBudgetReply::Committed, 2),
                RecoveryReadStep::Ignored
            );
            assert_eq!(
                gate.complete(pending.effect_id, reply, 3),
                if reply == RecoveryBudgetReply::Indeterminate {
                    RecoveryReadStep::FenceRequired
                } else {
                    RecoveryReadStep::Pending
                }
            );
            assert_eq!(
                gate.counters(),
                RecoveryReadCounters {
                    episode_reads: 1,
                    lifetime_reads: 4
                }
            );
            assert_eq!(gate.request(4), RecoveryReadStep::Pending);
            assert_eq!(
                gate.complete(pending.effect_id, RecoveryBudgetReply::Committed, 5),
                RecoveryReadStep::Ignored
            );
        }
        let mut gate = gate();
        let pending = write(gate.request(1));
        gate.invalidate();
        assert_eq!(
            gate.complete(pending.effect_id, RecoveryBudgetReply::Committed, 2),
            RecoveryReadStep::Ignored
        );
        assert_eq!(gate.request(3), RecoveryReadStep::Pending);
    }

    #[test]
    fn recovery_read_budget_invalid_exhausted_and_overflow_never_write() {
        let binding = RecoveryBudgetBinding {
            transaction: 7,
            authority_epoch: 3,
            attempt_id: 11,
        };
        let limits = RecoveryReadLimits {
            episode_reads: 3,
            lifetime_reads: 10,
            elapsed: 100,
        };
        let counts = RecoveryReadCounters {
            episode_reads: 1,
            lifetime_reads: 4,
        };
        for invalid in [
            RecoveryBudgetBinding {
                transaction: 0,
                ..binding
            },
            RecoveryBudgetBinding {
                authority_epoch: 0,
                ..binding
            },
            RecoveryBudgetBinding {
                attempt_id: 0,
                ..binding
            },
        ] {
            assert!(RecoveryReadBudget::new(invalid, limits, counts, 0).is_none());
        }
        for invalid in [
            RecoveryReadLimits {
                episode_reads: 0,
                ..limits
            },
            RecoveryReadLimits {
                lifetime_reads: 0,
                ..limits
            },
            RecoveryReadLimits {
                elapsed: 0,
                ..limits
            },
        ] {
            assert!(RecoveryReadBudget::new(binding, invalid, counts, 0).is_none());
        }
        for invalid in [
            RecoveryReadCounters {
                episode_reads: 4,
                lifetime_reads: 4,
            },
            RecoveryReadCounters {
                episode_reads: 1,
                lifetime_reads: 11,
            },
            RecoveryReadCounters {
                episode_reads: 2,
                lifetime_reads: 1,
            },
        ] {
            assert!(RecoveryReadBudget::new(binding, limits, invalid, 0).is_none());
        }
        for (limits, counts) in [
            (
                limits,
                RecoveryReadCounters {
                    episode_reads: 3,
                    lifetime_reads: 4,
                },
            ),
            (
                limits,
                RecoveryReadCounters {
                    episode_reads: 1,
                    lifetime_reads: 10,
                },
            ),
            (
                RecoveryReadLimits {
                    episode_reads: u64::MAX,
                    lifetime_reads: u64::MAX,
                    elapsed: 100,
                },
                RecoveryReadCounters {
                    episode_reads: u64::MAX,
                    lifetime_reads: u64::MAX,
                },
            ),
        ] {
            let mut gate = RecoveryReadBudget::new(binding, limits, counts, 0).unwrap();
            assert_eq!(gate.request(1), RecoveryReadStep::Pending);
            assert_eq!(gate.counters(), counts);
        }
    }

    #[test]
    fn recovery_read_budget_elapsed_rollback_never_replenishes_time() {
        let mut gate = gate();
        let pending = write(gate.request(10));
        assert_eq!(gate.request(100), RecoveryReadStep::Ignored);
        assert_eq!(
            gate.complete(pending.effect_id, RecoveryBudgetReply::Committed, 1),
            RecoveryReadStep::Pending
        );
        assert_eq!(gate.counters(), pending.counters);
        assert_eq!(gate.request(0), RecoveryReadStep::Pending);
        let mut gate = super::read_budget_tests::gate();
        assert_eq!(gate.request(100), RecoveryReadStep::Pending);
        assert_eq!(gate.request(0), RecoveryReadStep::Pending);
    }

    #[test]
    fn recovery_read_budget_duplicate_requests_preserve_pending_commit() {
        let mut gate = gate();
        let pending = write(gate.request(1));
        assert_eq!(gate.request(2), RecoveryReadStep::Ignored);
        assert_eq!(gate.counters().episode_reads, 1);
        assert!(matches!(
            gate.complete(pending.effect_id, RecoveryBudgetReply::Committed, 3),
            RecoveryReadStep::ReadProof(_)
        ));
        assert_eq!(gate.counters().episode_reads, 2);
    }

    #[test]
    fn recovery_read_budget_handoff_requires_matching_consumed_settlement() {
        let mut first = gate();
        let pending = write(first.request(1));
        let RecoveryReadStep::ReadProof(read) =
            first.complete(pending.effect_id, RecoveryBudgetReply::Committed, 2)
        else {
            panic!("expected read handoff")
        };
        assert_eq!(first.request(3), RecoveryReadStep::Ignored);
        assert!(!first.settle_read(
            RecoveryBudgetRead {
                effect_id: read.effect_id + 1,
                binding: read.binding
            },
            3
        ));
        assert_eq!(first.request(4), RecoveryReadStep::Ignored);
        assert!(!first.settle_read(
            RecoveryBudgetRead {
                effect_id: read.effect_id,
                binding: RecoveryBudgetBinding {
                    authority_epoch: 4,
                    ..read.binding
                }
            },
            4
        ));
        assert!(first.settle_read(read, 100));
        assert_eq!(first.request(0), RecoveryReadStep::Pending);
    }
}

/// Joined experimental coordination and read-budget results. Neither field grants
/// native observation authority or permission to command visibility.
#[derive(Debug, PartialEq, Eq)]
pub struct BudgetedReadTransition {
    pub coordination: Transition,
    pub read: RecoveryReadStep,
}

/// Owns a coordination handoff and its one read-budget gate together. This is a
/// pure sequencing integration, not a native adapter or authenticated capability.
/// The gate cannot be extracted, reset, cloned or rebuilt through this wrapper.
/// Counter provenance, globally unique attempt bindings and the original elapsed
/// origin still require a reviewed coordinator. Copying the experimental source
/// kernel or reconstructing caller counters elsewhere does not establish those
/// properties and must never be treated as recovery authority.
#[derive(Debug)]
pub struct BudgetedRecovery {
    kernel: RecoveryPrototype,
    budget: RecoveryReadBudget,
}

impl BudgetedRecovery {
    fn ready(&self) -> bool {
        self.kernel.budget_ready()
            && self.kernel.transaction == self.budget.binding.transaction
            && self.kernel.authority.epoch() == Some(self.budget.binding.authority_epoch)
    }

    pub fn visible_only(&self) -> bool {
        self.kernel.visible_only()
    }

    /// Request one durable consumption before a read. Host-wait retries and fresh
    /// episodes are not implemented; invalidation permanently stops this gate.
    pub fn request_read(&mut self, elapsed: u64) -> RecoveryReadStep {
        if !self.ready() {
            self.budget.invalidate();
        }
        self.budget.request(elapsed)
    }

    /// A correlated uncertain commit fences before another ordinary effect. A
    /// definite failure stops the existing gate without reconstructing counters.
    pub fn complete_budget(
        &mut self,
        effect_id: u64,
        reply: RecoveryBudgetReply,
        elapsed: u64,
    ) -> BudgetedReadTransition {
        if !self.ready() {
            self.budget.invalidate();
        }
        let read = self.budget.complete(effect_id, reply, elapsed);
        let coordination = if read == RecoveryReadStep::FenceRequired {
            self.kernel.step(Event::AuthorityLost)
        } else {
            Transition::default()
        };
        BudgetedReadTransition { coordination, read }
    }

    /// Consumes the handoff only after positive settlement established externally.
    /// No observation value or restore eligibility is inferred from settlement.
    pub fn settle_read(&mut self, read: RecoveryBudgetRead, elapsed: u64) -> bool {
        if !self.ready() {
            self.budget.invalidate();
        }
        self.budget.settle_read(read, elapsed)
    }

    /// Feed classified coordination events through the same owner as budget work.
    /// Outstanding budget writes/reads require fencing on relevant interruptions,
    /// even though they are not represented by the older kernel's pending field.
    pub fn step(&mut self, event: Event, elapsed: u64) -> Transition {
        self.budget.elapsed_high_water = self.budget.elapsed_high_water.max(elapsed);
        let busy = self.budget.pending.is_some() || self.budget.reading.is_some();
        if busy && matches!(event, Event::Start(_)) {
            return Transition::default();
        }
        let interruption = match event {
            Event::HostLost | Event::AuthorityLost | Event::ExternalChange => true,
            Event::OwnerDead { transaction, owner } => {
                transaction == self.kernel.transaction && self.kernel.owner == Some(owner)
            }
            Event::ProtocolFenced { transaction, owner } => {
                transaction == self.kernel.transaction && self.kernel.owner == owner
            }
            _ => false,
        };
        if busy && interruption {
            self.budget.invalidate();
            // Retain classified evidence before fencing; never construct an
            // ordinary suspension write while displaced budget work is unsettled.
            match event {
                Event::HostLost => self.kernel.host_wait = true,
                Event::AuthorityLost => self.kernel.authority = Authority::None,
                Event::ExternalChange => self.kernel.visible_only = true,
                Event::OwnerDead { .. } | Event::ProtocolFenced { .. } => {
                    self.kernel.succession = true;
                }
                _ => {}
            }
            return self.kernel.fence();
        }
        let transition = self.kernel.step(event);
        if interruption || !self.ready() {
            self.budget.invalidate();
        }
        transition
    }
}

/// Coordinated entry purpose; caller validates the role/purpose pair separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Normal,
    Recover,
    Restore,
}

/// Parsed and identity-validated record classification, not a wire representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordClass {
    Absent,
    Prepared,
    HidePending,
    Active,
    RestorePending,
    Safe,
    Superseded,
    Invalid,
    Unsupported,
    Legacy,
    WrongIdentity,
}

impl RecordClass {
    fn rejected(self) -> bool {
        matches!(
            self,
            Self::Invalid | Self::Unsupported | Self::Legacy | Self::WrongIdentity
        )
    }
}

/// Adapter-established responsible-owner classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerClass {
    Absent,
    Other(u64),
    Uncertain,
    SameActorRevalidated,
    SameActorUnvalidated,
}

/// An explicit local authority outcome. Epoch zero is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    None,
    NewlyGranted(u64),
    RevalidatedRetained(u64),
}

impl Authority {
    fn epoch(self) -> Option<u64> {
        match self {
            Self::None => None,
            Self::NewlyGranted(e) | Self::RevalidatedRetained(e) => Some(e),
        }
    }
}

/// Trusted coordinated snapshot. Authentication and record validation are external.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    pub record: RecordClass,
    pub owner: OwnerClass,
    pub authority: Authority,
    /// Positive settlement of displaced writes and commands, never a timeout.
    pub settled: bool,
}

/// Only states implemented by this coordination subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Acquire,
    Signal,
    LiveRequest,
    Fence,
    WriteRestorePending,
    ReadyForRecovery,
    CleanupDisarm,
    CleanupRelease,
    Suspended,
    Ambiguous,
}

/// Abstract effect requests; execution must independently validate all bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    AcquireSnapshot,
    SignalOwner,
    RequestOwnerRestore,
    FenceSnapshot,
    WriteRestorePending,
    DisarmGuard,
    ReleaseAuthority,
}

/// One correlated effect. The enclosing prototype supplies the transaction binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    pub id: u64,
    pub kind: EffectKind,
}

/// Matching adapter reply. Done means the exact requested operation was confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Snapshot(Snapshot),
    Done,
    Failed,
    Indeterminate,
}

/// Classified events; owner/succession evidence must already be authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Start(Purpose),
    Restore,
    Hide,
    Rearm,
    HostLost,
    AuthorityLost,
    ExternalChange,
    OwnerDead {
        transaction: u64,
        owner: u64,
    },
    ProtocolFenced {
        transaction: u64,
        owner: Option<u64>,
    },
    Reply {
        id: u64,
        reply: Reply,
    },
}

/// Local coordination result, never proof that icons have been restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    AlreadySafe,
    Pending,
    Failed,
    ReadyForRecovery,
}

/// At most one new effect and one local result per input.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub effect: Option<Effect>,
    pub result: Option<Outcome>,
}

/// Bounded experimental kernel with no I/O or native visibility operations.
///
/// `ReadyForRecovery` is a handoff only: the remaining machine must enforce host
/// waits, durable budgets, fresh observation and command eligibility. No caller
/// may translate it directly into a visibility command. Rearm is not implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryPrototype {
    transaction: u64,
    state: State,
    purpose: Purpose,
    authority: Authority,
    owner: Option<u64>,
    pending: Option<Effect>,
    next_effect: u64,
    acquire_remaining: u32,
    succession: bool,
    acquisition_succession: Option<Option<u64>>,
    write_prohibited: bool,
    terminal_safe: bool,
    disarmed: bool,
    visible_only: bool,
    host_wait: bool,
    restore_only: bool,
    prior_durable_recovery: bool,
}

impl RecoveryPrototype {
    fn budget_ready(&self) -> bool {
        self.state == State::ReadyForRecovery
            && self.pending.is_none()
            && !self.host_wait
            && !self.write_prohibited
            && !self.terminal_safe
            && self.authority.epoch().is_some_and(|epoch| epoch != 0)
    }

    /// Joins a settled recovery handoff with its existing committed consumption.
    /// Derives transaction/authority from coordination; caller supplies only the
    /// coordinated unique attempt and authentic durable counters/elapsed origin.
    /// This consumes the handoff, but the experimental kernel's Copy API is not a
    /// native provenance guarantee. No gate is admitted while host-wait is latched.
    pub fn into_budgeted_reads(
        self,
        attempt_id: u64,
        limits: RecoveryReadLimits,
        counters: RecoveryReadCounters,
        elapsed: u64,
    ) -> Option<BudgetedRecovery> {
        if !self.budget_ready() {
            return None;
        }
        let budget = RecoveryReadBudget::new(
            RecoveryBudgetBinding {
                transaction: self.transaction,
                authority_epoch: self.authority.epoch()?,
                attempt_id,
            },
            limits,
            counters,
            elapsed,
        )?;
        Some(BudgetedRecovery {
            kernel: self,
            budget,
        })
    }

    /// Creates an inert kernel. A zero transaction or exhausted bound cannot acquire.
    pub fn new(transaction: u64, acquire_limit: u32) -> Self {
        Self {
            transaction,
            state: State::Idle,
            purpose: Purpose::Normal,
            authority: Authority::None,
            owner: None,
            pending: None,
            next_effect: 1,
            acquire_remaining: acquire_limit,
            succession: false,
            acquisition_succession: None,
            write_prohibited: false,
            terminal_safe: false,
            disarmed: false,
            visible_only: false,
            host_wait: false,
            restore_only: false,
            prior_durable_recovery: false,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }
    pub fn record_write_prohibited(&self) -> bool {
        self.write_prohibited
    }
    pub fn visible_only(&self) -> bool {
        self.visible_only
    }
    /// Handoff must wait for bounded host recovery before any observation.
    pub fn host_wait_required(&self) -> bool {
        self.host_wait
    }

    fn finish(&mut self, state: State, result: Outcome) -> Transition {
        self.state = state;
        self.pending = None;
        Transition {
            effect: None,
            result: Some(result),
        }
    }

    fn emit(&mut self, state: State, kind: EffectKind) -> Transition {
        let Some(next) = self.next_effect.checked_add(1) else {
            return self.finish(State::Suspended, Outcome::Pending);
        };
        let effect = Effect {
            id: self.next_effect,
            kind,
        };
        self.next_effect = next;
        self.state = state;
        self.pending = Some(effect);
        Transition {
            effect: Some(effect),
            result: None,
        }
    }

    fn acquire(&mut self) -> Transition {
        if self.transaction == 0 || self.acquire_remaining == 0 {
            return self.finish(State::Suspended, Outcome::Pending);
        }
        self.acquire_remaining -= 1;
        self.emit(State::Acquire, EffectKind::AcquireSnapshot)
    }

    fn fence(&mut self) -> Transition {
        self.prior_durable_recovery = false;
        self.restore_only = true;
        self.purpose = Purpose::Restore;
        self.emit(State::Fence, EffectKind::FenceSnapshot)
    }

    fn retain_acquisition_succession(&mut self, owner: Option<u64>) {
        if self.acquisition_succession.is_none() {
            self.acquisition_succession = Some(owner);
        }
    }

    fn cleanup(&mut self) -> Transition {
        if self.authority == Authority::None {
            return self.acquire();
        }
        if !self.disarmed {
            self.emit(State::CleanupDisarm, EffectKind::DisarmGuard)
        } else {
            self.emit(State::CleanupRelease, EffectKind::ReleaseAuthority)
        }
    }

    fn suspension(&mut self) -> Transition {
        if self.write_prohibited {
            return self.finish(State::Ambiguous, Outcome::Pending);
        }
        if self.terminal_safe {
            return self.cleanup();
        }
        if self.authority == Authority::None {
            return self.acquire();
        }
        self.restore_only = true;
        self.purpose = Purpose::Restore;
        self.emit(State::WriteRestorePending, EffectKind::WriteRestorePending)
    }

    fn snapshot(&mut self, value: Snapshot, fenced: bool) -> Transition {
        // A new snapshot replaces prior durability evidence, even if rejected.
        self.prior_durable_recovery = false;
        // Reject identity before every owner-control and mutation-producing branch.
        if value.record.rejected() {
            self.write_prohibited = true;
            return self.finish(State::Ambiguous, Outcome::Pending);
        }
        if !value.settled
            || value.authority.epoch() == Some(0)
            || value.owner == OwnerClass::Other(0)
        {
            return if fenced {
                self.finish(State::Ambiguous, Outcome::Pending)
            } else {
                self.fence()
            };
        }
        if matches!(value.authority, Authority::RevalidatedRetained(epoch) if self.authority.epoch() != Some(epoch))
        {
            return if fenced {
                self.finish(State::Ambiguous, Outcome::Pending)
            } else {
                self.fence()
            };
        }
        if value.owner == OwnerClass::SameActorUnvalidated
            || (value.owner == OwnerClass::SameActorRevalidated
                && !matches!(value.authority, Authority::RevalidatedRetained(_)))
        {
            return if fenced {
                self.finish(State::Ambiguous, Outcome::Pending)
            } else {
                self.fence()
            };
        }
        // Acquisition cannot reconcile succession evidence, even when its
        // owner classification appears to match. Only a successful fence
        // settles displaced work and reconciles this transaction's evidence.
        if self.acquisition_succession.take().is_some() {
            self.succession = true;
        }
        // A fresh compatible coordinated snapshot is the only clearance path.
        self.write_prohibited = false;
        if fenced {
            self.succession = false;
        }
        if self.succession {
            return self.fence();
        }
        // Every coordinated snapshot must positively establish local authority;
        // None never inherits a stale locally remembered epoch (architect review).
        self.authority = value.authority;
        // Accepted Safe closes this transaction even while another responsible
        // owner is mediated. A later snapshot cannot reopen its visibility work.
        if value.record == RecordClass::Safe {
            self.terminal_safe = true;
            self.restore_only = true;
        }
        // Accepted supersession remains visible-only across owner mediation and
        // later regressed phase snapshots; mediation still precedes local work.
        if value.record == RecordClass::Superseded {
            self.visible_only = true;
        }
        match value.owner {
            OwnerClass::Other(owner) => {
                self.owner = Some(owner);
                if self.purpose == Purpose::Restore {
                    return self.emit(State::LiveRequest, EffectKind::RequestOwnerRestore);
                }
                return self.emit(State::Signal, EffectKind::SignalOwner);
            }
            OwnerClass::Uncertain => {
                self.owner = None;
                return self.emit(State::LiveRequest, EffectKind::RequestOwnerRestore);
            }
            OwnerClass::SameActorRevalidated => {
                self.owner = None;
                self.restore_only = true;
                self.purpose = Purpose::Restore;
            }
            OwnerClass::Absent => {
                self.owner = None;
            }
            OwnerClass::SameActorUnvalidated => return self.fence(),
        }
        // A retained Safe transaction still respects fresh owner mediation.
        // Only the locally responsible actor may resume its matching cleanup.
        if self.terminal_safe {
            return self.cleanup();
        }
        if self.authority == Authority::None {
            return self.acquire();
        }
        if value.record == RecordClass::Absent && self.purpose == Purpose::Normal {
            return self.emit(State::CleanupRelease, EffectKind::ReleaseAuthority);
        }
        self.prior_durable_recovery = matches!(
            value.record,
            RecordClass::Prepared
                | RecordClass::HidePending
                | RecordClass::Active
                | RecordClass::RestorePending
                | RecordClass::Superseded
        );
        self.suspension()
    }

    fn interrupt(&mut self) -> Transition {
        self.restore_only = true;
        self.purpose = Purpose::Restore;
        if self.write_prohibited {
            return self.finish(State::Ambiguous, Outcome::Pending);
        }
        if self.terminal_safe {
            if self.pending.is_some() {
                return Transition::default();
            }
            return self.cleanup();
        }
        if matches!(
            self.state,
            State::Acquire | State::Signal | State::LiveRequest | State::Fence
        ) {
            return Transition::default();
        }
        if self.pending.is_some() {
            return self.fence();
        }
        self.suspension()
    }

    /// Advances one classified event. Unlisted pairs and stale replies have no effects.
    pub fn step(&mut self, event: Event) -> Transition {
        match event {
            Event::Hide | Event::Rearm => Transition {
                effect: None,
                result: Some(Outcome::Failed),
            },
            Event::Start(purpose) => {
                if self.pending.is_some() {
                    return Transition::default();
                }
                self.purpose = if self.restore_only {
                    Purpose::Restore
                } else {
                    purpose
                };
                self.acquire()
            }
            Event::Restore => {
                // These states already carry this transaction's accepted recovery.
                // A duplicate must preserve its write correlation or settled handoff;
                // loss/supersession events still take the interruption routes below.
                if matches!(
                    self.state,
                    State::WriteRestorePending | State::ReadyForRecovery
                ) {
                    Transition::default()
                } else if matches!(
                    self.state,
                    State::Idle | State::Suspended | State::Ambiguous
                ) && !self.write_prohibited
                    && !self.terminal_safe
                    && self.pending.is_none()
                {
                    // A stopped recovery retry needs a fresh authority snapshot.
                    // Loss events keep their specialized interrupt routing.
                    self.restore_only = true;
                    self.purpose = Purpose::Restore;
                    self.acquire()
                } else {
                    self.interrupt()
                }
            }
            Event::HostLost => {
                self.host_wait = true;
                self.interrupt()
            }
            Event::AuthorityLost => {
                self.authority = Authority::None;
                self.prior_durable_recovery = false;
                self.restore_only = true;
                self.purpose = Purpose::Restore;
                if self.write_prohibited {
                    self.finish(State::Ambiguous, Outcome::Pending)
                } else if self.state == State::Fence {
                    Transition::default()
                } else {
                    self.fence()
                }
            }
            Event::ExternalChange => {
                self.visible_only = true;
                self.interrupt()
            }
            Event::OwnerDead { transaction, owner } => {
                if transaction != self.transaction {
                    return Transition::default();
                }
                if self.state == State::Acquire
                    && self
                        .pending
                        .is_some_and(|pending| pending.kind == EffectKind::AcquireSnapshot)
                {
                    self.retain_acquisition_succession(Some(owner));
                    return Transition::default();
                }
                if self.owner != Some(owner) {
                    return Transition::default();
                }
                self.succession = true;
                self.interrupt()
            }
            Event::ProtocolFenced { transaction, owner } => {
                if transaction != self.transaction {
                    return Transition::default();
                }
                if self.state == State::Acquire
                    && self
                        .pending
                        .is_some_and(|pending| pending.kind == EffectKind::AcquireSnapshot)
                {
                    self.retain_acquisition_succession(owner);
                    return Transition::default();
                }
                if self.owner != owner {
                    return Transition::default();
                }
                self.succession = true;
                self.interrupt()
            }
            Event::Reply { id, reply } => {
                let Some(pending) = self.pending else {
                    return Transition::default();
                };
                if id != pending.id {
                    return Transition::default();
                }
                self.pending = None;
                match (self.state, reply) {
                    (State::Acquire, Reply::Snapshot(value)) => self.snapshot(value, false),
                    (State::Fence, Reply::Snapshot(value)) => self.snapshot(value, true),
                    (State::Acquire, _) if self.acquisition_succession.is_some() => self.fence(),
                    (State::Acquire | State::Signal | State::LiveRequest, _) if self.succession => {
                        self.fence()
                    }
                    (State::Signal, _) if self.purpose == Purpose::Restore => {
                        self.emit(State::LiveRequest, EffectKind::RequestOwnerRestore)
                    }
                    (State::Signal, Reply::Done) => self.finish(
                        State::Suspended,
                        if self.purpose == Purpose::Normal {
                            Outcome::AlreadySafe
                        } else {
                            Outcome::Pending
                        },
                    ),
                    (State::WriteRestorePending, Reply::Done) => {
                        self.prior_durable_recovery = true;
                        self.finish(State::ReadyForRecovery, Outcome::ReadyForRecovery)
                    }
                    (State::WriteRestorePending, Reply::Failed) if self.prior_durable_recovery => {
                        // Definite failure leaves the earlier valid durable record
                        // intact; downstream eligibility/budgets are still required.
                        self.finish(State::ReadyForRecovery, Outcome::ReadyForRecovery)
                    }
                    (State::WriteRestorePending, Reply::Indeterminate | Reply::Snapshot(_)) => {
                        self.fence()
                    }
                    (State::CleanupDisarm, Reply::Done) => {
                        self.disarmed = true;
                        self.emit(State::CleanupRelease, EffectKind::ReleaseAuthority)
                    }
                    (State::CleanupRelease, Reply::Done) => {
                        self.authority = Authority::None;
                        self.finish(State::Suspended, Outcome::AlreadySafe)
                    }
                    (State::Fence, _) | (State::Acquire, Reply::Indeterminate | Reply::Done) => {
                        self.finish(State::Ambiguous, Outcome::Pending)
                    }
                    (State::CleanupRelease, Reply::Indeterminate | Reply::Snapshot(_)) => {
                        // An uncertain release may already have executed. Retain
                        // terminal Safe and the matching disarm obligation, but
                        // revoke the old epoch before any cleanup retry; the next
                        // attempt must reacquire or fence rather than replaying a
                        // potentially applied release under stale authority.
                        self.authority = Authority::None;
                        self.finish(State::Ambiguous, Outcome::Pending)
                    }
                    (State::Acquire, Reply::Failed) => self.acquire(),
                    _ => self.finish(State::Suspended, Outcome::Pending),
                }
            }
        }
    }
}
