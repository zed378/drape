//! Bounded JSON encoding for the separate app-owned recovery state, never user config.

use drape_core::recovery_record::*;
use std::collections::BTreeSet;

/// Provisional 64 KiB allocation/input ceiling until `B_RECORD` is measured and reviewed.
pub const MAX_RECORD_BYTES: usize = 64 * 1024;
/// Provisional container-depth ceiling; v1 certificates require fewer than eight levels.
pub const MAX_NESTING_DEPTH: usize = 16;

#[derive(Clone)]
enum Json {
    Null,
    Bool(bool),
    Number(serde_json::Number),
    String(String),
    Object(Vec<(String, Json)>),
    // Arrays occur only in legacy input; their elements are checked and discarded.
    Array,
}

struct Parser<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self
            .bytes
            .get(self.offset)
            .is_some_and(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t'))
        {
            self.offset += 1;
        }
    }

    fn consume(&mut self, byte: u8) -> bool {
        self.space();
        if self.bytes.get(self.offset) == Some(&byte) {
            self.offset += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, ()> {
        self.space();
        let start = self.offset;
        if self.bytes.get(start) != Some(&b'"') {
            return Err(());
        }
        self.offset += 1;
        while let Some(&byte) = self.bytes.get(self.offset) {
            self.offset += 1;
            match byte {
                b'"' => {
                    return serde_json::from_slice(&self.bytes[start..self.offset]).map_err(|_| ());
                }
                b'\\' => {
                    self.offset += 1;
                }
                _ => {}
            }
        }
        Err(())
    }

    fn value(&mut self, depth: usize) -> Result<Json, ()> {
        self.space();
        match self.bytes.get(self.offset).copied().ok_or(())? {
            b'{' => {
                if depth >= MAX_NESTING_DEPTH {
                    return Err(());
                }
                self.offset += 1;
                let mut fields = Vec::new();
                let mut names = BTreeSet::new();
                if self.consume(b'}') {
                    return Ok(Json::Object(fields));
                }
                loop {
                    let name = self.string()?;
                    if !names.insert(name.clone()) || !self.consume(b':') {
                        return Err(());
                    }
                    fields.push((name, self.value(depth + 1)?));
                    if self.consume(b'}') {
                        return Ok(Json::Object(fields));
                    }
                    if !self.consume(b',') {
                        return Err(());
                    }
                }
            }
            b'[' => {
                if depth >= MAX_NESTING_DEPTH {
                    return Err(());
                }
                self.offset += 1;
                if !self.consume(b']') {
                    loop {
                        self.value(depth + 1)?;
                        if self.consume(b']') {
                            break;
                        }
                        if !self.consume(b',') {
                            return Err(());
                        }
                    }
                }
                Ok(Json::Array)
            }
            b'"' => self.string().map(Json::String),
            _ => {
                let start = self.offset;
                while self.bytes.get(self.offset).is_some_and(|b| {
                    !matches!(b, b' ' | b'\n' | b'\r' | b'\t' | b',' | b']' | b'}')
                }) {
                    self.offset += 1;
                }
                let token = &self.bytes[start..self.offset];
                match token {
                    b"null" => Ok(Json::Null),
                    b"true" => Ok(Json::Bool(true)),
                    b"false" => Ok(Json::Bool(false)),
                    _ => serde_json::from_slice(token)
                        .map(Json::Number)
                        .map_err(|_| ()),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum DecodeError {
    Missing,
    Malformed,
}
type Decoded<T> = Result<T, DecodeError>;

trait Wire: Sized {
    fn decode(value: Json) -> Decoded<Self>;
    fn encode(&self) -> Json;
}

impl Wire for u64 {
    fn decode(value: Json) -> Decoded<Self> {
        if let Json::Number(number) = value
            && number.to_string().bytes().all(|b| b.is_ascii_digit())
        {
            return number.as_u64().ok_or(DecodeError::Malformed);
        }
        Err(DecodeError::Malformed)
    }
    fn encode(&self) -> Json {
        Json::Number((*self).into())
    }
}
impl Wire for bool {
    fn decode(value: Json) -> Decoded<Self> {
        if let Json::Bool(value) = value {
            Ok(value)
        } else {
            Err(DecodeError::Malformed)
        }
    }
    fn encode(&self) -> Json {
        Json::Bool(*self)
    }
}
impl Wire for Id {
    fn decode(value: Json) -> Decoded<Self> {
        if let Json::String(value) = value {
            Self::new(value).map_err(|_| DecodeError::Malformed)
        } else {
            Err(DecodeError::Malformed)
        }
    }
    fn encode(&self) -> Json {
        Json::String(self.as_str().to_owned())
    }
}
impl<T: Wire> Wire for Option<T> {
    fn decode(value: Json) -> Decoded<Self> {
        if matches!(value, Json::Null) {
            Ok(None)
        } else {
            T::decode(value).map(Some)
        }
    }
    fn encode(&self) -> Json {
        self.as_ref().map_or(Json::Null, Wire::encode)
    }
}

fn take<T: Wire>(
    fields: &mut Vec<(String, Json)>,
    name: &str,
    failure: &mut Option<DecodeError>,
) -> Option<T> {
    let result = fields
        .iter()
        .position(|(key, _)| key == name)
        .ok_or(DecodeError::Missing)
        .and_then(|index| T::decode(fields.remove(index).1));
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            if failure.is_none() || matches!(error, DecodeError::Malformed) {
                *failure = Some(error);
            }
            None
        }
    }
}

macro_rules! object_wire {
    ($type:ident { $($field:ident : $kind:ty => $name:literal),+ $(,)? }) => {
        impl Wire for $type {
            fn decode(value: Json) -> Decoded<Self> {
                let Json::Object(mut fields) = value else { return Err(DecodeError::Malformed); };
                let mut failure = None;
                $(let $field = take::<$kind>(&mut fields, $name, &mut failure);)+
                if !fields.is_empty() { return Err(DecodeError::Malformed); }
                if let Some(error) = failure { return Err(error); }
                Ok(Self { $($field: $field.ok_or(DecodeError::Missing)?),+ })
            }
            fn encode(&self) -> Json { Json::Object(vec![$(($name.to_owned(), self.$field.encode())),+]) }
        }
    };
}
macro_rules! enum_wire {
    ($type:ident { $($variant:ident),+ $(,)? }) => {
        impl Wire for $type {
            fn decode(value: Json) -> Decoded<Self> {
                let Json::String(value) = value else { return Err(DecodeError::Malformed); };
                match value.as_str() { $(stringify!($variant) => Ok(Self::$variant),)+ _ => Err(DecodeError::Malformed) }
            }
            fn encode(&self) -> Json { Json::String(match self { $(Self::$variant => stringify!($variant)),+ }.to_owned()) }
        }
    };
}
enum_wire!(Visibility { Visible, Hidden });
enum_wire!(OriginalVisibility { Visible, Unknown });
enum_wire!(Phase {
    Prepared,
    HidePending,
    Active,
    RestorePending,
    Safe,
    Superseded
});
enum_wire!(SuspensionReason {
    Recovery,
    Requested,
    GuardLost,
    OwnerLost,
    AuthorityLost,
    ExternalChange,
    HostLost,
    Failure,
    ExplicitRearm
});
enum_wire!(OperationStatus {
    Authorized,
    Settled
});
enum_wire!(EpisodeOrigin { Initial, Explicit });
enum_wire!(SupersessionKind {
    UserVisibilityChange,
    OtherExternalChange
});
object_wire!(Binding { user_scope: Id => "userScope", session_identity: Id => "sessionIdentity", generation: Id => "generation", transaction_id: Id => "transactionId" });
object_wire!(ProcessIdentity { principal: Id => "principal", session: Id => "session", process_incarnation: Id => "processIncarnation" });
object_wire!(Guard { identity: ProcessIdentity => "identity", challenge: Id => "challenge" });
object_wire!(ObservationCertificate { binding: Binding => "binding", host: Id => "host", observer: Id => "observer", sequence: u64 => "sequence", visibility: Visibility => "visibility" });
object_wire!(HideCertificate { observation: ObservationCertificate => "observation", operation_id: Id => "operationId", operation_authority_epoch: Id => "operationAuthorityEpoch" });
object_wire!(SupersessionCertificate { binding: Binding => "binding", host: Id => "host", observer: Id => "observer", sequence: u64 => "sequence", kind: SupersessionKind => "kind" });
object_wire!(Operation { id: Id => "id", authority_epoch: Id => "authorityEpoch", target: Visibility => "target", host: Id => "host", status: OperationStatus => "status" });
object_wire!(RetryEpisode { id: Id => "id", origin: EpisodeOrigin => "origin", explicit_sequence: Option<u64> => "explicitSequence", reads_consumed: u64 => "readsConsumed", restore_attempts_consumed: u64 => "restoreAttemptsConsumed" });
object_wire!(RecoveryRecordV1 {
    schema_version: u64 => "schemaVersion", protocol_version: u64 => "protocolVersion", record_revision: u64 => "recordRevision",
    binding: Binding => "binding", authority_epoch: Id => "authorityEpoch", owner_identity: ProcessIdentity => "ownerIdentity",
    guard: Option<Guard> => "guard", phase: Phase => "phase", restore_only: bool => "restoreOnly",
    suspension_reason: Option<SuspensionReason> => "suspensionReason", original_visibility: OriginalVisibility => "originalVisibility",
    baseline: Option<ObservationCertificate> => "baseline", hide_verification: Option<HideCertificate> => "hideVerification",
    operation: Option<Operation> => "operation", safe_verification: Option<ObservationCertificate> => "safeVerification",
    supersession: Option<SupersessionCertificate> => "supersession", retry_policy_id: Id => "retryPolicyId",
    recovery_reads_consumed: u64 => "recoveryReadsConsumed", restore_attempts_consumed: u64 => "restoreAttemptsConsumed",
    retry_episode: RetryEpisode => "retryEpisode", last_explicit_restore_sequence: u64 => "lastExplicitRestoreSequence",
});

/// Parse untrusted bytes without I/O or authenticating persisted ownership claims.
pub fn parse_record(bytes: Option<&[u8]>) -> RecordCandidate {
    let Some(bytes) = bytes else {
        return RecordCandidate::Absent;
    };
    if bytes.len() > MAX_RECORD_BYTES || std::str::from_utf8(bytes).is_err() {
        return RecordCandidate::Malformed;
    }
    let mut parser = Parser { bytes, offset: 0 };
    let Ok(Json::Object(mut fields)) = parser.value(0) else {
        return RecordCandidate::Malformed;
    };
    parser.space();
    if parser.offset != bytes.len() {
        return RecordCandidate::Malformed;
    }
    let has = |name: &str| fields.iter().any(|(key, _)| key == name);
    if !has("schemaVersion") && !has("protocolVersion") && has("iconsHiddenByDrape") {
        return RecordCandidate::LegacyShape;
    }
    if has("binding") {
        return RecordCandidate::Malformed;
    }
    let version = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, value)| u64::decode(value.clone()).ok())
    };
    let (Some(schema_version), Some(protocol_version)) =
        (version("schemaVersion"), version("protocolVersion"))
    else {
        return RecordCandidate::Malformed;
    };
    // The record's binding is flattened on the wire; certificate bindings remain nested.
    let mut binding = Vec::new();
    for name in [
        "userScope",
        "sessionIdentity",
        "generation",
        "transactionId",
    ] {
        if let Some(index) = fields.iter().position(|(key, _)| key == name) {
            binding.push(fields.remove(index));
        }
    }
    fields.push(("binding".to_owned(), Json::Object(binding)));
    let fields = match RecoveryRecordV1::decode(Json::Object(fields)) {
        Ok(record) if (schema_version, protocol_version) == (1, 1) => Some(Box::new(record)),
        Ok(_) | Err(DecodeError::Missing) => None,
        Err(DecodeError::Malformed) => return RecordCandidate::Malformed,
    };
    RecordCandidate::Versioned {
        schema_version,
        protocol_version,
        fields,
    }
}

fn write_json(value: &Json, bytes: &mut Vec<u8>) {
    match value {
        Json::Null => bytes.extend_from_slice(b"null"),
        Json::Bool(true) => bytes.extend_from_slice(b"true"),
        Json::Bool(false) => bytes.extend_from_slice(b"false"),
        Json::Number(value) => bytes.extend_from_slice(value.to_string().as_bytes()),
        Json::String(value) => {
            bytes.extend(serde_json::to_vec(value).expect("string serialization is infallible"))
        }
        Json::Object(fields) => {
            bytes.push(b'{');
            for (index, (key, value)) in fields.iter().enumerate() {
                if index != 0 {
                    bytes.push(b',');
                }
                write_json(&Json::String(key.clone()), bytes);
                bytes.push(b':');
                write_json(value, bytes);
            }
            bytes.push(b'}');
        }
        Json::Array => bytes.extend_from_slice(b"[]"),
    }
}

/// Encode only the typed v1 structure; callers obtain semantic validation from Core.
pub fn serialize_v1(record: &RecoveryRecordV1) -> Vec<u8> {
    let Json::Object(mut fields) = record.encode() else {
        unreachable!()
    };
    let (_, Json::Object(mut binding)) = fields.remove(3) else {
        unreachable!()
    };
    let transaction = binding.remove(3);
    fields.splice(3..3, binding);
    fields.insert(7, transaction);
    let mut bytes = Vec::new();
    write_json(&Json::Object(fields), &mut bytes);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use drape_core::recovery_record::{self, Classification, Phase, RecordCandidate};

    const V1: &str = r#"{"schemaVersion":1,"protocolVersion":1,"recordRevision":1,"userScope":"user","sessionIdentity":"session","generation":"generation","authorityEpoch":"epoch","transactionId":"transaction","ownerIdentity":{"principal":"user","session":"session","processIncarnation":"owner"},"guard":{"identity":{"principal":"user","session":"session","processIncarnation":"guard"},"challenge":"challenge"},"phase":"Active","restoreOnly":false,"suspensionReason":null,"originalVisibility":"Visible","baseline":{"binding":{"userScope":"user","sessionIdentity":"session","generation":"generation","transactionId":"transaction"},"host":"host","observer":"observer","sequence":1,"visibility":"Visible"},"hideVerification":{"observation":{"binding":{"userScope":"user","sessionIdentity":"session","generation":"generation","transactionId":"transaction"},"host":"host","observer":"observer","sequence":2,"visibility":"Hidden"},"operationId":"operation","operationAuthorityEpoch":"epoch"},"operation":{"id":"operation","authorityEpoch":"epoch","target":"Hidden","host":"host","status":"Settled"},"safeVerification":null,"supersession":null,"retryPolicyId":"policy","recoveryReadsConsumed":3,"restoreAttemptsConsumed":2,"retryEpisode":{"id":"episode","origin":"Initial","explicitSequence":null,"readsConsumed":1,"restoreAttemptsConsumed":1},"lastExplicitRestoreSequence":0}"#;

    fn parse(text: &str) -> RecordCandidate {
        parse_record(Some(text.as_bytes()))
    }

    #[test]
    fn absent_bytes_parse_to_absent() {
        assert_eq!(parse_record(None), RecordCandidate::Absent);
        assert_eq!(parse_record(Some(b"")), RecordCandidate::Malformed);
    }

    #[test]
    fn legacy_shape_is_detected_without_reinterpretation() {
        for bytes in [
            &br#"{"iconsHiddenByDrape":true}"#[..],
            &br#"{"iconsHiddenByDrape":false,"legacyMetadata":[1,{"old":"value"}]}"#[..],
        ] {
            let original = bytes.to_vec();
            let candidate = parse_record(Some(bytes));
            assert_eq!(candidate, RecordCandidate::LegacyShape);
            assert!(recovery_record::record_write_prohibited(
                &recovery_record::classify(candidate)
            ));
            assert_eq!(bytes, original);
        }
        assert_eq!(
            parse(r#"{"schemaVersion":1,"iconsHiddenByDrape":true}"#),
            RecordCandidate::Malformed
        );
    }

    #[test]
    fn oversized_record_is_malformed_before_parsing() {
        assert_eq!(
            parse_record(Some(&vec![b' '; MAX_RECORD_BYTES + 1])),
            RecordCandidate::Malformed
        );
        let mut padded = V1.as_bytes().to_vec();
        padded.resize(MAX_RECORD_BYTES, b' ');
        assert!(matches!(
            parse_record(Some(&padded)),
            RecordCandidate::Versioned {
                fields: Some(_),
                ..
            }
        ));
        padded.push(b' ');
        assert_eq!(parse_record(Some(&padded)), RecordCandidate::Malformed);
    }

    #[test]
    fn duplicate_keys_at_any_depth_are_malformed() {
        for key in [
            "schemaVersion",
            "principal",
            "userScope",
            "host",
            "operationId",
            "readsConsumed",
        ] {
            let needle = format!("\"{key}\":");
            let duplicate = V1.replacen(&needle, &format!("\"{key}\":null,{needle}"), 1);
            assert_eq!(parse(&duplicate), RecordCandidate::Malformed, "{key}");
        }
        assert_eq!(
            parse(r#"{"iconsHiddenByDrape":true,"old":[{"x":1,"x":2}]}"#),
            RecordCandidate::Malformed
        );
        assert_eq!(
            parse(r#"{"schemaVersion":1,"schema\u0056ersion":1,"protocolVersion":1}"#),
            RecordCandidate::Malformed
        );
    }

    #[test]
    fn unknown_and_misspelled_keys_are_malformed() {
        for (old, new) in [
            ("recordRevision", "RecordRevision"),
            ("principal", "Principal"),
            ("operationAuthorityEpoch", "operationEpoch"),
            ("readsConsumed", "readConsumed"),
        ] {
            assert_eq!(parse(&V1.replacen(old, new, 1)), RecordCandidate::Malformed);
        }
        assert_eq!(
            parse(&V1.replacen('{', "{\"unknown\":null,", 1)),
            RecordCandidate::Malformed
        );
        assert_eq!(
            parse(r#"{"schemaVersion":2,"protocolVersion":1,"unexpected":true}"#),
            RecordCandidate::Malformed
        );
    }

    #[test]
    fn v1_round_trips_byte_stable() {
        let RecordCandidate::Versioned {
            fields: Some(record),
            ..
        } = parse(V1)
        else {
            panic!("complete v1 expected");
        };
        assert_eq!(recovery_record::validate(&record), Ok(()));
        assert_eq!(serialize_v1(&record), V1.as_bytes());
        let candidate = parse_record(Some(&serialize_v1(&record)));
        assert_eq!(candidate, parse(V1));
        assert_eq!(
            recovery_record::classify(candidate),
            Classification::Supported(Phase::Active)
        );
        let mut record = *record;
        record.phase = Phase::Safe;
        record.restore_only = true;
        record.suspension_reason = Some(recovery_record::SuspensionReason::ExternalChange);
        record.safe_verification = record.baseline.clone();
        record.supersession = Some(recovery_record::SupersessionCertificate {
            binding: record.binding.clone(),
            host: record.binding.generation.clone(),
            observer: record.binding.generation.clone(),
            sequence: 3,
            kind: recovery_record::SupersessionKind::OtherExternalChange,
        });
        record.retry_episode.origin = recovery_record::EpisodeOrigin::Explicit;
        record.retry_episode.explicit_sequence = Some(1);
        record.last_explicit_restore_sequence = 1;
        assert_eq!(recovery_record::validate(&record), Ok(()));
        assert_eq!(
            parse_record(Some(&serialize_v1(&record))),
            RecordCandidate::Versioned {
                schema_version: 1,
                protocol_version: 1,
                fields: Some(Box::new(record)),
            }
        );
    }

    #[test]
    fn unknown_version_pair_carries_no_fields() {
        for (schema, protocol) in [(2, 1), (1, 2), (99, 99)] {
            assert_eq!(
                parse(&format!(
                    r#"{{"schemaVersion":{schema},"protocolVersion":{protocol}}}"#
                )),
                RecordCandidate::Versioned {
                    schema_version: schema,
                    protocol_version: protocol,
                    fields: None,
                }
            );
        }
    }

    #[test]
    fn incomplete_v1_preserves_versions_but_never_defaults_nullable_fields() {
        for text in [
            r#"{"schemaVersion":1,"protocolVersion":1}"#.to_owned(),
            V1.replace("\"safeVerification\":null,", ""),
        ] {
            assert_eq!(
                parse(&text),
                RecordCandidate::Versioned {
                    schema_version: 1,
                    protocol_version: 1,
                    fields: None
                }
            );
        }
    }

    #[test]
    fn malformed_types_syntax_and_depth_are_rejected() {
        for text in [
            "null",
            "[]",
            "{}",
            "true",
            "{",
            "{}{}",
            r#"{"schemaVersion":1.0,"protocolVersion":1}"#,
            r#"{"schemaVersion":-1,"protocolVersion":1}"#,
            r#"{"schemaVersion":1,"protocolVersion":1,"restoreOnly":0}"#,
            r#"{"schemaVersion":1,"protocolVersion":1,"ownerIdentity":{"principal":false}}"#,
        ] {
            assert_eq!(parse(text), RecordCandidate::Malformed, "{text}");
        }
        assert_eq!(parse_record(Some(&[0xff])), RecordCandidate::Malformed);
        for (old, new) in [
            ("\"Active\"", "\"active\""),
            ("\"sequence\":1", "\"sequence\":1e0"),
            ("\"challenge\":\"challenge\"", "\"challenge\":[]"),
        ] {
            assert_eq!(parse(&V1.replacen(old, new, 1)), RecordCandidate::Malformed);
        }
        let nested = format!(
            r#"{{"iconsHiddenByDrape":true,"old":{}0{}}}"#,
            "[".repeat(MAX_NESTING_DEPTH),
            "]".repeat(MAX_NESTING_DEPTH)
        );
        assert_eq!(parse(&nested), RecordCandidate::Malformed);
    }
}
