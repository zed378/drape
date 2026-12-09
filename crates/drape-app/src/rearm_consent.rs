//! Explicit, event-loop-owned rearm consent (Q-24).
//!
//! `RearmRequest` is what the App translates into the recovery `Rearm` event,
//! carrying the request id. Production icon hiding remains disabled (Q-25).
//!
//! R1-05 wires this pure state machine into the App event loop and confirmation UI.
#![cfg_attr(not(test), allow(dead_code))]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ConfirmationToken {
    request_id: u64,
    generation: u64,
    nonce: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RearmRequest {
    pub(crate) request_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsentError {
    InvalidToken,
    NotEligible,
}

pub(crate) struct RearmConsent {
    generation: u64,
    nonce: u64,
    suspended: bool,
    guard_disarmed: bool,
    authority_released: bool,
    pending: Option<ConfirmationToken>,
}

impl RearmConsent {
    pub(crate) fn new(generation: u64) -> Self {
        Self {
            generation,
            nonce: 0,
            suspended: false,
            guard_disarmed: false,
            authority_released: false,
            pending: None,
        }
    }

    /// Updates resolved suspension and matching old-transaction cleanup gates.
    pub(crate) fn set_eligibility(
        &mut self,
        suspended: bool,
        guard_disarmed: bool,
        authority_released: bool,
    ) {
        self.suspended = suspended;
        self.guard_disarmed = guard_disarmed;
        self.authority_released = authority_released;
        if !self.eligible() {
            self.pending = None;
        }
    }

    pub(crate) fn request(&mut self, request_id: u64) -> Option<ConfirmationToken> {
        if !self.eligible() || self.pending.is_some() {
            return None;
        }
        let nonce = self.nonce;
        self.nonce = self.nonce.checked_add(1)?;
        let token = ConfirmationToken {
            request_id,
            generation: self.generation,
            nonce,
        };
        self.pending = Some(token);
        Some(token)
    }

    pub(crate) fn confirm(
        &mut self,
        token: ConfirmationToken,
    ) -> Result<RearmRequest, ConsentError> {
        if self.pending != Some(token) || token.generation != self.generation {
            return Err(ConsentError::InvalidToken);
        }
        self.pending = None;
        if !self.eligible() {
            return Err(ConsentError::NotEligible);
        }
        Ok(RearmRequest {
            request_id: token.request_id,
        })
    }

    pub(crate) fn cancel(&mut self, token: ConfirmationToken) -> bool {
        if self.pending == Some(token) {
            self.pending = None;
            true
        } else {
            false
        }
    }

    pub(crate) fn invalidate_all(&mut self) {
        self.pending = None;
    }

    pub(crate) fn replace_generation(&mut self, generation: u64) -> bool {
        if generation <= self.generation {
            return false;
        }
        self.generation = generation;
        self.invalidate_all();
        true
    }

    fn eligible(&self) -> bool {
        self.suspended && self.guard_disarmed && self.authority_released
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eligible() -> RearmConsent {
        let mut consent = RearmConsent::new(7);
        consent.set_eligibility(true, true, true);
        consent
    }

    #[test]
    fn rearm_requires_confirmed_token() {
        let mut consent = eligible();
        let token = consent.request(42).unwrap();
        let unissued = ConfirmationToken {
            request_id: 43,
            ..token
        };
        assert_eq!(consent.confirm(unissued), Err(ConsentError::InvalidToken));
        assert_eq!(consent.pending, Some(token));
        assert_eq!(consent.confirm(token), Ok(RearmRequest { request_id: 42 }));
        assert_eq!(consent.confirm(token), Err(ConsentError::InvalidToken));
    }

    #[test]
    fn stale_generation_token_is_rejected() {
        let mut consent = eligible();
        let old = consent.request(42).unwrap();
        assert!(consent.replace_generation(8));
        assert_eq!(consent.confirm(old), Err(ConsentError::InvalidToken));
        consent.set_eligibility(true, true, true);
        let current = consent.request(42).unwrap();
        assert_eq!(consent.confirm(old), Err(ConsentError::InvalidToken));
        assert_eq!(
            consent.confirm(current),
            Ok(RearmRequest { request_id: 42 })
        );
        assert!(!consent.replace_generation(7));
        assert!(!consent.replace_generation(8));
    }

    #[test]
    fn duplicate_confirmation_is_rejected() {
        let mut consent = eligible();
        let token = consent.request(42).unwrap();
        assert!(consent.confirm(token).is_ok());
        consent.set_eligibility(true, true, true);
        let next = consent.request(42).unwrap();
        assert_ne!(token, next);
        assert_eq!(consent.confirm(token), Err(ConsentError::InvalidToken));
        assert_eq!(consent.confirm(next), Ok(RearmRequest { request_id: 42 }));
    }

    #[test]
    fn cancelled_or_invalidated_token_is_rejected() {
        for invalidate in [false, true] {
            let mut consent = eligible();
            let old = consent.request(42).unwrap();
            if invalidate {
                consent.invalidate_all();
            } else {
                consent.cancel(old);
            }
            let next = consent.request(42).unwrap();
            consent.cancel(old);
            assert_eq!(consent.confirm(old), Err(ConsentError::InvalidToken));
            assert_eq!(consent.confirm(next), Ok(RearmRequest { request_id: 42 }));
        }
    }

    #[test]
    fn rearm_is_refused_when_not_suspended() {
        for (suspended, guard_disarmed, authority_released) in [
            (false, true, true),
            (true, false, true),
            (true, true, false),
        ] {
            let mut consent = RearmConsent::new(7);
            assert!(consent.request(1).is_none());
            consent.set_eligibility(suspended, guard_disarmed, authority_released);
            assert!(consent.request(1).is_none());
            consent.set_eligibility(true, true, true);
            let token = consent.request(1).unwrap();
            consent.set_eligibility(suspended, guard_disarmed, authority_released);
            assert_eq!(consent.confirm(token), Err(ConsentError::InvalidToken));
        }
    }

    #[test]
    fn concurrent_second_request_preserves_pending_confirmation() {
        let mut consent = eligible();
        let token = consent.request(42).unwrap();
        assert!(consent.request(43).is_none());
        assert!(consent.request(42).is_none());
        assert_eq!(consent.confirm(token), Ok(RearmRequest { request_id: 42 }));
    }

    #[test]
    fn nonce_exhaustion_refuses_without_wrapping() {
        let mut consent = eligible();
        consent.nonce = u64::MAX - 1;
        let token = consent.request(42).unwrap();
        consent.cancel(token);
        assert!(consent.request(42).is_none());
        assert!(consent.replace_generation(8));
        consent.set_eligibility(true, true, true);
        assert!(consent.request(42).is_none());
        assert_eq!(consent.confirm(token), Err(ConsentError::InvalidToken));
    }
}
