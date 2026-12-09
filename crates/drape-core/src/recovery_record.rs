#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> Id {
        Id::new(value).unwrap()
    }

    fn observation(record: &RecoveryRecordV1, visibility: Visibility) -> ObservationCertificate {
        ObservationCertificate {
            binding: record.binding.clone(),
            host: id("host-incarnation"),
            observer: id("observer-incarnation"),
            sequence: 2,
            visibility,
        }
    }

    fn fixture(phase: Phase) -> RecoveryRecordV1 {
        let mut record = RecoveryRecordV1 {
            schema_version: 1,
            protocol_version: 1,
            record_revision: 1,
            binding: Binding {
                user_scope: id("principal"),
                session_identity: id("session-incarnation"),
                generation: id("generation"),
                transaction_id: id("transaction"),
            },
            authority_epoch: id("epoch"),
            owner_identity: ProcessIdentity {
                principal: id("principal"),
                session: id("session-incarnation"),
                process_incarnation: id("owner-incarnation"),
            },
            guard: None,
            phase,
            restore_only: false,
            suspension_reason: None,
            original_visibility: OriginalVisibility::Visible,
            baseline: None,
            hide_verification: None,
            operation: None,
            safe_verification: None,
            supersession: None,
            retry_policy_id: id("reviewed-policy"),
            recovery_reads_consumed: 3,
            restore_attempts_consumed: 2,
            retry_episode: RetryEpisode {
                id: id("episode"),
                origin: EpisodeOrigin::Initial,
                explicit_sequence: None,
                reads_consumed: 1,
                restore_attempts_consumed: 1,
            },
            last_explicit_restore_sequence: 0,
        };
        let mut baseline = observation(&record, Visibility::Visible);
        baseline.sequence = 1;
        record.baseline = Some(baseline);
        if matches!(phase, Phase::HidePending | Phase::Active) {
            record.guard = Some(Guard {
                identity: record.owner_identity.clone(),
                challenge: id("challenge"),
            });
            record.operation = Some(Operation {
                id: id("hide-operation"),
                authority_epoch: id("epoch"),
                target: Visibility::Hidden,
                host: id("host-incarnation"),
                status: OperationStatus::Authorized,
            });
        }
        if phase == Phase::Active {
            record.operation.as_mut().unwrap().status = OperationStatus::Settled;
            record.hide_verification = Some(HideCertificate {
                observation: observation(&record, Visibility::Hidden),
                operation_id: id("hide-operation"),
                operation_authority_epoch: id("epoch"),
            });
        }
        if matches!(
            phase,
            Phase::RestorePending | Phase::Safe | Phase::Superseded
        ) {
            record.restore_only = true;
            record.suspension_reason = Some(SuspensionReason::Recovery);
        }
        if phase == Phase::Safe {
            record.safe_verification = Some(observation(&record, Visibility::Visible));
        }
        if phase == Phase::Superseded {
            record.suspension_reason = Some(SuspensionReason::ExternalChange);
            record.supersession = Some(SupersessionCertificate {
                binding: record.binding.clone(),
                host: id("host-incarnation"),
                observer: id("observer-incarnation"),
                sequence: 3,
                kind: SupersessionKind::UserVisibilityChange,
            });
        }
        record
    }

    #[test]
    fn prepared_phase_is_valid() {
        let mut record = fixture(Phase::Prepared);
        assert_eq!(validate(&record), Ok(()));
        record.restore_only = true;
        record.suspension_reason = Some(SuspensionReason::ExplicitRearm);
        assert_eq!(validate(&record), Ok(()));
    }

    #[test]
    fn hide_pending_phase_is_valid() {
        assert_eq!(validate(&fixture(Phase::HidePending)), Ok(()));
    }

    #[test]
    fn active_phase_is_valid() {
        assert_eq!(validate(&fixture(Phase::Active)), Ok(()));
    }

    #[test]
    fn restore_pending_phase_is_valid() {
        assert_eq!(validate(&fixture(Phase::RestorePending)), Ok(()));
    }

    #[test]
    fn safe_phase_is_valid() {
        assert_eq!(validate(&fixture(Phase::Safe)), Ok(()));
    }

    #[test]
    fn superseded_phase_is_valid() {
        assert_eq!(validate(&fixture(Phase::Superseded)), Ok(()));
    }

    #[test]
    fn absent_legacy_invalid_unsupported_precedence_is_exact() {
        assert_eq!(classify(RecordCandidate::Absent), Classification::Absent);
        assert_eq!(
            classify(RecordCandidate::Malformed),
            Classification::Invalid(InvalidReason::Malformed)
        );
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: 0,
                protocol_version: 9,
                fields: None
            }),
            Classification::Invalid(InvalidReason::IntegerBounds)
        );
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: 2,
                protocol_version: 1,
                fields: None
            }),
            Classification::Unsupported {
                schema: 2,
                protocol: 1
            }
        );
        let mut invalid = fixture(Phase::Active);
        invalid.guard = None;
        assert!(matches!(
            classify(RecordCandidate::Versioned {
                schema_version: 2,
                protocol_version: 1,
                fields: Some(Box::new(invalid))
            }),
            Classification::Invalid(_)
        ));
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: 2,
                protocol_version: 1,
                fields: Some(Box::new(fixture(Phase::Active)))
            }),
            Classification::Invalid(InvalidReason::Malformed)
        );
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: MAX_RECORD_INTEGER + 1,
                protocol_version: 1,
                fields: None
            }),
            Classification::Invalid(InvalidReason::IntegerBounds)
        );
        for phase in Phase::ALL {
            assert_eq!(
                classify(RecordCandidate::Versioned {
                    schema_version: 1,
                    protocol_version: 1,
                    fields: Some(Box::new(fixture(phase)))
                }),
                Classification::Supported(phase)
            );
        }
        assert!(!record_write_prohibited(&Classification::Absent));
        assert!(!record_write_prohibited(&Classification::Supported(
            Phase::Safe
        )));
        assert!(record_write_prohibited(&Classification::Invalid(
            InvalidReason::Malformed
        )));
        assert!(record_write_prohibited(&Classification::Unsupported {
            schema: 2,
            protocol: 1
        }));
    }

    #[test]
    fn legacy_record_is_write_prohibited_and_requires_manual_restore() {
        let classification = classify(RecordCandidate::LegacyShape);
        assert_eq!(
            classification,
            Classification::Legacy {
                manual_restore_required: true
            }
        );
        assert!(record_write_prohibited(&classification));
    }

    #[test]
    fn incomplete_claimed_v1_is_invalid_not_unsupported() {
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: 1,
                protocol_version: 1,
                fields: None
            }),
            Classification::Invalid(InvalidReason::IncompleteV1)
        );
        assert_eq!(
            classify(RecordCandidate::Versioned {
                schema_version: 1,
                protocol_version: 2,
                fields: None
            }),
            Classification::Unsupported {
                schema: 1,
                protocol: 2
            }
        );
    }

    #[test]
    fn phase_table_rejects_every_mismatched_column() {
        for phase in Phase::ALL {
            for column in 0..8 {
                let mut record = fixture(phase);
                let active = fixture(Phase::Active);
                let superseded = fixture(Phase::Superseded);
                let safe = fixture(Phase::Safe);
                let applicable = match column {
                    0 => {
                        record.restore_only = !record.restore_only;
                        true
                    }
                    1 => {
                        record.suspension_reason = Some(SuspensionReason::Failure);
                        matches!(
                            phase,
                            Phase::Prepared
                                | Phase::HidePending
                                | Phase::Active
                                | Phase::Superseded
                        )
                    }
                    2 => {
                        record.baseline = None;
                        true
                    }
                    3 => {
                        record.guard = if record.guard.is_some() {
                            None
                        } else {
                            active.guard
                        };
                        matches!(phase, Phase::Prepared | Phase::HidePending | Phase::Active)
                    }
                    4 => {
                        match phase {
                            Phase::Prepared => record.operation = active.operation,
                            Phase::HidePending => {
                                record.operation.as_mut().unwrap().target = Visibility::Visible
                            }
                            Phase::Active => {
                                record.operation.as_mut().unwrap().status =
                                    OperationStatus::Authorized
                            }
                            Phase::Safe | Phase::Superseded => {
                                record.operation = fixture(Phase::HidePending).operation
                            }
                            Phase::RestorePending => {}
                        }
                        phase != Phase::RestorePending
                    }
                    5 => {
                        record.hide_verification = if phase == Phase::Active {
                            None
                        } else {
                            active.hide_verification
                        };
                        matches!(phase, Phase::Prepared | Phase::HidePending | Phase::Active)
                    }
                    6 => {
                        record.safe_verification = if phase == Phase::Safe {
                            None
                        } else {
                            safe.safe_verification
                        };
                        true
                    }
                    _ => {
                        record.supersession = if phase == Phase::Superseded {
                            None
                        } else {
                            superseded.supersession
                        };
                        matches!(
                            phase,
                            Phase::Prepared
                                | Phase::HidePending
                                | Phase::Active
                                | Phase::Superseded
                        )
                    }
                };
                if applicable {
                    assert!(validate(&record).is_err(), "{phase:?}, column {column}");
                }
            }
        }
    }

    #[test]
    fn certificate_binding_must_equal_record_binding() {
        for certificate in 0..4 {
            for field in 0..4 {
                let mut record = fixture(Phase::Active);
                record.phase = Phase::Safe;
                record.restore_only = true;
                record.suspension_reason = Some(SuspensionReason::ExternalChange);
                record.safe_verification = fixture(Phase::Safe).safe_verification;
                record.supersession = fixture(Phase::Superseded).supersession;
                let binding = match certificate {
                    0 => &mut record.baseline.as_mut().unwrap().binding,
                    1 => {
                        &mut record
                            .hide_verification
                            .as_mut()
                            .unwrap()
                            .observation
                            .binding
                    }
                    2 => &mut record.safe_verification.as_mut().unwrap().binding,
                    _ => &mut record.supersession.as_mut().unwrap().binding,
                };
                match field {
                    0 => binding.user_scope = id("other"),
                    1 => binding.session_identity = id("other"),
                    2 => binding.generation = id("other"),
                    _ => binding.transaction_id = id("other"),
                }
                assert_eq!(validate(&record), Err(InvalidReason::CertificateBinding));
            }
        }
    }

    #[test]
    fn hide_certificate_requires_visible_baseline() {
        let mut record = fixture(Phase::Active);
        record.phase = Phase::RestorePending;
        record.restore_only = true;
        record.suspension_reason = Some(SuspensionReason::Recovery);
        record.original_visibility = OriginalVisibility::Unknown;
        record.baseline = None;
        assert_eq!(
            validate(&record),
            Err(InvalidReason::HideWithoutVisibleBaseline)
        );
        record.hide_verification = None;
        assert_eq!(validate(&record), Ok(()));
    }

    #[test]
    fn certificates_and_operation_relationships_are_validated() {
        for case in 0..13 {
            let mut record = fixture(Phase::Active);
            match case {
                0 => record.baseline.as_mut().unwrap().visibility = Visibility::Hidden,
                1 => {
                    record
                        .hide_verification
                        .as_mut()
                        .unwrap()
                        .observation
                        .visibility = Visibility::Visible
                }
                2 => record.hide_verification.as_mut().unwrap().operation_id = id("other"),
                3 => {
                    record
                        .hide_verification
                        .as_mut()
                        .unwrap()
                        .operation_authority_epoch = id("other")
                }
                4 => record.hide_verification.as_mut().unwrap().observation.host = id("other"),
                5 => {
                    record
                        .hide_verification
                        .as_mut()
                        .unwrap()
                        .observation
                        .sequence = 1
                }
                6 => record.baseline.as_mut().unwrap().sequence = 0,
                7 => {
                    record
                        .hide_verification
                        .as_mut()
                        .unwrap()
                        .observation
                        .sequence = 0
                }
                8 => {
                    record = fixture(Phase::Safe);
                    record.safe_verification.as_mut().unwrap().visibility = Visibility::Hidden;
                }
                9 => {
                    record = fixture(Phase::Safe);
                    record.safe_verification.as_mut().unwrap().sequence = 0;
                }
                10 => {
                    record = fixture(Phase::Superseded);
                    record.supersession.as_mut().unwrap().sequence = 0;
                }
                _ => record.operation.as_mut().unwrap().target = Visibility::Visible,
            }
            assert!(validate(&record).is_err(), "certificate case {case}");
        }
    }

    #[test]
    fn retry_episode_and_integer_bounds_are_enforced() {
        for case in 0..12 {
            let mut record = fixture(Phase::RestorePending);
            match case {
                0 => record.schema_version = 0,
                1 => record.protocol_version = 0,
                2 => record.record_revision = 0,
                3 => record.retry_episode.explicit_sequence = Some(1),
                4 => record.retry_episode.origin = EpisodeOrigin::Explicit,
                5 => {
                    record.retry_episode.origin = EpisodeOrigin::Explicit;
                    record.retry_episode.explicit_sequence = Some(0);
                }
                6 => record.retry_episode.reads_consumed = 4,
                7 => record.retry_episode.restore_attempts_consumed = 3,
                8 => {
                    record.retry_episode.origin = EpisodeOrigin::Explicit;
                    record.retry_episode.explicit_sequence = Some(1);
                }
                9 => record.recovery_reads_consumed = MAX_RECORD_INTEGER + 1,
                10 => record.restore_attempts_consumed = MAX_RECORD_INTEGER + 1,
                11 => record.last_explicit_restore_sequence = MAX_RECORD_INTEGER + 1,
                _ => {
                    record.baseline = None;
                }
            }
            assert!(validate(&record).is_err(), "integer case {case}");
        }
        let mut record = fixture(Phase::RestorePending);
        record.retry_episode.origin = EpisodeOrigin::Explicit;
        record.retry_episode.explicit_sequence = Some(7);
        record.last_explicit_restore_sequence = 7;
        assert_eq!(validate(&record), Ok(()));
        record.last_explicit_restore_sequence = 8;
        assert!(validate(&record).is_err());
    }

    #[test]
    fn identifiers_have_nonempty_byte_bounds() {
        assert_eq!(Id::new(""), Err(InvalidReason::Identifier));
        assert!(Id::new("x".repeat(MAX_IDENTIFIER_BYTES)).is_ok());
        assert_eq!(
            Id::new("x".repeat(MAX_IDENTIFIER_BYTES + 1)),
            Err(InvalidReason::Identifier)
        );
        assert!(Id::new("é".repeat(MAX_IDENTIFIER_BYTES)).is_err());
    }
}
// Pure structural model and validation for versioned icon recovery records.
// Structural certificates are not authenticated authority; adapters must establish provenance.

