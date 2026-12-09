//! Pure validation of extracted inbound drop paths; no OLE or filesystem access.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropFormat {
    CfHdrop,
    /// Only filesystem paths already resolved by the extractor, never raw PIDLs.
    ShellIdList,
    Virtual,
    Unsupported,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestedEffect {
    None,
    Copy,
    Move,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceEffect {
    Link,
}

/// Trusted caller policy; byte budget counts UTF-16 path bytes, excluding
/// container overhead (which is separately bounded by `max_items`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropLimits {
    pub max_items: usize,
    pub max_path_units: usize,
    pub max_total_bytes: usize,
}

/// Extracted buffers exclude native terminators; an embedded or trailing NUL
/// is rejected. Windows path code units are preserved without lossy decoding.
#[derive(Debug, Clone, Copy)]
pub struct DropPayload<'a> {
    pub format: DropFormat,
    pub paths: &'a [&'a [u16]],
    pub requested_effect: RequestedEffect,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropRejection {
    UnsupportedFormat,
    VirtualFormat,
    TooManyItems,
    PathTooLong { index: usize },
    EmptyPath { index: usize },
    NulInPath { index: usize },
    TotalByteBudgetExceeded,
    StaleGeneration,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReferenceItem {
    path_utf16: Vec<u16>,
}

impl ReferenceItem {
    pub fn path_utf16(&self) -> &[u16] {
        &self.path_utf16
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidatedDrop {
    items: Vec<ReferenceItem>,
}

impl ValidatedDrop {
    pub fn items(&self) -> &[ReferenceItem] {
        &self.items
    }

    pub fn effect(&self) -> ReferenceEffect {
        ReferenceEffect::Link
    }
}

/// Validates the entire batch before allocating any owned output. The requested
/// effect cannot authorize file operations; every accepted batch is link-only.
/// Recheck generation at dispatch if work is queued after this call.
///
/// # Errors
/// Rejects stale generations, unsupported formats, invalid paths and exceeded
/// caller limits. An empty batch is accepted as a no-op.
pub fn validate_drop_payload(
    input: DropPayload<'_>,
    limits: DropLimits,
    current_generation: u64,
) -> Result<ValidatedDrop, DropRejection> {
    validate_then(input, limits, current_generation, |paths| ValidatedDrop {
        items: paths
            .iter()
            .map(|path| ReferenceItem {
                path_utf16: path.to_vec(),
            })
            .collect(),
    })
}

fn validate_then<T>(
    input: DropPayload<'_>,
    limits: DropLimits,
    current_generation: u64,
    materialize: impl FnOnce(&[&[u16]]) -> T,
) -> Result<T, DropRejection> {
    if input.generation != current_generation {
        return Err(DropRejection::StaleGeneration);
    }
    match input.format {
        DropFormat::CfHdrop | DropFormat::ShellIdList => {}
        DropFormat::Virtual => return Err(DropRejection::VirtualFormat),
        DropFormat::Unsupported | DropFormat::Unknown => {
            return Err(DropRejection::UnsupportedFormat);
        }
    }
    if input.paths.len() > limits.max_items {
        return Err(DropRejection::TooManyItems);
    }
    let mut total_bytes = 0usize;
    for (index, path) in input.paths.iter().enumerate() {
        if path.len() > limits.max_path_units {
            return Err(DropRejection::PathTooLong { index });
        }
        if path.is_empty() {
            return Err(DropRejection::EmptyPath { index });
        }
        total_bytes = path
            .len()
            .checked_mul(size_of::<u16>())
            .and_then(|bytes| total_bytes.checked_add(bytes))
            .filter(|bytes| *bytes <= limits.max_total_bytes)
            .ok_or(DropRejection::TotalByteBudgetExceeded)?;
        if path.contains(&0) {
            return Err(DropRejection::NulInPath { index });
        }
    }
    Ok(materialize(input.paths))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: DropLimits = DropLimits {
        max_items: 2,
        max_path_units: 4,
        max_total_bytes: 12,
    };

    fn payload<'a>(paths: &'a [&'a [u16]]) -> DropPayload<'a> {
        DropPayload {
            format: DropFormat::CfHdrop,
            paths,
            requested_effect: RequestedEffect::Link,
            generation: 7,
        }
    }

    fn assert_before_allocation(input: DropPayload<'_>, expected: DropRejection) {
        let mut materializations = 0;
        let result = validate_then(input, LIMITS, 7, |_| {
            materializations += 1;
        });
        assert_eq!(result, Err(expected));
        assert_eq!(materializations, 0, "rejected input reached allocation");
    }

    #[test]
    fn invalid_and_oversize_drop_payloads_are_rejected_before_allocation() {
        assert_before_allocation(payload(&[&[65], &[66], &[67]]), DropRejection::TooManyItems);
        assert_before_allocation(
            payload(&[&[65], &[66; 5]]),
            DropRejection::PathTooLong { index: 1 },
        );
        assert_before_allocation(
            payload(&[&[65], &[]]),
            DropRejection::EmptyPath { index: 1 },
        );
        for invalid in [&[0, 65][..], &[65, 0, 66], &[65, 0]] {
            assert_before_allocation(
                payload(&[&[65], invalid]),
                DropRejection::NulInPath { index: 1 },
            );
        }
        assert_before_allocation(
            payload(&[&[65; 4], &[66; 3]]),
            DropRejection::TotalByteBudgetExceeded,
        );

        let boundary = validate_drop_payload(payload(&[&[65; 4], &[66; 2]]), LIMITS, 7).unwrap();
        assert_eq!(boundary.items().len(), 2);
        assert_eq!(boundary.items()[0].path_utf16(), &[65; 4]);
        assert!(
            validate_drop_payload(payload(&[]), LIMITS, 7)
                .unwrap()
                .items()
                .is_empty()
        );
    }

    #[test]
    fn unsupported_and_virtual_formats_fail_closed() {
        for format in [DropFormat::Unsupported, DropFormat::Unknown] {
            assert_before_allocation(
                DropPayload {
                    format,
                    ..payload(&[&[65]])
                },
                DropRejection::UnsupportedFormat,
            );
        }
        assert_before_allocation(
            DropPayload {
                format: DropFormat::Virtual,
                ..payload(&[&[65]])
            },
            DropRejection::VirtualFormat,
        );
    }

    #[test]
    fn move_effect_is_downgraded_to_reference_only() {
        for requested_effect in [
            RequestedEffect::Move,
            RequestedEffect::Copy,
            RequestedEffect::Link,
            RequestedEffect::None,
        ] {
            let result = validate_drop_payload(
                DropPayload {
                    requested_effect,
                    ..payload(&[&[65]])
                },
                LIMITS,
                7,
            )
            .unwrap();
            assert_eq!(result.effect(), ReferenceEffect::Link);
            assert_eq!(result.items()[0].path_utf16(), &[65]);
        }
    }

    #[test]
    fn stale_generation_drop_is_rejected() {
        for generation in [6, 8, u64::MAX] {
            assert_before_allocation(
                DropPayload {
                    generation,
                    ..payload(&[&[65]])
                },
                DropRejection::StaleGeneration,
            );
        }
    }

    #[test]
    fn valid_file_list_yields_reference_items_in_order() {
        // Preserve Windows UTF-16 code units, including unpaired surrogates.
        let paths: &[&[u16]] = &[&[67, 58, 92, 0xd800], &[68, 58]];
        for format in [DropFormat::CfHdrop, DropFormat::ShellIdList] {
            let result = validate_drop_payload(
                DropPayload {
                    format,
                    ..payload(paths)
                },
                LIMITS,
                7,
            )
            .unwrap();
            assert_eq!(result.effect(), ReferenceEffect::Link);
            assert_eq!(result.items().len(), paths.len());
            for (item, original) in result.items().iter().zip(paths) {
                assert_eq!(item.path_utf16(), *original);
            }
        }
    }
}
