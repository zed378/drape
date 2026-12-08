//! Pure outcome policy for the reviewed R1-02 publication protocol.
//!
//! This module performs no I/O and supplies no native evidence or receipts.

/// The only selected replacement uses a NULL native backup argument. Its
/// separately created exclusive backup is verified independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicationKind {
    CreateNew,
    Replace,
    Quarantine,
}

/// No publication/rename has started in either stage. BackupPreparation may
/// already have created or partially written a new exclusively owned backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrepublicationStage {
    BeforeMutation,
    BackupPreparation,
}

/// Preserve native success separately from later observation/durability errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOutcome {
    NotStarted(PrepublicationStage),
    Succeeded,
    Failed(u32),
    CompletionUnknown,
}

/// Independently supplied observation, not evidence manufactured by policy.
/// Contradictory means inconsistent observations across one verification window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    Verified,
    Rejected,
    Unknown,
    Contradictory,
}

/// Both object identity and exact bounded bytes must match. A timestamp, hash
/// alone, pathname or recycled identifier cannot establish this observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactMatch {
    pub identity: Verification,
    pub bytes: Verification,
}

impl ExactMatch {
    fn verified(self) -> bool {
        self.identity == Verification::Verified && self.bytes == Verification::Verified
    }

    fn contradictory(self) -> bool {
        self.identity == Verification::Contradictory || self.bytes == Verification::Contradictory
    }
}

/// Observation at config.json: Previous is its expected preoperation revision;
/// New is the synced temporary's expected object and bytes at this new binding.
/// Absence is definitive missing, never an access failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentObservation {
    Previous(ExactMatch),
    New(ExactMatch),
    Absent,
    Other,
    Unavailable,
    Contradictory,
}

impl CurrentObservation {
    fn contradictory(self) -> bool {
        match self {
            Self::Previous(exact) | Self::New(exact) => exact.contradictory(),
            Self::Contradictory => true,
            _ => false,
        }
    }
}

/// Expected is the original synced temporary at its source name, the exclusive
/// backup of the previous revision, or the previous source at quarantine,
/// according to the NamespaceEvidence field. All bindings are root-confined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryObservation {
    Expected(ExactMatch),
    Absent,
    Other,
    Unavailable,
    Contradictory,
}

impl EntryObservation {
    fn verified(self) -> bool {
        matches!(self, Self::Expected(exact) if exact.verified())
    }

    fn contradictory(self) -> bool {
        match self {
            Self::Expected(exact) => exact.contradictory(),
            Self::Contradictory => true,
            _ => false,
        }
    }
}

/// A future native adapter must establish these independent observations under
/// its reviewed confinement, identity and bounded-byte protocol. Missing or
/// rejected proof cannot be upgraded by an error code. Conflicting samples must
/// be marked Contradictory, even if one sample would otherwise prove an outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamespaceEvidence {
    pub current: CurrentObservation,
    pub temporary: EntryObservation,
    pub backup: EntryObservation,
    pub quarantine: EntryObservation,
    /// All preexisting managed backups/quarantine entries, excluding a newly
    /// created exclusive partial backup, retain their identities and exact bytes.
    pub existing_entries_unchanged: Verification,
    /// The first-create/quarantine destination remains exactly as before the
    /// operation, including a preexisting collision or definitive absence.
    pub destination_unchanged: Verification,
    /// Positive adapter execution provenance: no adapter mutation occurred.
    /// This is valid only for BeforeMutation, not after backup preparation.
    pub no_adapter_mutation: Verification,
}

impl NamespaceEvidence {
    fn contradictory(self) -> bool {
        self.current.contradictory()
            || self.temporary.contradictory()
            || self.backup.contradictory()
            || self.quarantine.contradictory()
            || self.existing_entries_unchanged == Verification::Contradictory
            || self.destination_unchanged == Verification::Contradictory
            || self.no_adapter_mutation == Verification::Contradictory
            || (matches!(self.current, CurrentObservation::New(exact) if exact.verified())
                && (self.temporary.verified()
                    || self.destination_unchanged == Verification::Verified
                    || self.no_adapter_mutation == Verification::Verified))
            || (self.previous_current() && self.quarantine.verified())
            || (self.current == CurrentObservation::Absent
                && self.quarantine.verified()
                && (self.destination_unchanged == Verification::Verified
                    || self.no_adapter_mutation == Verification::Verified))
    }

    fn previous_current(self) -> bool {
        matches!(self.current, CurrentObservation::Previous(exact) if exact.verified())
    }

    fn unchanged(self, kind: PublicationKind) -> bool {
        match kind {
            PublicationKind::CreateNew => {
                self.destination_unchanged == Verification::Verified && self.temporary.verified()
            }
            PublicationKind::Replace => self.previous_current() && self.temporary.verified(),
            PublicationKind::Quarantine => {
                self.previous_current()
                    && self.destination_unchanged == Verification::Verified
                    && (self.quarantine == EntryObservation::Absent
                        || self.quarantine == EntryObservation::Other)
            }
        }
    }

    fn published(self, kind: PublicationKind) -> bool {
        match kind {
            PublicationKind::CreateNew | PublicationKind::Replace => {
                matches!(self.current, CurrentObservation::New(exact) if exact.verified())
                    && self.temporary == EntryObservation::Absent
                    && (kind == PublicationKind::CreateNew || self.backup.verified())
            }
            PublicationKind::Quarantine => {
                self.current == CurrentObservation::Absent && self.quarantine.verified()
            }
        }
    }
}

/// Classification only. Indeterminate requires retention of all evidence and
/// blocks automatic retry, cleanup and pruning until reconciliation. Committed
/// says nothing about storage durability, receipt availability or cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicationDecision {
    Committed,
    NotCommitted,
    Indeterminate,
}

/// Admission policy for one adapter's confined namespace. The adapter must keep
/// one gate across publication, quarantine and all retry/cleanup/pruning paths;
/// constructing a different gate never reconciles an unresolved namespace.
/// This policy retains no native evidence and cannot enforce native access.
#[derive(Debug, Default)]
pub struct PublicationGate {
    reconciliation_required: bool,
}

/// An unresolved operation requires retained evidence and native reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconciliationRequired;

impl PublicationGate {
    /// Only initialize for a namespace independently established safe to mutate.
    /// This constructor is not a startup-recovery or reconciliation operation.
    pub const fn new() -> Self {
        Self {
            reconciliation_required: false,
        }
    }

    /// Blocks automatic mutation while an attempt is unresolved or indeterminate.
    /// False is not permission to prune: durability, token/identity checks and
    /// operation-specific eligibility remain separate adapter requirements.
    pub const fn requires_reconciliation(&self) -> bool {
        self.reconciliation_required
    }

    /// Reserve before any publication call. Unfinished attempts leave admission
    /// blocked, including unwinding or an early return before an outcome arrives.
    pub fn begin(
        &mut self,
        kind: PublicationKind,
    ) -> Result<PublicationAttempt<'_>, ReconciliationRequired> {
        if self.reconciliation_required {
            return Err(ReconciliationRequired);
        }
        self.reconciliation_required = true;
        Ok(PublicationAttempt { gate: self, kind })
    }
}

/// A single nonreplayable attempt. It borrows the gate exclusively, preventing
/// a second admission before settlement. Dropping it never reopens the gate.
#[derive(Debug)]
#[must_use = "an unfinished publication attempt leaves its namespace blocked"]
pub struct PublicationAttempt<'gate> {
    gate: &'gate mut PublicationGate,
    kind: PublicationKind,
}

impl PublicationAttempt<'_> {
    /// Observe the actual result even when cancellation arrived after mutation.
    /// Acknowledged publication stays committed independently of later errors;
    /// reopening admission makes no claim about receipt validity or durability.
    pub fn finish(self, call: CallOutcome, evidence: NamespaceEvidence) -> PublicationDecision {
        let decision = classify(self.kind, call, evidence);
        self.gate.reconciliation_required = decision == PublicationDecision::Indeterminate;
        decision
    }
}

/// Local eligibility only; no state establishes native ownership or durability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporaryState {
    Empty,
    Written,
    Synced,
    Consumed,
    Poisoned,
    Indeterminate,
    Removed,
}

/// A temporary operation was rejected before it could reserve native work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporaryOperationError {
    InvalidState,
    WrongPublicationKind,
    ReconciliationRequired,
}

