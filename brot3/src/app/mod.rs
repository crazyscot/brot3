//! UI and main entrypoint for brot3

#![allow(clippy::single_match)]

mod cli;
mod error;
pub use error::MainError;
pub mod compute;
#[cfg(feature = "ui")]
mod controller;
pub mod messaging;
mod render;
pub(crate) mod save;
mod shader;
mod ui_main;
pub mod version;
#[cfg(feature = "ui")]
use version::version_string;
#[cfg(feature = "ui")]
pub mod widgets;
#[doc(hidden)]
pub use save::write_png; // exported for use by compute_shader integration test
pub use ui_main::main;

/// Absolute limit on the number of iterations, which also limits the size of the perturbation
/// buffer.
// N.B. This affects the perturbation buffer size. But it's only 2 * sizeof(f32) per point.
const MAX_MAX_ITERATIONS: usize = 100_000;
