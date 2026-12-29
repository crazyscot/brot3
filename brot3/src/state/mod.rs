//! Saveable state, viewport zoom, and formatting.

use thiserror::Error;

#[macro_use]
pub(crate) mod dynfmt;
mod uistate;
mod zoom;

pub(crate) use crate::data::Exponent;
pub use dynfmt::dynamic_format;
pub use uistate::{UiState, UiStateSaveFile};
pub use zoom::ViewportZoom;

#[derive(Error, Debug)]
#[allow(missing_docs)]
#[doc(hidden)]
/// The error type used by [`crate::state`].
pub enum Error {
    #[error("Unsupported save file version {0}")]
    UnsupportedVersion(u32),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("PNG decoding error: {0}")]
    PngDecode(#[from] png::DecodingError),
    #[error("Unrecognised file format")]
    UnrecognisedFormat,
    #[error("PNG file did not contain usable state data")]
    PngHadNoStateData,
    #[error("Unable to convert state data: {0}")]
    StateConversionFailed(String),
}