/// One exclusively created temporary's nonreplayable local lifecycle.
///
/// A future native registry must bind this value to the actual root, writer,
/// object identity and expected bytes, and retain it across every operation.
/// Construct only after exclusive creation. No reset method is exposed on this
/// instance; reconstructing a lifecycle for an existing native object is outside
/// this seam and unsafe. No cleanup permission is provided. The native adapter
/// must validate identities separately.
#[derive(Debug)]
pub struct TemporaryLifecycle {
    state: TemporaryState,
}

impl TemporaryLifecycle {
    /// Record a newly exclusively created empty temporary, never a reused file.
    pub const fn new() -> Self {
        Self {
            state: TemporaryState::Empty,
        }
    }

    /// Inspect eligibility without implying native identity or complete bytes.
    pub const fn state(&self) -> TemporaryState {
        self.state
    }

    /// Reserve the only write. Repeated writes poison otherwise reusable data.
    /// Poisoning before handing off makes abandonment/unwinding fail closed.
    pub fn begin_write(&mut self) -> Result<TemporaryIoAttempt<'_>, TemporaryOperationError> {
        if self.state != TemporaryState::Empty {
            if matches!(self.state, TemporaryState::Written | TemporaryState::Synced) {
                self.state = TemporaryState::Poisoned;
            }
            return Err(TemporaryOperationError::InvalidState);
        }
        self.state = TemporaryState::Poisoned;
        Ok(TemporaryIoAttempt {
            temporary: self,
            success: TemporaryState::Written,
        })
    }

    /// Reserve a flush only after one complete write. Reflush is allowed, but
    /// any failed or abandoned flush invalidates prior successful sync evidence.
    pub fn begin_sync(&mut self) -> Result<TemporaryIoAttempt<'_>, TemporaryOperationError> {
        if !matches!(self.state, TemporaryState::Written | TemporaryState::Synced) {
            return Err(TemporaryOperationError::InvalidState);
        }
        self.state = TemporaryState::Poisoned;
        Ok(TemporaryIoAttempt {
            temporary: self,
            success: TemporaryState::Synced,
        })
    }

    /// Reserve a first-create/replacement before its native publication starts.
    ///
    /// Denied namespace admission leaves the synced temporary unchanged. Once
    /// admitted, eligibility is reserved irreversibly: even a definitive failure
    /// requires a new temporary and explicit disposition of this object's bytes.
    /// Quarantine does not publish a temporary and is refused here.
    pub fn begin_publication<'a>(
        &'a mut self,
        gate: &'a mut PublicationGate,
        kind: PublicationKind,
    ) -> Result<TemporaryPublicationAttempt<'a>, TemporaryOperationError> {
        if kind == PublicationKind::Quarantine {
            return Err(TemporaryOperationError::WrongPublicationKind);
        }
        if self.state != TemporaryState::Synced {
            return Err(TemporaryOperationError::InvalidState);
        }
        let publication = gate
            .begin(kind)
            .map_err(|_| TemporaryOperationError::ReconciliationRequired)?;
        self.state = TemporaryState::Indeterminate;
        Ok(TemporaryPublicationAttempt {
            temporary: self,
            publication,
        })
    }
}

impl Default for TemporaryLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

/// A borrowed write/flush reservation. Abandonment leaves the temporary poisoned.
#[derive(Debug)]
#[must_use = "an unfinished write or sync poisons its temporary"]
pub struct TemporaryIoAttempt<'a> {
    temporary: &'a mut TemporaryLifecycle,
    success: TemporaryState,
}

impl TemporaryIoAttempt<'_> {
    /// Supply true only after the entire write succeeds without cancellation,
    /// zero progress or error, or after the OS acknowledges the requested flush.
    /// Short writes must be fully completed by the native adapter's bounded loop.
    pub fn finish(self, complete: bool) {
        if complete {
            self.temporary.state = self.success;
        }
    }
}

/// Exclusive temporary and namespace reservation; never Clone or Copy.
/// An abandoned attempt leaves both lifecycles stopped pending reconciliation.
#[derive(Debug)]
#[must_use = "an unfinished publication retains both indeterminate states"]
pub struct TemporaryPublicationAttempt<'a> {
    temporary: &'a mut TemporaryLifecycle,
    publication: PublicationAttempt<'a>,
}

impl TemporaryPublicationAttempt<'_> {
    /// Settle the actual publication result, regardless of later cancellation.
    /// Definitive results consume this temporary; uncertainty retains all evidence.
    pub fn finish(self, call: CallOutcome, evidence: NamespaceEvidence) -> PublicationDecision {
        let decision = self.publication.finish(call, evidence);
        self.temporary.state = if decision == PublicationDecision::Indeterminate {
            TemporaryState::Indeterminate
        } else {
            TemporaryState::Consumed
        };
        decision
    }
}

/// Rejection by the bounded temporary registry, before reserving native work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryError {
    InvalidToken,
    WriterActive,
    Capacity,
    WrongBytes,
    ReconciliationRequired,
    Temporary(TemporaryOperationError),
}

/// An opaque acquisition of this registry's single persistence worker.
/// This is not a native coordination handle or cross-process exclusion proof.
#[derive(Debug)]
pub struct RegistryWriter {
    origin: std::rc::Rc<()>,
    generation: u64,
}

/// Opaque reference to one retained temporary entry; never caller-constructed.
#[derive(Debug)]
pub struct RegistryTemporary {
    origin: std::rc::Rc<()>,
    generation: u64,
    index: usize,
}

/// Result supplied by the native adapter after owned-object cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupCompletion {
    Deleted,
    AlreadyAbsent,
    Failed,
    Indeterminate,
}

/// A cleanup reservation retains evidence if its native completion is unknown.
#[derive(Debug)]
#[must_use = "abandoned cleanup retains evidence and blocks the namespace"]
pub struct TemporaryCleanupAttempt<'a> {
    temporary: &'a mut TemporaryLifecycle,
    gate: &'a mut PublicationGate,
    observed_absent: bool,
}

impl TemporaryCleanupAttempt<'_> {
    /// Report only the adapter's observed result. Contradictory completion or
    /// unknown native completion retains the namespace stop and all evidence.
    pub fn finish(self, completion: CleanupCompletion) {
        if completion == CleanupCompletion::Indeterminate
            || (self.observed_absent && completion == CleanupCompletion::Deleted)
        {
            return;
        }
        if matches!(
            completion,
            CleanupCompletion::Deleted | CleanupCompletion::AlreadyAbsent
        ) {
            self.temporary.state = TemporaryState::Removed;
        }
        self.gate.reconciliation_required = false;
    }
}

struct RegisteredTemporary<Object> {
    generation: u64,
    object: Object,
    expected: Vec<u8>,
    lifecycle: TemporaryLifecycle,
}

/// Bounded, synchronous policy registry integrating identity binding with the
/// one-shot lifecycle and a namespace gate that survives writer generations.
///
/// Root/object values are assertions supplied by a future reviewed native
/// adapter, not native evidence established here. Construct only for a root
/// independently established safe; reconstructing a registry never reconciles
/// an old namespace or permits reuse of an existing temporary. Retain this
/// instance throughout the adapter lifetime. Native handles, worker identity,
/// actual complete writes, exact byte revalidation and confinement remain the
/// adapter's responsibility. Cleanup retains a tombstone; no reset or entry
/// eviction is offered.
///
/// Both caps are caller-selected experimental inputs. The byte cap bounds the
/// sum of all retained expected byte strings, including retired generations.
/// Exhaustion requires a fail-closed adapter result, never registry replacement.
pub struct TemporaryRegistry<Root, Object> {
    origin: std::rc::Rc<()>,
    root: Root,
    generation: u64,
    active: Option<u64>,
    entries: Vec<RegisteredTemporary<Object>>,
    retained_bytes: usize,
    entry_limit: std::num::NonZeroUsize,
    byte_limit: std::num::NonZeroUsize,
    gate: PublicationGate,
}

impl<Root: Eq, Object: Eq> TemporaryRegistry<Root, Object> {
    /// Bind a newly established adapter/root namespace. Does not inspect it.
    pub fn new(
        root: Root,
        entry_limit: std::num::NonZeroUsize,
        byte_limit: std::num::NonZeroUsize,
    ) -> Self {
        Self {
            origin: std::rc::Rc::new(()),
            root,
            generation: 0,
            active: None,
            entries: Vec::new(),
            retained_bytes: 0,
            entry_limit,
            byte_limit,
            gate: PublicationGate::new(),
        }
    }

