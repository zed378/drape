//! Compiled Slint baseline; native handles never cross this public boundary.
#![deny(unsafe_code)]

// ADR-028: only compiler-generated toolkit glue may use unsafe internals.
#[allow(unsafe_code)]
mod generated {
    slint::include_modules!();
}

pub mod drape_chooser;
pub mod item_grid;
pub mod item_grid_view;
mod presentation;
pub use presentation::{RunOptions, UiHandle, run, run_with, run_with_started};
