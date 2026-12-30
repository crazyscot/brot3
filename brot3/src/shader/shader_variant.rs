//! Shader variant selection for runtime and build orchestration.

use crate::state::UiState;

#[derive(
    Copy,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    strum::EnumString,
    strum::Display,
    strum::IntoStaticStr,
    strum::FromRepr,
    strum::EnumIter,
)]
#[allow(missing_docs)]
/// Represents the different shader variants available for rendering
pub enum ShaderVariant {
    #[default]
    Standard,
}

impl From<&UiState> for ShaderVariant {
    fn from(_state: &UiState) -> Self {
        // Differences between states are currently handled by pipeline overrides.
        Self::Standard
    }
}
