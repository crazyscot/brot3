//! Shader variant selection for runtime and build orchestration.

use crate::state::UiState;
use std::{borrow::Cow, fmt::Display, str::FromStr};

use internment::Intern;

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
///
/// This is not currently very useful but is retained for now in case future plans for deeper maths require it.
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// A key used to identify a specific shader variant and colourer combination.
pub struct ShaderKey {
    /// The shader variant.
    pub variant: ShaderVariant,
}

impl ShaderKey {
    /// Returns an interned string representation of the shader key.
    #[must_use]
    pub fn interned(&self) -> Cow<'static, str> {
        let ttt = Intern::new(self.to_string());
        Cow::Borrowed(ttt.as_ref())
    }
}

impl From<ShaderKey> for usize {
    fn from(key: ShaderKey) -> Self {
        key.variant as usize
    }
}

impl From<usize> for ShaderKey {
    fn from(value: usize) -> Self {
        // This must match From<ShaderKey> for usize
        Self {
            variant: ShaderVariant::from_repr(value & 0xff).unwrap_or_default(),
        }
    }
}

impl From<&UiState> for ShaderKey {
    fn from(state: &UiState) -> Self {
        Self {
            variant: state.into(),
        }
    }
}

#[derive(thiserror::Error, Debug, derive_more::Display)]
#[allow(missing_copy_implementations)]
pub struct InvalidShaderKey;

impl FromStr for ShaderKey {
    type Err = InvalidShaderKey;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // split on '_'
        let parts: Vec<&str> = s.split('_').collect();
        Ok(Self {
            variant: parts
                .first()
                .and_then(|s| ShaderVariant::from_str(s).ok())
                .ok_or(InvalidShaderKey)?,
        })
    }
}

impl Display for ShaderKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.variant)
    }
}

#[cfg(test)]
mod tests {
    use crate::data::Colourer;

    use super::*;

    #[test]
    fn default() {
        let k = ShaderKey::default();
        let u: usize = k.into();
        let k2: ShaderKey = u.into();
        assert_eq!(k, k2);
        let s = format!("{k}");
        assert!(s.contains(&format!("{:?}", k.variant)));
    }

    #[test]
    fn round_trip() {
        for variant in <ShaderVariant as strum::IntoEnumIterator>::iter() {
            let k = ShaderKey { variant };
            let u: usize = k.into();
            let str = format!("{k}");
            let rev = ShaderKey::from(u);
            let rev2 = ShaderKey::from_str(&str).unwrap();
            println!(
                "ShaderKey: {k:?}; display {k}; int 0x{u:x}; from int {rev:?}; from display {rev2:?}"
            );
            assert_eq!(k, rev);
            assert_eq!(k, rev2);
        }
    }

    #[test]
    fn colourer_fromstr_regression() {
        use std::str::FromStr;
        let s1 = "WhiteFade";
        let s2 = "BlackFade";
        let c1 = Colourer::from_str(s1).unwrap();
        let c2 = Colourer::from_str(s2).unwrap();
        assert_eq!(c1, Colourer::WhiteFade);
        assert_eq!(c2, Colourer::BlackFade);
    }

    #[test]
    fn invalid_input() {
        assert!(
            ShaderKey::from_str("InvalidInput")
                .inspect(|d| println!("got: {d:?}"))
                .is_err()
        );
    }
}
