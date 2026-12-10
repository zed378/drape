//! Random GUIDs for managed config names; Core never generates identities.
#![allow(unsafe_code)]

use drape_core::domain::Guid;

/// A fresh non-nil GUID from `CoCreateGuid`, or None if the OS refuses.
pub fn new_guid() -> Option<Guid> {
    // SAFETY: CoCreateGuid needs no COM initialisation and returns an owned value.
    let value = unsafe { windows::Win32::System::Com::CoCreateGuid() }.ok()?;
    let mut bytes = [0u8; 16];
    bytes[..4].copy_from_slice(&value.data1.to_be_bytes());
    bytes[4..6].copy_from_slice(&value.data2.to_be_bytes());
    bytes[6..8].copy_from_slice(&value.data3.to_be_bytes());
    bytes[8..].copy_from_slice(&value.data4);
    Guid::from_bytes(bytes).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn guids_are_distinct_and_non_nil() {
        let first = super::new_guid().unwrap();
        let second = super::new_guid().unwrap();
        assert_ne!(first, second);
    }
}
