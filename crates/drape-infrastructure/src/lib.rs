//! Persistence adapters behind Core ports. No native or direct filesystem access.
#![forbid(unsafe_code)]

pub mod config;
pub mod logging;
pub mod logging_sink;
pub mod recovery_record_json;