/// Provisional until the measured `B_RECORD` budget fixes an encoding limit.
pub const MAX_IDENTIFIER_BYTES: usize = 256;
/// Largest positive JSON-safe integer; adapter bounds remain governed by measured `B_RECORD`.
pub const MAX_RECORD_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Id(String);

impl Id {
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidReason> {
        let value = value.into();
        if value.is_empty() || value.len() > MAX_IDENTIFIER_BYTES {
            return Err(InvalidReason::Identifier);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessIdentity {
    pub principal: Id,
    pub session: Id,
    pub process_incarnation: Id,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    pub user_scope: Id,
    pub session_identity: Id,
    pub generation: Id,
    pub transaction_id: Id,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Guard {
    pub identity: ProcessIdentity,
    pub challenge: Id,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Visibility {
    Visible,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalVisibility {
    Visible,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservationCertificate {
    pub binding: Binding,
    pub host: Id,
    pub observer: Id,
    pub sequence: u64,
    pub visibility: Visibility,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HideCertificate {
    pub observation: ObservationCertificate,
    pub operation_id: Id,
    pub operation_authority_epoch: Id,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SupersessionKind {
    UserVisibilityChange,
    OtherExternalChange,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SupersessionCertificate {
    pub binding: Binding,
    pub host: Id,
    pub observer: Id,
    pub sequence: u64,
    pub kind: SupersessionKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Prepared,
    HidePending,
    Active,
    RestorePending,
    Safe,
    Superseded,
}

impl Phase {
    pub const ALL: [Self; 6] = [
        Self::Prepared,
        Self::HidePending,
        Self::Active,
        Self::RestorePending,
        Self::Safe,
        Self::Superseded,
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SuspensionReason {
    Recovery,
    Requested,
    GuardLost,
    OwnerLost,
    AuthorityLost,
    ExternalChange,
    HostLost,
    Failure,
    ExplicitRearm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationStatus {
    Authorized,
    Settled,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Operation {
    pub id: Id,
    pub authority_epoch: Id,
    pub target: Visibility,
    pub host: Id,
    pub status: OperationStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EpisodeOrigin {
    Initial,
    Explicit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetryEpisode {
    pub id: Id,
    pub origin: EpisodeOrigin,
    pub explicit_sequence: Option<u64>,
    pub reads_consumed: u64,
    pub restore_attempts_consumed: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryRecordV1 {
    pub schema_version: u64,
    pub protocol_version: u64,
    pub record_revision: u64,
    pub binding: Binding,
    pub authority_epoch: Id,
    pub owner_identity: ProcessIdentity,
    pub guard: Option<Guard>,
    pub phase: Phase,
    pub restore_only: bool,
    pub suspension_reason: Option<SuspensionReason>,
    pub original_visibility: OriginalVisibility,
    pub baseline: Option<ObservationCertificate>,
    pub hide_verification: Option<HideCertificate>,
    pub operation: Option<Operation>,
    pub safe_verification: Option<ObservationCertificate>,
    pub supersession: Option<SupersessionCertificate>,
    pub retry_policy_id: Id,
    pub recovery_reads_consumed: u64,
    pub restore_attempts_consumed: u64,
    pub retry_episode: RetryEpisode,
    pub last_explicit_restore_sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordCandidate {
    Absent,
    LegacyShape,
    Malformed,
    Versioned {
        schema_version: u64,
        protocol_version: u64,
        fields: Option<Box<RecoveryRecordV1>>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidReason {
    Malformed,
    IncompleteV1,
    NonPositiveInteger,
    IntegerBounds,
    Identifier,
    CertificateBinding,
    InvalidPhaseFields,
    HideWithoutVisibleBaseline,
    CertificateMismatch,
    RetryEpisode,
    CounterBounds,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Classification {
    Absent,
    Legacy { manual_restore_required: bool },
    Invalid(InvalidReason),
    Unsupported { schema: u64, protocol: u64 },
    Supported(Phase),
}

pub fn classify(candidate: RecordCandidate) -> Classification {
    match candidate {
        RecordCandidate::Absent => Classification::Absent,
        RecordCandidate::LegacyShape => Classification::Legacy {
            manual_restore_required: true,
        },
        RecordCandidate::Malformed => Classification::Invalid(InvalidReason::Malformed),
        RecordCandidate::Versioned {
            schema_version,
            protocol_version,
            fields,
        } => {
            if !valid_integer(schema_version, true) || !valid_integer(protocol_version, true) {
                return Classification::Invalid(InvalidReason::IntegerBounds);
            }
            if let Some(record) = fields.as_ref() {
                if record.schema_version != schema_version
                    || record.protocol_version != protocol_version
                {
                    return Classification::Invalid(InvalidReason::Malformed);
                }
                if validate(record).is_err() {
                    return Classification::Invalid(InvalidReason::Malformed);
                }
            }
            if schema_version != 1 || protocol_version != 1 {
                return Classification::Unsupported {
                    schema: schema_version,
                    protocol: protocol_version,
                };
            }
            let Some(record) = fields else {
                return Classification::Invalid(InvalidReason::IncompleteV1);
            };
            match validate(&record) {
                Ok(()) => Classification::Supported(record.phase),
                Err(reason) => Classification::Invalid(reason),
            }
        }
    }
}

pub fn record_write_prohibited(classification: &Classification) -> bool {
    matches!(
        classification,
        Classification::Legacy { .. }
            | Classification::Invalid(_)
            | Classification::Unsupported { .. }
    )
}

fn valid_integer(value: u64, positive: bool) -> bool {
    value <= MAX_RECORD_INTEGER && (!positive || value > 0)
}
fn valid_id(id: &Id) -> bool {
    !id.0.is_empty() && id.0.len() <= MAX_IDENTIFIER_BYTES
}
fn binding_matches(actual: &Binding, expected: &Binding) -> bool {
    actual == expected
}
fn valid_observation(observation: &ObservationCertificate, binding: &Binding) -> bool {
    binding_matches(&observation.binding, binding) && valid_integer(observation.sequence, true)
}

pub fn validate(record: &RecoveryRecordV1) -> Result<(), InvalidReason> {
    for number in [
        record.schema_version,
        record.protocol_version,
        record.record_revision,
    ] {
        if !valid_integer(number, true) {
            return Err(InvalidReason::NonPositiveInteger);
        }
    }
    for number in [
        record.recovery_reads_consumed,
        record.restore_attempts_consumed,
        record.retry_episode.reads_consumed,
        record.retry_episode.restore_attempts_consumed,
        record.last_explicit_restore_sequence,
    ] {
        if !valid_integer(number, false) {
            return Err(InvalidReason::CounterBounds);
        }
    }
    for id in [
        &record.binding.user_scope,
        &record.binding.session_identity,
        &record.binding.generation,
        &record.binding.transaction_id,
        &record.authority_epoch,
        &record.owner_identity.principal,
        &record.owner_identity.session,
        &record.owner_identity.process_incarnation,
        &record.retry_policy_id,
        &record.retry_episode.id,
    ] {
        if !valid_id(id) {
            return Err(InvalidReason::Identifier);
        }
    }
    match (
        record.retry_episode.origin,
        record.retry_episode.explicit_sequence,
    ) {
        (EpisodeOrigin::Initial, None) => {}
        (EpisodeOrigin::Explicit, Some(sequence))
            if valid_integer(sequence, true)
                && sequence == record.last_explicit_restore_sequence => {}
        _ => return Err(InvalidReason::RetryEpisode),
    }
    if record.retry_episode.reads_consumed > record.recovery_reads_consumed
        || record.retry_episode.restore_attempts_consumed > record.restore_attempts_consumed
    {
        return Err(InvalidReason::CounterBounds);
    }
    if let Some(certificate) = &record.baseline {
        if !valid_observation(certificate, &record.binding) {
            return Err(InvalidReason::CertificateBinding);
        }
        if !valid_id(&certificate.host) || !valid_id(&certificate.observer) {
            return Err(InvalidReason::Identifier);
        }
    }
    if let Some(certificate) = &record.hide_verification {
        if !valid_observation(&certificate.observation, &record.binding) {
            return Err(InvalidReason::CertificateBinding);
        }
        if !valid_id(&certificate.observation.host)
            || !valid_id(&certificate.observation.observer)
            || !valid_id(&certificate.operation_id)
            || !valid_id(&certificate.operation_authority_epoch)
        {
            return Err(InvalidReason::Identifier);
        }
        if record.original_visibility != OriginalVisibility::Visible
            || record.baseline.as_ref().is_none_or(|o| {
                o.visibility != Visibility::Visible
                    || o.sequence >= certificate.observation.sequence
            })
        {
            return Err(InvalidReason::HideWithoutVisibleBaseline);
        }
        let Some(operation) = &record.operation else {
            return Err(InvalidReason::CertificateMismatch);
        };
        if certificate.observation.visibility != Visibility::Hidden
            || certificate.observation.host != operation.host
            || certificate.operation_id != operation.id
            || certificate.operation_authority_epoch != operation.authority_epoch
            || operation.authority_epoch != record.authority_epoch
            || operation.target != Visibility::Hidden
            || operation.status != OperationStatus::Settled
        {
            return Err(InvalidReason::CertificateMismatch);
        }
    } else if record.original_visibility == OriginalVisibility::Unknown
        && record
            .baseline
            .as_ref()
            .is_some_and(|o| o.visibility == Visibility::Visible)
    {
        return Err(InvalidReason::HideWithoutVisibleBaseline);
    }
    if let Some(certificate) = &record.safe_verification {
        if !valid_observation(certificate, &record.binding)
            || certificate.visibility != Visibility::Visible
        {
            return Err(InvalidReason::CertificateBinding);
        }
        if !valid_id(&certificate.host) || !valid_id(&certificate.observer) {
            return Err(InvalidReason::Identifier);
        }
    }
    if let Some(certificate) = &record.supersession {
        if !binding_matches(&certificate.binding, &record.binding) {
            return Err(InvalidReason::CertificateBinding);
        }
        if !valid_integer(certificate.sequence, true) {
            return Err(InvalidReason::CertificateMismatch);
        }
        if !valid_id(&certificate.host) || !valid_id(&certificate.observer) {
            return Err(InvalidReason::Identifier);
        }
    }
    let baseline_matches_original = match (record.original_visibility, record.baseline.as_ref()) {
        (OriginalVisibility::Visible, Some(observation)) => {
            observation.visibility == Visibility::Visible
        }
        (OriginalVisibility::Unknown, None) => true,
        _ => false,
    };
    use Phase::*;
    let valid = match record.phase {
        Prepared => {
            ((record.restore_only
                && record.suspension_reason == Some(SuspensionReason::ExplicitRearm))
                || (!record.restore_only && record.suspension_reason.is_none()))
                && record
                    .baseline
                    .as_ref()
                    .is_some_and(|o| o.visibility == Visibility::Visible)
                && record.original_visibility == OriginalVisibility::Visible
                && record.guard.is_none()
                && record.operation.is_none()
                && record.hide_verification.is_none()
                && record.safe_verification.is_none()
                && record.supersession.is_none()
        }
        HidePending => {
            !record.restore_only
                && record.suspension_reason.is_none()
                && record
                    .baseline
                    .as_ref()
                    .is_some_and(|o| o.visibility == Visibility::Visible)
                && record.original_visibility == OriginalVisibility::Visible
                && record.guard.is_some()
                && record.operation.as_ref().is_some_and(|o| {
                    o.target == Visibility::Hidden && o.status == OperationStatus::Authorized
                })
                && record.hide_verification.is_none()
                && record.safe_verification.is_none()
                && record.supersession.is_none()
        }
        Active => {
            !record.restore_only
                && record.suspension_reason.is_none()
                && record.baseline.is_some()
                && record.original_visibility == OriginalVisibility::Visible
                && record.guard.is_some()
                && record.operation.as_ref().is_some_and(|o| {
                    o.target == Visibility::Hidden && o.status == OperationStatus::Settled
                })
                && record.hide_verification.is_some()
                && record.safe_verification.is_none()
                && record.supersession.is_none()
        }
        RestorePending => {
            record.restore_only
                && record.suspension_reason.is_some()
                && baseline_matches_original
                && record.safe_verification.is_none()
                && record.supersession.as_ref().is_none_or(|_| {
                    record.suspension_reason == Some(SuspensionReason::ExternalChange)
                })
        }
        Safe => {
            record.restore_only
                && record.suspension_reason.is_some()
                && baseline_matches_original
                && matches!(
                    record.operation,
                    None | Some(Operation {
                        status: OperationStatus::Settled,
                        ..
                    })
                )
                && record.safe_verification.is_some()
        }
        Superseded => {
            record.restore_only
                && record.suspension_reason == Some(SuspensionReason::ExternalChange)
                && record.supersession.is_some()
                && record.safe_verification.is_none()
                && baseline_matches_original
                && matches!(
                    record.operation,
                    None | Some(Operation {
                        status: OperationStatus::Settled,
                        ..
                    })
                )
        }
    };
    if !valid {
        return Err(InvalidReason::InvalidPhaseFields);
    }
    if let Some(guard) = &record.guard {
        for id in [
            &guard.identity.principal,
            &guard.identity.session,
            &guard.identity.process_incarnation,
            &guard.challenge,
        ] {
            if !valid_id(id) {
                return Err(InvalidReason::Identifier);
            }
        }
    }
    if let Some(operation) = &record.operation {
        for id in [&operation.id, &operation.authority_epoch, &operation.host] {
            if !valid_id(id) {
                return Err(InvalidReason::Identifier);
            }
        }
    }
    Ok(())
}

// Tests were authored and run before the v1 implementation.