    /// Record a successful native acquisition on the sole persistence worker.
    /// Acquisition does not clear a stopped namespace or revive old entries.
    pub fn acquire_writer(
        &mut self,
        observed_root: &Root,
    ) -> Result<RegistryWriter, RegistryError> {
        if observed_root != &self.root {
            return Err(RegistryError::InvalidToken);
        }
        if self.active.is_some() {
            return Err(RegistryError::WriterActive);
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(RegistryError::Capacity)?;
        self.generation = generation;
        self.active = Some(generation);
        Ok(RegistryWriter {
            origin: self.origin.clone(),
            generation,
        })
    }

    /// Expire local acquisition after native work has settled and resources have
    /// been retained/released safely. This never clears the namespace gate.
    pub fn release_writer(
        &mut self,
        writer: &RegistryWriter,
        observed_root: &Root,
    ) -> Result<(), RegistryError> {
        self.validate_writer(writer, observed_root)?;
        self.active = None;
        Ok(())
    }

    /// Register only after exclusive native creation, before any write. Retains
    /// all old object identities so a later acquisition cannot reuse one.
    /// Limits are checked before copying bytes or growing the entry collection.
    pub fn register(
        &mut self,
        writer: &RegistryWriter,
        observed_root: &Root,
        object: Object,
        expected: &[u8],
    ) -> Result<RegistryTemporary, RegistryError> {
        self.validate_writer(writer, observed_root)?;
        self.check_namespace()?;
        if self.entries.iter().any(|entry| entry.object == object) {
            return Err(RegistryError::InvalidToken);
        }
        let total = self
            .retained_bytes
            .checked_add(expected.len())
            .ok_or(RegistryError::Capacity)?;
        if self.entries.len() >= self.entry_limit.get() || total > self.byte_limit.get() {
            return Err(RegistryError::Capacity);
        }
        let index = self.entries.len();
        self.entries.push(RegisteredTemporary {
            generation: writer.generation,
            object,
            expected: expected.to_vec(),
            lifecycle: TemporaryLifecycle::new(),
        });
        self.retained_bytes = total;
        Ok(RegistryTemporary {
            origin: self.origin.clone(),
            generation: writer.generation,
            index,
        })
    }

    /// Validate provenance and the adapter's observed identities before the sole
    /// write. Conflicting bytes poison otherwise eligible data, never revive it.
    pub fn begin_write(
        &mut self,
        writer: &RegistryWriter,
        temporary: &RegistryTemporary,
        observed_root: &Root,
        observed_object: &Object,
        bytes: &[u8],
    ) -> Result<TemporaryIoAttempt<'_>, RegistryError> {
        let index = self.validate_operation(writer, temporary, observed_root, observed_object)?;
        let entry = &mut self.entries[index];
        if entry.expected != bytes {
            if matches!(
                entry.lifecycle.state,
                TemporaryState::Empty | TemporaryState::Written | TemporaryState::Synced
            ) {
                entry.lifecycle.state = TemporaryState::Poisoned;
            }
            return Err(RegistryError::WrongBytes);
        }
        entry
            .lifecycle
            .begin_write()
            .map_err(RegistryError::Temporary)
    }

    /// Validate the same entry and live generation before reserving its flush.
    pub fn begin_sync(
        &mut self,
        writer: &RegistryWriter,
        temporary: &RegistryTemporary,
        observed_root: &Root,
        observed_object: &Object,
    ) -> Result<TemporaryIoAttempt<'_>, RegistryError> {
        let index = self.validate_operation(writer, temporary, observed_root, observed_object)?;
        self.entries[index]
            .lifecycle
            .begin_sync()
            .map_err(RegistryError::Temporary)
    }

    /// Validate identity and the adapter's complete observed bytes against the
    /// retained expectation before reserving this registry's namespace gate.
    /// A mismatch poisons reusable data without reserving publication. The
    /// adapter must obtain these bytes through its bounded native reread and
    /// revalidate revision/identity immediately before the actual call. These
    /// caller assertions issue no receipt or native authority and do not close
    /// the observation-to-publication race.
    pub fn begin_publication(
        &mut self,
        writer: &RegistryWriter,
        temporary: &RegistryTemporary,
        observed_root: &Root,
        observed_object: &Object,
        observed_bytes: &[u8],
        kind: PublicationKind,
    ) -> Result<TemporaryPublicationAttempt<'_>, RegistryError> {
        let index = self.validate_operation(writer, temporary, observed_root, observed_object)?;
        if kind == PublicationKind::Quarantine {
            return Err(RegistryError::Temporary(
                TemporaryOperationError::WrongPublicationKind,
            ));
        }
        let entry = &mut self.entries[index];
        if entry.expected != observed_bytes {
            if matches!(
                entry.lifecycle.state,
                TemporaryState::Empty | TemporaryState::Written | TemporaryState::Synced
            ) {
                entry.lifecycle.state = TemporaryState::Poisoned;
            }
            return Err(RegistryError::WrongBytes);
        }
        entry
            .lifecycle
            .begin_publication(&mut self.gate, kind)
            .map_err(RegistryError::Temporary)
    }

    /// Reserve the same namespace gate for a separately validated quarantine
    /// rename. The native adapter must validate the current revision, source
    /// identity and root confinement before calling this method; this seam
    /// supplies no temporary bytes or native evidence.
    pub fn begin_quarantine(
        &mut self,
        writer: &RegistryWriter,
        observed_root: &Root,
    ) -> Result<PublicationAttempt<'_>, RegistryError> {
        self.validate_writer(writer, observed_root)?;
        self.check_namespace()?;
        self.gate
            .begin(PublicationKind::Quarantine)
            .map_err(|_| RegistryError::ReconciliationRequired)
    }

    /// Reserve cleanup only for this live writer's owned temporary. Some means
    /// a matching confined object observed through its native handle; None is
    /// the adapter's definitive missing assertion, never inaccessible/unknown.
    /// The adapter must retain that ownership through handle-based deletion.
    /// This policy itself establishes no native identity or deletion authority.
    /// Abandonment/unknown completion stops all namespace mutation. Definite
    /// failure permits cleanup retry, but never publication of these bytes.
    pub fn begin_cleanup(
        &mut self,
        writer: &RegistryWriter,
        temporary: &RegistryTemporary,
        observed_root: &Root,
        observed_object: Option<&Object>,
    ) -> Result<TemporaryCleanupAttempt<'_>, RegistryError> {
        self.validate_writer(writer, observed_root)?;
        let index = self.validate_temporary(temporary)?;
        if temporary.generation != writer.generation
            || observed_object.is_some_and(|object| object != &self.entries[index].object)
        {
            return Err(RegistryError::InvalidToken);
        }
        self.check_namespace()?;
        let lifecycle = &mut self.entries[index].lifecycle;
        if matches!(
            lifecycle.state,
            TemporaryState::Removed | TemporaryState::Indeterminate
        ) {
            return Err(RegistryError::Temporary(
                TemporaryOperationError::InvalidState,
            ));
        }
        lifecycle.state = TemporaryState::Poisoned;
        self.gate.reconciliation_required = true;
        Ok(TemporaryCleanupAttempt {
            temporary: lifecycle,
            gate: &mut self.gate,
            observed_absent: observed_object.is_none(),
        })
    }

    /// Read retained local evidence even after the writer generation expires.
    pub fn temporary_state(
        &self,
        temporary: &RegistryTemporary,
    ) -> Result<TemporaryState, RegistryError> {
        let index = self.validate_temporary(temporary)?;
        Ok(self.entries[index].lifecycle.state())
    }

    /// A stopped namespace blocks automatic write/sync/publication admission,
    /// including after releasing and reacquiring the writer.
    pub const fn requires_reconciliation(&self) -> bool {
        self.gate.requires_reconciliation()
    }

    fn validate_writer(&self, writer: &RegistryWriter, root: &Root) -> Result<(), RegistryError> {
        if !std::rc::Rc::ptr_eq(&self.origin, &writer.origin)
            || root != &self.root
            || self.active != Some(writer.generation)
        {
            return Err(RegistryError::InvalidToken);
        }
        Ok(())
    }

    fn validate_temporary(&self, temporary: &RegistryTemporary) -> Result<usize, RegistryError> {
        if !std::rc::Rc::ptr_eq(&self.origin, &temporary.origin) {
            return Err(RegistryError::InvalidToken);
        }
        let entry = self
            .entries
            .get(temporary.index)
            .ok_or(RegistryError::InvalidToken)?;
        if entry.generation != temporary.generation {
            return Err(RegistryError::InvalidToken);
        }
        Ok(temporary.index)
    }

    fn check_namespace(&self) -> Result<(), RegistryError> {
        if self.gate.requires_reconciliation() {
            Err(RegistryError::ReconciliationRequired)
        } else {
            Ok(())
        }
    }

    fn validate_operation(
        &self,
        writer: &RegistryWriter,
        temporary: &RegistryTemporary,
        root: &Root,
        object: &Object,
    ) -> Result<usize, RegistryError> {
        self.validate_writer(writer, root)?;
        let index = self.validate_temporary(temporary)?;
        if temporary.generation != writer.generation || &self.entries[index].object != object {
            return Err(RegistryError::InvalidToken);
        }
        self.check_namespace()?;
        Ok(index)
    }
}

/// Apply the selected native contract without issuing a native call. A native
/// success is immutable; a missing receipt or postcommit failure is separate.
/// An interrupted publication is not inferred from a later observation. The
/// quarantine contract additionally permits verified settlement of an unknown
/// rename completion, requiring source absence and its exact moved object.
pub fn classify(
    kind: PublicationKind,
    call: CallOutcome,
    evidence: NamespaceEvidence,
) -> PublicationDecision {
    use PublicationDecision::{Committed, Indeterminate, NotCommitted};
    if call == CallOutcome::Succeeded {
        return Committed;
    }
    if evidence.contradictory() || evidence.existing_entries_unchanged != Verification::Verified {
        return Indeterminate;
    }
    match call {
        CallOutcome::NotStarted(PrepublicationStage::BeforeMutation) => {
            let unchanged_binding = match kind {
                PublicationKind::CreateNew => {
                    evidence.destination_unchanged == Verification::Verified
                }
                PublicationKind::Replace => evidence.previous_current(),
                PublicationKind::Quarantine => evidence.unchanged(kind),
            };
            if evidence.no_adapter_mutation == Verification::Verified && unchanged_binding {
                NotCommitted
            } else {
                Indeterminate
            }
        }
        CallOutcome::NotStarted(PrepublicationStage::BackupPreparation) => {
            if kind == PublicationKind::Replace && evidence.previous_current() {
                NotCommitted
            } else {
                Indeterminate
            }
        }
        CallOutcome::Failed(1176 | 1177) if kind == PublicationKind::Replace => Indeterminate,
        CallOutcome::Failed(1175) if kind == PublicationKind::Replace => {
            if evidence.unchanged(kind) {
                NotCommitted
            } else {
                Indeterminate
            }
        }
        CallOutcome::CompletionUnknown if kind != PublicationKind::Quarantine => Indeterminate,
        CallOutcome::Failed(_) | CallOutcome::CompletionUnknown => {
            if evidence.published(kind) {
                Committed
            } else if evidence.unchanged(kind) {
                NotCommitted
            } else {
                Indeterminate
            }
        }
        CallOutcome::Succeeded => Committed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> TemporaryRegistry<u64, u64> {
        TemporaryRegistry::new(7, 4.try_into().unwrap(), 32.try_into().unwrap())
    }

    #[test]
    fn temporary_registry_cleanup_preserves_namespace_and_owned_identity() {
        for absent in [false, true] {
            let mut registry = registry();
            let writer = registry.acquire_writer(&7).unwrap();
            let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
            assert_eq!(
                registry
                    .begin_cleanup(&writer, &temporary, &7, Some(&12))
                    .err(),
                Some(RegistryError::InvalidToken)
            );
            assert!(!registry.requires_reconciliation());
            registry
                .begin_cleanup(
                    &writer,
                    &temporary,
                    &7,
                    if absent { None } else { Some(&11) },
                )
                .unwrap()
                .finish(if absent {
                    CleanupCompletion::AlreadyAbsent
                } else {
                    CleanupCompletion::Deleted
                });
            assert!(!registry.requires_reconciliation());
            assert!(
                registry
                    .begin_write(&writer, &temporary, &7, &11, b"new")
                    .is_err()
            );
            assert!(
                registry
                    .begin_cleanup(&writer, &temporary, &7, None)
                    .is_err()
            );
            assert_eq!(
                registry.register(&writer, &7, 11, b"new").err(),
                Some(RegistryError::InvalidToken)
            );
        }
    }

    #[test]
    fn temporary_registry_cleanup_uncertainty_blocks_quarantine_and_new_writers() {
        for abandon in [false, true] {
            let mut registry = registry();
            let writer = registry.acquire_writer(&7).unwrap();
            let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
            let cleanup = registry
                .begin_cleanup(&writer, &temporary, &7, Some(&11))
                .unwrap();
            if abandon {
                let _abandoned = cleanup;
            } else {
                cleanup.finish(CleanupCompletion::Indeterminate);
            }
            assert!(registry.requires_reconciliation());
            assert_eq!(
                registry.begin_quarantine(&writer, &7).err(),
                Some(RegistryError::ReconciliationRequired)
            );
            assert_eq!(
                registry.begin_cleanup(&writer, &temporary, &7, None).err(),
                Some(RegistryError::ReconciliationRequired)
            );
            registry.release_writer(&writer, &7).unwrap();
            let next = registry.acquire_writer(&7).unwrap();
            assert_eq!(
                registry.register(&next, &7, 12, b"new").err(),
                Some(RegistryError::ReconciliationRequired)
            );
        }
    }

    #[test]
    fn temporary_registry_cleanup_failure_never_revives_publication() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        registry
            .begin_cleanup(&writer, &temporary, &7, Some(&11))
            .unwrap()
            .finish(CleanupCompletion::Failed);
        assert!(!registry.requires_reconciliation());
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Poisoned
        );
        assert!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"new",
                    PublicationKind::CreateNew
                )
                .is_err()
        );
        registry
            .begin_cleanup(&writer, &temporary, &7, Some(&11))
            .unwrap()
            .finish(CleanupCompletion::Deleted);
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Removed
        );
    }

    #[test]
    fn temporary_registry_cleanup_rejects_stale_authority_and_contradictory_completion() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        assert_eq!(
            registry.begin_cleanup(&writer, &temporary, &8, None).err(),
            Some(RegistryError::InvalidToken)
        );
        registry.release_writer(&writer, &7).unwrap();
        let next = registry.acquire_writer(&7).unwrap();
        assert_eq!(
            registry.begin_cleanup(&writer, &temporary, &7, None).err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            registry.begin_cleanup(&next, &temporary, &7, None).err(),
            Some(RegistryError::InvalidToken)
        );
        let fresh = registry.register(&next, &7, 12, b"new").unwrap();
        registry
            .begin_cleanup(&next, &fresh, &7, None)
            .unwrap()
            .finish(CleanupCompletion::Deleted);
        assert!(registry.requires_reconciliation());
        assert_eq!(
            registry.begin_cleanup(&next, &fresh, &7, None).err(),
            Some(RegistryError::ReconciliationRequired)
        );
    }

    #[test]
    fn temporary_registry_quarantine_uncertainty_blocks_all_temporary_mutation() {
        for abandon in [false, true] {
            let mut registry = registry();
            let writer = registry.acquire_writer(&7).unwrap();
            let owned = registry.register(&writer, &7, 10, b"owned").unwrap();
            let attempt = registry.begin_quarantine(&writer, &7).unwrap();
            if abandon {
                let _abandoned = attempt;
            } else {
                assert_eq!(
                    attempt.finish(CallOutcome::Failed(5), unknown()),
                    PublicationDecision::Indeterminate
                );
            }
            assert!(registry.requires_reconciliation());
            assert_eq!(
                registry.begin_cleanup(&writer, &owned, &7, Some(&10)).err(),
                Some(RegistryError::ReconciliationRequired)
            );
            assert_eq!(
                registry.begin_quarantine(&writer, &7).err(),
                Some(RegistryError::ReconciliationRequired)
            );
            let temporary = registry.register(&writer, &7, 11, b"new").err();
            assert_eq!(temporary, Some(RegistryError::ReconciliationRequired));
            registry.release_writer(&writer, &7).unwrap();
            let next = registry.acquire_writer(&7).unwrap();
            assert_eq!(
                registry.begin_quarantine(&next, &7).err(),
                Some(RegistryError::ReconciliationRequired)
            );
        }
    }

    #[test]
    fn temporary_registry_unresolved_save_blocks_quarantine() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            for abandon in [false, true] {
                let mut registry = registry();
                let writer = registry.acquire_writer(&7).unwrap();
                let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
                registry
                    .begin_write(&writer, &temporary, &7, &11, b"new")
                    .unwrap()
                    .finish(true);
                registry
                    .begin_sync(&writer, &temporary, &7, &11)
                    .unwrap()
                    .finish(true);
                let attempt = registry
                    .begin_publication(&writer, &temporary, &7, &11, b"new", kind)
                    .unwrap();
                if abandon {
                    let _abandoned = attempt;
                } else {
                    assert_eq!(
                        attempt.finish(CallOutcome::CompletionUnknown, unknown()),
                        PublicationDecision::Indeterminate
                    );
                }
                assert_eq!(
                    registry.begin_quarantine(&writer, &7).err(),
                    Some(RegistryError::ReconciliationRequired)
                );
                assert_eq!(
                    registry
                        .begin_cleanup(&writer, &temporary, &7, Some(&11))
                        .err(),
                    Some(RegistryError::ReconciliationRequired)
                );
                registry.release_writer(&writer, &7).unwrap();
                let next = registry.acquire_writer(&7).unwrap();
                assert_eq!(
                    registry.begin_quarantine(&next, &7).err(),
                    Some(RegistryError::ReconciliationRequired)
                );
            }
        }
    }

    #[test]
    fn temporary_registry_quarantine_validates_writer_before_namespace() {
        let mut first = registry();
        let mut foreign = registry();
        let writer = first.acquire_writer(&7).unwrap();
        let foreign_writer = foreign.acquire_writer(&7).unwrap();
        assert_eq!(
            first.begin_quarantine(&foreign_writer, &7).err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first.begin_quarantine(&writer, &8).err(),
            Some(RegistryError::InvalidToken)
        );
        assert!(!first.requires_reconciliation());
        first.release_writer(&writer, &7).unwrap();
        assert_eq!(
            first.begin_quarantine(&writer, &7).err(),
            Some(RegistryError::InvalidToken)
        );
        let next = first.acquire_writer(&7).unwrap();
        assert_eq!(
            first.begin_quarantine(&writer, &7).err(),
            Some(RegistryError::InvalidToken)
        );
        assert!(!first.requires_reconciliation());
        {
            let _unsettled = first.begin_quarantine(&next, &7).unwrap();
        }
        assert!(first.requires_reconciliation());
        assert_eq!(
            first.begin_quarantine(&foreign_writer, &7).err(),
            Some(RegistryError::InvalidToken)
        );
    }

    #[test]
    fn temporary_registry_quarantine_definitive_results_reopen_shared_admission() {
        for committed in [false, true] {
            let mut registry = registry();
            let writer = registry.acquire_writer(&7).unwrap();
            let attempt = registry.begin_quarantine(&writer, &7).unwrap();
            let decision = if committed {
                attempt.finish(
                    CallOutcome::CompletionUnknown,
                    published(PublicationKind::Quarantine),
                )
            } else {
                let mut evidence = unchanged();
                evidence.quarantine = EntryObservation::Absent;
                attempt.finish(CallOutcome::Failed(183), evidence)
            };
            assert_eq!(
                decision,
                if committed {
                    PublicationDecision::Committed
                } else {
                    PublicationDecision::NotCommitted
                }
            );
            assert!(!registry.requires_reconciliation());
            let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
            registry
                .begin_write(&writer, &temporary, &7, &11, b"new")
                .unwrap()
                .finish(true);
            registry
                .begin_sync(&writer, &temporary, &7, &11)
                .unwrap()
                .finish(true);
            assert_eq!(
                registry
                    .begin_publication(
                        &writer,
                        &temporary,
                        &7,
                        &11,
                        b"new",
                        PublicationKind::CreateNew,
                    )
                    .unwrap()
                    .finish(CallOutcome::Succeeded, unknown()),
                PublicationDecision::Committed
            );
            assert!(!registry.requires_reconciliation());
        }
    }

    #[test]
    fn temporary_registry_binds_write_sync_and_publication() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        assert!(registry.begin_sync(&writer, &temporary, &7, &11).is_err());
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        assert_eq!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"new",
                    PublicationKind::CreateNew
                )
                .unwrap()
                .finish(CallOutcome::Succeeded, unknown()),
            PublicationDecision::Committed
        );
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Consumed
        );
        assert!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"new",
                    PublicationKind::CreateNew
                )
                .is_err()
        );
    }

    #[test]
    fn temporary_registry_rejects_foreign_root_object_and_stale_writer() {
        let mut first = registry();
        let mut second = registry();
        let writer = first.acquire_writer(&7).unwrap();
        let foreign_writer = second.acquire_writer(&7).unwrap();
        let temporary = first.register(&writer, &7, 11, b"new").unwrap();
        let foreign_temp = second.register(&foreign_writer, &7, 11, b"new").unwrap();
        assert_eq!(
            first
                .begin_write(&foreign_writer, &temporary, &7, &11, b"new")
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first
                .begin_write(&writer, &foreign_temp, &7, &11, b"new")
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first
                .begin_write(&writer, &temporary, &8, &11, b"new")
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first
                .begin_write(&writer, &temporary, &7, &12, b"new")
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first.temporary_state(&temporary).unwrap(),
            TemporaryState::Empty
        );
        first.release_writer(&writer, &7).unwrap();
        let next = first.acquire_writer(&7).unwrap();
        assert_eq!(
            first
                .begin_write(&writer, &temporary, &7, &11, b"new")
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first.begin_write(&next, &temporary, &7, &11, b"new").err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            first.register(&next, &7, 11, b"new").err(),
            Some(RegistryError::InvalidToken)
        );
    }

    #[test]
    fn temporary_registry_checks_bounds_before_retaining_entries() {
        let mut registry = TemporaryRegistry::new(7, 2.try_into().unwrap(), 4.try_into().unwrap());
        let writer = registry.acquire_writer(&7).unwrap();
        assert_eq!(
            registry.register(&writer, &7, 11, b"large").err(),
            Some(RegistryError::Capacity)
        );
        registry.register(&writer, &7, 11, b"123").unwrap();
        assert_eq!(
            registry.register(&writer, &7, 12, b"12").err(),
            Some(RegistryError::Capacity)
        );
        registry.register(&writer, &7, 12, b"1").unwrap();
        assert_eq!(
            registry.register(&writer, &7, 13, b"").err(),
            Some(RegistryError::Capacity)
        );
        registry.generation = u64::MAX;
        registry.active = None;
        assert_eq!(
            registry.acquire_writer(&7).err(),
            Some(RegistryError::Capacity)
        );
    }

    #[test]
    fn temporary_registry_wrong_bytes_poison_and_abandoned_io_never_publishes() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        assert_eq!(
            registry
                .begin_write(&writer, &temporary, &7, &11, b"bad")
                .err(),
            Some(RegistryError::WrongBytes)
        );
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Poisoned
        );
        let other = registry.register(&writer, &7, 12, b"new").unwrap();
        {
            let _abandoned = registry
                .begin_write(&writer, &other, &7, &12, b"new")
                .unwrap();
        }
        assert!(registry.begin_sync(&writer, &other, &7, &12).is_err());
        let third = registry.register(&writer, &7, 13, b"new").unwrap();
        registry
            .begin_write(&writer, &third, &7, &13, b"new")
            .unwrap()
            .finish(true);
        {
            let _abandoned = registry.begin_sync(&writer, &third, &7, &13).unwrap();
        }
        assert!(
            registry
                .begin_publication(&writer, &third, &7, &13, b"new", PublicationKind::CreateNew)
                .is_err()
        );
    }

    #[test]
    fn temporary_registry_unresolved_namespace_survives_writer_generation() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        {
            let _abandoned = registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"new",
                    PublicationKind::CreateNew,
                )
                .unwrap();
        }
        registry.release_writer(&writer, &7).unwrap();
        let next = registry.acquire_writer(&7).unwrap();
        assert_eq!(
            registry.register(&next, &7, 12, b"new").err(),
            Some(RegistryError::ReconciliationRequired)
        );
        assert!(registry.requires_reconciliation());
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Indeterminate
        );
    }

    #[test]
    fn temporary_registry_checks_all_operations_before_lifecycle_mutation() {
        let mut registry = registry();
        assert!(registry.acquire_writer(&8).is_err());
        let writer = registry.acquire_writer(&7).unwrap();
        assert_eq!(
            registry.acquire_writer(&7).err(),
            Some(RegistryError::WriterActive)
        );
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        assert!(registry.begin_sync(&writer, &temporary, &7, &12).is_err());
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        assert!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &8,
                    &11,
                    b"new",
                    PublicationKind::CreateNew
                )
                .is_err()
        );
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Synced
        );
        assert!(registry.release_writer(&writer, &8).is_err());
        assert_eq!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"new",
                    PublicationKind::Replace
                )
                .unwrap()
                .finish(CallOutcome::CompletionUnknown, unknown()),
            PublicationDecision::Indeterminate
        );
        assert!(registry.requires_reconciliation());
    }

    #[test]
    fn temporary_registry_publication_revalidates_exact_bytes_without_reserving_namespace() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            for observed in [&b"bad"[..], &b"ne"[..], &b"new!"[..]] {
                let mut registry = registry();
                let writer = registry.acquire_writer(&7).unwrap();
                let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
                registry
                    .begin_write(&writer, &temporary, &7, &11, b"new")
                    .unwrap()
                    .finish(true);
                registry
                    .begin_sync(&writer, &temporary, &7, &11)
                    .unwrap()
                    .finish(true);
                assert_eq!(
                    registry
                        .begin_publication(&writer, &temporary, &7, &11, observed, kind)
                        .err(),
                    Some(RegistryError::WrongBytes)
                );
                assert_eq!(
                    registry.temporary_state(&temporary).unwrap(),
                    TemporaryState::Poisoned
                );
                assert!(!registry.requires_reconciliation());
                assert!(
                    registry
                        .begin_publication(&writer, &temporary, &7, &11, b"new", kind)
                        .is_err()
                );
                // A rejected byte observation must not stop an unrelated owned temporary.
                let other = registry.register(&writer, &7, 12, b"new").unwrap();
                registry
                    .begin_write(&writer, &other, &7, &12, b"new")
                    .unwrap()
                    .finish(true);
                registry
                    .begin_sync(&writer, &other, &7, &12)
                    .unwrap()
                    .finish(true);
                assert_eq!(
                    registry
                        .begin_publication(&writer, &other, &7, &12, b"new", kind)
                        .unwrap()
                        .finish(CallOutcome::Succeeded, unknown()),
                    PublicationDecision::Committed
                );
            }
        }
    }

    #[test]
    fn temporary_registry_publication_validates_authority_before_bytes() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        for (root, object) in [(8, 11), (7, 12)] {
            assert_eq!(
                registry
                    .begin_publication(
                        &writer,
                        &temporary,
                        &root,
                        &object,
                        b"bad",
                        PublicationKind::Replace
                    )
                    .err(),
                Some(RegistryError::InvalidToken)
            );
            assert_eq!(
                registry.temporary_state(&temporary).unwrap(),
                TemporaryState::Synced
            );
        }
        registry.release_writer(&writer, &7).unwrap();
        assert_eq!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"bad",
                    PublicationKind::Replace
                )
                .err(),
            Some(RegistryError::InvalidToken)
        );
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Synced
        );
        assert!(!registry.requires_reconciliation());
    }

    #[test]
    fn temporary_registry_publication_byte_mismatch_preserves_terminal_evidence() {
        let mut registry = registry();
        let writer = registry.acquire_writer(&7).unwrap();
        let temporary = registry.register(&writer, &7, 11, b"new").unwrap();
        registry
            .begin_write(&writer, &temporary, &7, &11, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &temporary, &7, &11)
            .unwrap()
            .finish(true);
        registry
            .begin_publication(
                &writer,
                &temporary,
                &7,
                &11,
                b"new",
                PublicationKind::CreateNew,
            )
            .unwrap()
            .finish(CallOutcome::Succeeded, unknown());
        assert!(
            registry
                .begin_publication(
                    &writer,
                    &temporary,
                    &7,
                    &11,
                    b"bad",
                    PublicationKind::Replace
                )
                .is_err()
        );
        assert_eq!(
            registry.temporary_state(&temporary).unwrap(),
            TemporaryState::Consumed
        );
        let other = registry.register(&writer, &7, 12, b"new").unwrap();
        registry
            .begin_write(&writer, &other, &7, &12, b"new")
            .unwrap()
            .finish(true);
        registry
            .begin_sync(&writer, &other, &7, &12)
            .unwrap()
            .finish(true);
        {
            let _abandoned = registry
                .begin_publication(&writer, &other, &7, &12, b"new", PublicationKind::Replace)
                .unwrap();
        }
        assert_eq!(
            registry
                .begin_publication(&writer, &other, &7, &12, b"bad", PublicationKind::Replace)
                .err(),
            Some(RegistryError::ReconciliationRequired)
        );
        assert_eq!(
            registry.temporary_state(&other).unwrap(),
            TemporaryState::Indeterminate
        );
        assert!(registry.requires_reconciliation());
    }

    const EXACT: ExactMatch = ExactMatch {
        identity: Verification::Verified,
        bytes: Verification::Verified,
    };

    fn unknown() -> NamespaceEvidence {
        NamespaceEvidence {
            current: CurrentObservation::Unavailable,
            temporary: EntryObservation::Unavailable,
            backup: EntryObservation::Unavailable,
            quarantine: EntryObservation::Unavailable,
            existing_entries_unchanged: Verification::Unknown,
            destination_unchanged: Verification::Unknown,
            no_adapter_mutation: Verification::Unknown,
        }
    }

    fn unchanged() -> NamespaceEvidence {
        NamespaceEvidence {
            current: CurrentObservation::Previous(EXACT),
            temporary: EntryObservation::Expected(EXACT),
            existing_entries_unchanged: Verification::Verified,
            destination_unchanged: Verification::Verified,
            ..unknown()
        }
    }

    fn published(kind: PublicationKind) -> NamespaceEvidence {
        NamespaceEvidence {
            current: if kind == PublicationKind::Quarantine {
                CurrentObservation::Absent
            } else {
                CurrentObservation::New(EXACT)
            },
            temporary: EntryObservation::Absent,
            backup: EntryObservation::Expected(EXACT),
            quarantine: EntryObservation::Expected(EXACT),
            existing_entries_unchanged: Verification::Verified,
            ..unknown()
        }
    }

    #[test]
    fn native_success_cannot_be_reversed_by_later_observation_failure() {
        for kind in kinds() {
            let mut evidence = unknown();
            evidence.current = CurrentObservation::Contradictory;
            assert_eq!(
                classify(kind, CallOutcome::Succeeded, evidence),
                PublicationDecision::Committed
            );
        }
    }

    #[test]
    fn error_code_without_namespace_proof_is_always_indeterminate() {
        for kind in kinds() {
            for code in [5, 32, 80, 183, 1175, 1176, 1177, u32::MAX] {
                assert_eq!(
                    classify(kind, CallOutcome::Failed(code), unknown()),
                    PublicationDecision::Indeterminate
                );
            }
        }
    }

    #[test]
    fn replace_1175_requires_original_names_identity_bytes_and_preserved_entries() {
        let kind = PublicationKind::Replace;
        assert_eq!(
            classify(kind, CallOutcome::Failed(1175), unchanged()),
            PublicationDecision::NotCommitted
        );
        assert_eq!(
            classify(kind, CallOutcome::Failed(1175), published(kind)),
            PublicationDecision::Indeterminate
        );
        let mut e = unchanged();
        e.temporary = EntryObservation::Absent;
        assert_eq!(
            classify(kind, CallOutcome::Failed(1175), e),
            PublicationDecision::Indeterminate
        );
        for proof in [
            Verification::Rejected,
            Verification::Unknown,
            Verification::Contradictory,
        ] {
            let mut e = unchanged();
            e.existing_entries_unchanged = proof;
            assert_eq!(
                classify(kind, CallOutcome::Failed(1175), e),
                PublicationDecision::Indeterminate
            );
        }
    }

    #[test]
    fn null_backup_1176_and_1177_never_claim_unchanged_or_committed() {
        for code in [1176, 1177] {
            for e in [unknown(), unchanged(), published(PublicationKind::Replace)] {
                assert_eq!(
                    classify(PublicationKind::Replace, CallOutcome::Failed(code), e),
                    PublicationDecision::Indeterminate
                );
            }
        }
    }

    #[test]
    fn generic_publication_failure_can_only_be_resolved_by_complete_evidence() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            assert_eq!(
                classify(kind, CallOutcome::Failed(5), published(kind)),
                PublicationDecision::Committed
            );
            assert_eq!(
                classify(kind, CallOutcome::Failed(5), unchanged()),
                PublicationDecision::NotCommitted
            );
            let mut e = published(kind);
            e.temporary = EntryObservation::Expected(EXACT);
            assert_eq!(
                classify(kind, CallOutcome::Failed(5), e),
                PublicationDecision::Indeterminate
            );
        }
    }

    #[test]
    fn replacement_inferred_success_requires_verified_exclusive_previous_backup() {
        for entry in [
            EntryObservation::Absent,
            EntryObservation::Other,
            EntryObservation::Unavailable,
        ] {
            let mut e = published(PublicationKind::Replace);
            e.backup = entry;
            assert_eq!(
                classify(PublicationKind::Replace, CallOutcome::Failed(5), e),
                PublicationDecision::Indeterminate
            );
        }
    }

    #[test]
    fn exact_bytes_and_identity_are_separate_required_observations() {
        for proof in [
            Verification::Rejected,
            Verification::Unknown,
            Verification::Contradictory,
        ] {
            for identity_missing in [true, false] {
                let exact = ExactMatch {
                    identity: if identity_missing {
                        proof
                    } else {
                        Verification::Verified
                    },
                    bytes: if identity_missing {
                        Verification::Verified
                    } else {
                        proof
                    },
                };
                let mut e = published(PublicationKind::Replace);
                e.current = CurrentObservation::New(exact);
                assert_eq!(
                    classify(PublicationKind::Replace, CallOutcome::Failed(5), e),
                    PublicationDecision::Indeterminate
                );
                e = unchanged();
                e.current = CurrentObservation::Previous(exact);
                assert_eq!(
                    classify(PublicationKind::Replace, CallOutcome::Failed(1175), e),
                    PublicationDecision::Indeterminate
                );
            }
        }
    }

    #[test]
    fn before_mutation_requires_operation_specific_unchanged_bindings() {
        let call = CallOutcome::NotStarted(PrepublicationStage::BeforeMutation);
        for kind in kinds() {
            let mut original = unchanged();
            original.quarantine = EntryObservation::Absent;
            original.temporary = EntryObservation::Unavailable;
            original.no_adapter_mutation = Verification::Verified;
            assert_eq!(
                classify(kind, call, original),
                PublicationDecision::NotCommitted
            );

            for current in [
                CurrentObservation::Unavailable,
                CurrentObservation::Absent,
                CurrentObservation::Other,
                CurrentObservation::Previous(ExactMatch {
                    identity: Verification::Unknown,
                    ..EXACT
                }),
                CurrentObservation::Previous(ExactMatch {
                    bytes: Verification::Rejected,
                    ..EXACT
                }),
            ] {
                if kind == PublicationKind::CreateNew {
                    continue;
                }
                let mut evidence = original;
                evidence.current = current;
                let mut gate = PublicationGate::new();
                assert_eq!(
                    gate.begin(kind).unwrap().finish(call, evidence),
                    PublicationDecision::Indeterminate
                );
                assert!(gate.requires_reconciliation());
            }
            for proof in [Verification::Unknown, Verification::Rejected] {
                let mut evidence = original;
                evidence.no_adapter_mutation = proof;
                assert_eq!(
                    classify(kind, call, evidence),
                    PublicationDecision::Indeterminate
                );
                if kind != PublicationKind::Replace {
                    evidence = original;
                    evidence.destination_unchanged = proof;
                    assert_eq!(
                        classify(kind, call, evidence),
                        PublicationDecision::Indeterminate
                    );
                }
            }
        }
    }

    #[test]
    fn not_started_and_partial_backup_preparation_have_distinct_proofs() {
        let mut e = unchanged();
        e.quarantine = EntryObservation::Absent;
        e.no_adapter_mutation = Verification::Verified;
        for kind in kinds() {
            assert_eq!(
                classify(
                    kind,
                    CallOutcome::NotStarted(PrepublicationStage::BeforeMutation),
                    e
                ),
                PublicationDecision::NotCommitted
            );
            assert_eq!(
                classify(
                    kind,
                    CallOutcome::NotStarted(PrepublicationStage::BackupPreparation),
                    e
                ),
                if kind == PublicationKind::Replace {
                    PublicationDecision::NotCommitted
                } else {
                    PublicationDecision::Indeterminate
                }
            );
        }
        assert_eq!(
            classify(
                PublicationKind::Replace,
                CallOutcome::NotStarted(PrepublicationStage::BackupPreparation),
                unchanged()
            ),
            PublicationDecision::NotCommitted
        );
        let mut partial = unchanged();
        partial.current = CurrentObservation::Absent;
        assert_eq!(
            classify(
                PublicationKind::Replace,
                CallOutcome::NotStarted(PrepublicationStage::BackupPreparation),
                partial
            ),
            PublicationDecision::Indeterminate
        );
    }

    #[test]
    fn quarantine_requires_both_source_absence_and_exact_moved_object() {
        let kind = PublicationKind::Quarantine;
        for call in [CallOutcome::Failed(5), CallOutcome::CompletionUnknown] {
            assert_eq!(
                classify(kind, call, published(kind)),
                PublicationDecision::Committed
            );
            let mut e = published(kind);
            e.current = CurrentObservation::Previous(EXACT);
            assert_eq!(classify(kind, call, e), PublicationDecision::Indeterminate);
            e.quarantine = EntryObservation::Absent;
            e.destination_unchanged = Verification::Verified;
            assert_eq!(classify(kind, call, e), PublicationDecision::NotCommitted);
            e.quarantine = EntryObservation::Unavailable;
            e.destination_unchanged = Verification::Unknown;
            assert_eq!(classify(kind, call, e), PublicationDecision::Indeterminate);
        }
    }

    #[test]
    fn quarantine_moved_evidence_rejects_unchanged_destination_and_no_mutation_proofs() {
        for call in [CallOutcome::Failed(5), CallOutcome::CompletionUnknown] {
            for proof in 0..2 {
                let mut e = published(PublicationKind::Quarantine);
                if proof == 0 {
                    e.destination_unchanged = Verification::Verified;
                } else {
                    e.no_adapter_mutation = Verification::Verified;
                }
                assert_eq!(
                    classify(PublicationKind::Quarantine, call, e),
                    PublicationDecision::Indeterminate
                );
                assert_eq!(
                    classify(PublicationKind::Quarantine, CallOutcome::Succeeded, e),
                    PublicationDecision::Committed
                );
            }
        }
    }

    #[test]
    fn quarantine_missing_destination_does_not_establish_unchanged_baseline() {
        for proof in [Verification::Rejected, Verification::Unknown] {
            let mut e = unchanged();
            e.quarantine = EntryObservation::Absent;
            e.destination_unchanged = proof;
            for call in [CallOutcome::Failed(5), CallOutcome::CompletionUnknown] {
                assert_eq!(
                    classify(PublicationKind::Quarantine, call, e),
                    PublicationDecision::Indeterminate
                );
            }
        }
    }

    #[test]
    fn contradictory_observations_never_infer_a_result_after_failure() {
        for kind in kinds() {
            for field in 0..8 {
                let mut e = published(kind);
                match field {
                    0 => e.current = CurrentObservation::Contradictory,
                    1 => e.temporary = EntryObservation::Contradictory,
                    2 => e.backup = EntryObservation::Contradictory,
                    3 => e.quarantine = EntryObservation::Contradictory,
                    4 => e.existing_entries_unchanged = Verification::Contradictory,
                    5 => e.destination_unchanged = Verification::Contradictory,
                    6 => e.no_adapter_mutation = Verification::Contradictory,
                    _ => {
                        e.current = CurrentObservation::New(ExactMatch {
                            identity: Verification::Contradictory,
                            ..EXACT
                        })
                    }
                }
                assert_eq!(
                    classify(kind, CallOutcome::Failed(5), e),
                    PublicationDecision::Indeterminate
                );
            }
        }
    }

    #[test]
    fn interrupted_publication_is_not_replayed_or_inferred_from_later_state() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            assert_eq!(
                classify(kind, CallOutcome::CompletionUnknown, published(kind)),
                PublicationDecision::Indeterminate
            );
            assert_eq!(
                classify(kind, CallOutcome::CompletionUnknown, unchanged()),
                PublicationDecision::Indeterminate
            );
        }
    }

    #[test]
    fn independently_supplied_proofs_must_not_describe_impossible_bindings() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            for proof in 0..3 {
                let mut e = published(kind);
                match proof {
                    0 => e.temporary = EntryObservation::Expected(EXACT),
                    1 => e.destination_unchanged = Verification::Verified,
                    _ => e.no_adapter_mutation = Verification::Verified,
                }
                assert_eq!(
                    classify(kind, CallOutcome::Failed(5), e),
                    PublicationDecision::Indeterminate
                );
            }
        }
        let mut e = published(PublicationKind::Quarantine);
        e.current = CurrentObservation::Previous(EXACT);
        e.destination_unchanged = Verification::Verified;
        assert_eq!(
            classify(PublicationKind::Quarantine, CallOutcome::Failed(5), e),
            PublicationDecision::Indeterminate
        );
    }

    #[test]
    fn publication_gate_indeterminate_blocks_every_publication_kind() {
        for kind in kinds() {
            let mut gate = PublicationGate::new();
            assert!(!gate.requires_reconciliation());
            assert_eq!(
                gate.begin(kind)
                    .unwrap()
                    .finish(CallOutcome::Failed(5), unknown()),
                PublicationDecision::Indeterminate
            );
            assert!(gate.requires_reconciliation());
            for next in kinds() {
                assert!(gate.begin(next).is_err());
            }
        }
    }

    #[test]
    fn publication_gate_unresolved_attempt_cannot_reopen_admission() {
        for kind in kinds() {
            let mut gate = PublicationGate::new();
            {
                let _attempt = gate.begin(kind).unwrap();
            }
            assert!(gate.requires_reconciliation());
            assert!(gate.begin(kind).is_err());
        }
    }

    #[test]
    fn publication_gate_definitive_result_reopens_without_claiming_durability() {
        for kind in kinds() {
            let mut gate = PublicationGate::new();
            let mut no_mutation = unchanged();
            no_mutation.quarantine = EntryObservation::Absent;
            no_mutation.no_adapter_mutation = Verification::Verified;
            assert_eq!(
                gate.begin(kind).unwrap().finish(
                    CallOutcome::NotStarted(PrepublicationStage::BeforeMutation),
                    no_mutation
                ),
                PublicationDecision::NotCommitted
            );
            assert!(!gate.requires_reconciliation());
            let mut conflicting = unknown();
            conflicting.current = CurrentObservation::Contradictory;
            assert_eq!(
                gate.begin(kind)
                    .unwrap()
                    .finish(CallOutcome::Succeeded, conflicting),
                PublicationDecision::Committed
            );
            assert!(!gate.requires_reconciliation());
            assert!(gate.begin(kind).is_ok());
        }
    }

    #[test]
    fn publication_gate_keeps_native_failure_policy_and_instance_state() {
        let mut blocked = PublicationGate::new();
        assert_eq!(
            blocked
                .begin(PublicationKind::Replace)
                .unwrap()
                .finish(CallOutcome::Failed(1176), unchanged()),
            PublicationDecision::Indeterminate
        );
        let mut other_namespace = PublicationGate::new();
        assert!(!other_namespace.requires_reconciliation());
        assert_eq!(
            other_namespace
                .begin(PublicationKind::Quarantine)
                .unwrap()
                .finish(
                    CallOutcome::CompletionUnknown,
                    published(PublicationKind::Quarantine)
                ),
            PublicationDecision::Committed
        );
        assert!(blocked.begin(PublicationKind::Replace).is_err());
    }

    fn synced_temporary() -> TemporaryLifecycle {
        let mut temporary = TemporaryLifecycle::new();
        temporary.begin_write().unwrap().finish(true);
        temporary.begin_sync().unwrap().finish(true);
        temporary
    }

    #[test]
    fn temporary_lifecycle_requires_complete_write_and_sync_before_publication() {
        for kind in [PublicationKind::CreateNew, PublicationKind::Replace] {
            let mut gate = PublicationGate::new();
            let mut temporary = TemporaryLifecycle::new();
            assert!(temporary.begin_publication(&mut gate, kind).is_err());
            assert!(!gate.requires_reconciliation());
            temporary.begin_write().unwrap().finish(true);
            assert_eq!(temporary.state(), TemporaryState::Written);
            assert!(temporary.begin_publication(&mut gate, kind).is_err());
            temporary.begin_sync().unwrap().finish(true);
            assert_eq!(temporary.state(), TemporaryState::Synced);
            assert_eq!(
                temporary
                    .begin_publication(&mut gate, kind)
                    .unwrap()
                    .finish(CallOutcome::Succeeded, unknown()),
                PublicationDecision::Committed
            );
            assert_eq!(temporary.state(), TemporaryState::Consumed);
            assert!(temporary.begin_publication(&mut gate, kind).is_err());
        }
    }

    #[test]
    fn temporary_lifecycle_failed_abandoned_and_repeated_writes_poison() {
        for complete in [false, true] {
            let mut temporary = TemporaryLifecycle::new();
            temporary.begin_write().unwrap().finish(complete);
            assert!(temporary.begin_write().is_err());
            assert_eq!(temporary.state(), TemporaryState::Poisoned);
            assert!(temporary.begin_sync().is_err());
        }
        let mut temporary = TemporaryLifecycle::new();
        {
            let _write = temporary.begin_write().unwrap();
        }
        assert_eq!(temporary.state(), TemporaryState::Poisoned);
        assert!(temporary.begin_write().is_err());
        let mut temporary = synced_temporary();
        assert!(temporary.begin_write().is_err());
        assert_eq!(temporary.state(), TemporaryState::Poisoned);
    }

    #[test]
    fn temporary_lifecycle_sync_requires_written_bytes_and_failure_poisoned() {
        let mut empty = TemporaryLifecycle::new();
        assert!(empty.begin_sync().is_err());
        assert_eq!(empty.state(), TemporaryState::Empty);
        for abandon in [false, true] {
            let mut temporary = TemporaryLifecycle::new();
            temporary.begin_write().unwrap().finish(true);
            let sync = temporary.begin_sync().unwrap();
            if !abandon {
                sync.finish(false);
            }
            assert_eq!(temporary.state(), TemporaryState::Poisoned);
            assert!(temporary.begin_sync().is_err());
            assert!(
                temporary
                    .begin_publication(&mut PublicationGate::new(), PublicationKind::Replace)
                    .is_err()
            );
        }
        let mut temporary = synced_temporary();
        temporary.begin_sync().unwrap().finish(false);
        assert_eq!(temporary.state(), TemporaryState::Poisoned);
    }

    #[test]
    fn temporary_lifecycle_publication_consumes_even_definite_failure() {
        for call in [CallOutcome::Succeeded, CallOutcome::Failed(5)] {
            let mut temporary = synced_temporary();
            let mut gate = PublicationGate::new();
            let expected = if call == CallOutcome::Succeeded {
                PublicationDecision::Committed
            } else {
                PublicationDecision::NotCommitted
            };
            assert_eq!(
                temporary
                    .begin_publication(&mut gate, PublicationKind::Replace)
                    .unwrap()
                    .finish(call, unchanged()),
                expected
            );
            assert_eq!(temporary.state(), TemporaryState::Consumed);
            assert!(!gate.requires_reconciliation());
            assert!(temporary.begin_write().is_err());
            assert!(temporary.begin_sync().is_err());
            assert!(
                temporary
                    .begin_publication(&mut gate, PublicationKind::Replace)
                    .is_err()
            );
            assert_eq!(temporary.state(), TemporaryState::Consumed);
        }
    }

    #[test]
    fn temporary_lifecycle_unknown_or_abandoned_publication_retains_both_blocks() {
        for abandon in [false, true] {
            let mut temporary = synced_temporary();
            let mut gate = PublicationGate::new();
            let attempt = temporary
                .begin_publication(&mut gate, PublicationKind::CreateNew)
                .unwrap();
            if !abandon {
                assert_eq!(
                    attempt.finish(CallOutcome::CompletionUnknown, unknown()),
                    PublicationDecision::Indeterminate
                );
            }
            assert_eq!(temporary.state(), TemporaryState::Indeterminate);
            assert!(gate.requires_reconciliation());
            assert!(temporary.begin_write().is_err());
            assert!(temporary.begin_sync().is_err());
            assert_eq!(temporary.state(), TemporaryState::Indeterminate);
            let mut fresh = synced_temporary();
            assert!(
                fresh
                    .begin_publication(&mut gate, PublicationKind::Replace)
                    .is_err()
            );
            assert_eq!(fresh.state(), TemporaryState::Synced);
            assert!(gate.requires_reconciliation());
        }
    }

    #[test]
    fn temporary_lifecycle_quarantine_rejected_without_reserving_gate_or_temp() {
        let mut temporary = synced_temporary();
        let mut gate = PublicationGate::new();
        assert!(
            temporary
                .begin_publication(&mut gate, PublicationKind::Quarantine)
                .is_err()
        );
        assert_eq!(temporary.state(), TemporaryState::Synced);
        assert!(!gate.requires_reconciliation());
    }

    fn kinds() -> [PublicationKind; 3] {
        [
            PublicationKind::CreateNew,
            PublicationKind::Replace,
            PublicationKind::Quarantine,
        ]
    }
}
