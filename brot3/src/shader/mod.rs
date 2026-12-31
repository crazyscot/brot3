//! Runtime WGSL assembly for the UI path.
//!
//! The shader is intentionally assembled from small, reusable fragments so the runtime path can
//! switch between a small set of variant kernels without maintaining a monolithic source string.

use std::borrow::Cow;

use crate::data::{Algorithm, Colourer, Modifier, NumericType, PushExponent};
use log::debug;

use crate::state::UiState;

mod shader_key;
mod shader_variant;

pub use shader_key::ShaderKey;
pub use shader_variant::ShaderVariant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::Display)]
#[allow(missing_docs)]
pub enum ShaderType {
    Compute,
    Fragment,
}

const COMMON: &str = include_str!("fragments/common.wgsl");
const MAIN_FS: &str = include_str!("fragments/main_fs.wgsl");
const MAIN_CS: &str = include_str!("fragments/main_cs.wgsl");
const COLOUR_SHARED: &str = include_str!("fragments/colour.wgsl");
const COMPLEX_SHARED: &str = include_str!("fragments/complex.wgsl");

const PERTURB: &str = include_str!("fragments/perturb.wgsl");

const VARIANT_STANDARD: &str = include_str!("fragments/variant_standard.wgsl");

#[must_use]
/// Assembles and returns the WGSL shader code for the given shader type and key.
pub fn shader_source_for(typ: ShaderType, key: ShaderKey) -> String {
    let ShaderKey { variant } = key;
    debug!("Assembling shader: type={typ:?}, key={key:?}");
    let type_fragment = match typ {
        ShaderType::Compute => MAIN_CS,
        ShaderType::Fragment => MAIN_FS,
    };
    let variant_fragment = match variant {
        ShaderVariant::Standard => VARIANT_STANDARD,
    };

    [
        "\n",
        &crate::data::ALL_WGSL,
        "\n",
        COMMON,
        "\n",
        type_fragment,
        "\n",
        COLOUR_SHARED,
        "\n",
        COMPLEX_SHARED,
        "\n",
        PERTURB,
        "\n",
        variant_fragment,
        "\n",
    ]
    .concat()
}

/// A single shader constant, represented as a key-value pair
pub type ShaderConst = (&'static str, f64);

/// A collection of shader constant overrides ready to pass to the shader
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderConstants {
    /// The list of constants.
    /// Note that the order of constants is significant, but only for efficiency: we set up the strings
    /// in `default()`, updating them here.
    constants: Vec<ShaderConst>,
}

#[allow(missing_docs)]
impl ShaderConstants {
    pub const POWER_F: &'static str = "POWER_F";
    pub const INTEGER_POWER: &'static str = "INTEGER_POWER";
    pub const COLOURER: &'static str = "COLOURER";
    pub const SMOOTH_COLOURING: &'static str = "SMOOTH_COLOURING";
    pub const BRIGHTNESS_STYLE: &'static str = "BRIGHTNESS_STYLE";
    pub const ALGORITHM: &'static str = "ALGORITHM";
    pub const PERTURBATION: &'static str = "PERTURBATION";

    #[must_use]
    pub fn borrowed(&self) -> Cow<'_, [ShaderConst]> {
        Cow::Borrowed(&self.constants)
    }

    /// Updates the constants to match the given state.
    ///
    /// `perturbation_mode` is a request; it is only honoured where the shader implements it.
    pub fn update(&mut self, from: &UiState, perturbation_mode: bool) {
        self.constants[0].1 = f32::from(from.exponent).into();
        self.constants[1].1 = f64::from(u32::from(from.exponent.typ.0 == NumericType::Integer));
        self.constants[2].1 = from.palette.colourer.into();
        self.constants[3].1 = f64::from(u32::from(from.palette.smooth_colour));
        self.constants[4].1 = from.palette.brightness_style.into();
        self.constants[5].1 = from.algorithm.into();
        self.constants[6].1 = f64::from(u32::from(
            perturbation_mode && from.perturbation_implemented(),
        ));
    }
}

/// Constants which are passed in to the shader as overrides (see [`ShaderConstants`]).
///
/// These used to be part of [`crate::FragmentConstants`] but still need to be passed
/// in to the hostside fractal engine.
#[derive(Debug, Clone, PartialEq, Copy)]
pub struct OverrideConstants {
    /// The fractal algorithm to use
    pub algorithm: Algorithm,
    /// The exponent used in the fractal calculation.
    pub exponent: PushExponent,
    /// The colourer used for rendering.
    pub colourer: Colourer,
    /// Whether to use smooth colouring for the fractal render
    pub smooth_colouring: bool,
    /// The brightness style used for rendering.
    pub brightness_style: Modifier,
}

impl Default for ShaderConstants {
    fn default() -> Self {
        Self {
            constants: vec![
                (Self::POWER_F, 2.0),
                (Self::INTEGER_POWER, 1.0),
                (Self::COLOURER, Colourer::Neon2.into()),
                (Self::SMOOTH_COLOURING, u32::from(true).into()),
                (Self::BRIGHTNESS_STYLE, Modifier::Standard.into()),
                (Self::ALGORITHM, Algorithm::Mandelbrot.into()),
                (Self::PERTURBATION, 0.0),
            ],
        }
    }
}

impl Default for OverrideConstants {
    fn default() -> Self {
        Self {
            algorithm: Algorithm::Mandelbrot,
            exponent: PushExponent::default(),
            colourer: Colourer::Neon2,
            smooth_colouring: true,
            brightness_style: Modifier::Standard,
        }
    }
}

impl From<&UiState> for ShaderConstants {
    fn from(state: &UiState) -> Self {
        let mut constants = ShaderConstants::default();
        constants.update(state, state.viewport_zoom.requires_perturbation_mode());
        constants
    }
}

impl From<&UiState> for OverrideConstants {
    fn from(state: &UiState) -> Self {
        Self {
            algorithm: state.algorithm,
            exponent: state.exponent,
            colourer: state.palette.colourer,
            smooth_colouring: state.palette.smooth_colour,
            brightness_style: state.palette.brightness_style,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Exponent;

    #[test]
    fn exponent_overrides_preserve_numeric_type() {
        let mut state = UiState::default();
        let mut constants = ShaderConstants::from(&state);

        for (exponent, expected) in [
            (Exponent::Integer(2), [2.0, 1.0]),
            (Exponent::Real(2.0), [2.0, 0.0]),
            (Exponent::Real(2.5), [2.5, 0.0]),
            (Exponent::Integer(3), [3.0, 1.0]),
        ] {
            state.exponent = exponent.into();
            constants.update(&state, false);
            assert_eq!(
                &constants.borrowed()[..2],
                &[
                    (ShaderConstants::POWER_F, expected[0]),
                    (ShaderConstants::INTEGER_POWER, expected[1]),
                ]
            );
        }
    }

    #[test]
    fn perturbation_override_only_set_where_implemented() {
        let perturbation = |state: &UiState, requested| {
            let mut constants = ShaderConstants::default();
            constants.update(state, requested);
            constants
                .borrowed()
                .iter()
                .find_map(|&(k, v)| (k == ShaderConstants::PERTURBATION).then_some(v))
        };
        let mut state = UiState::default();
        assert_eq!(perturbation(&state, true), Some(1.0));
        assert_eq!(perturbation(&state, false), Some(0.0));

        state.exponent = Exponent::Integer(3).into();
        assert_eq!(perturbation(&state, true), Some(1.0));

        state.exponent = Exponent::Real(2.5).into();
        assert_eq!(perturbation(&state, true), Some(1.0));

        state.exponent = Exponent::Real(0.5).into();
        assert_eq!(perturbation(&state, true), Some(0.0));

        state.exponent = Exponent::Integer(2).into();
        state.algorithm = Algorithm::Mandelbar;
        assert_eq!(perturbation(&state, true), Some(1.0));
        state.exponent = Exponent::Real(2.5).into();
        assert_eq!(perturbation(&state, true), Some(1.0));
        state.exponent = Exponent::Real(0.5).into();
        assert_eq!(perturbation(&state, true), Some(0.0));
        state.algorithm = Algorithm::Mandeldrop;
        state.exponent = Exponent::Integer(3).into();
        assert_eq!(perturbation(&state, true), Some(1.0));
        state.exponent = Exponent::Real(2.5).into();
        assert_eq!(perturbation(&state, true), Some(1.0));
        state.exponent = Exponent::Real(0.5).into();
        assert_eq!(perturbation(&state, true), Some(0.0));
        for algorithm in [
            Algorithm::BurningShip,
            Algorithm::Celtic,
            Algorithm::Variant,
            Algorithm::BirdOfPrey,
        ] {
            state.algorithm = algorithm;
            state.exponent = Exponent::Integer(2).into();
            assert_eq!(perturbation(&state, true), Some(1.0));
            state.exponent = Exponent::Real(2.5).into();
            assert_eq!(perturbation(&state, true), Some(1.0));
            state.exponent = Exponent::Real(0.5).into();
            assert_eq!(perturbation(&state, true), Some(0.0));
        }
    }

    #[test]
    fn perturbation_series_truncation_bound() {
        let radius: f64 = 3.0 / 8.0;
        for lower in 2_u16..20 {
            // PERTURB_SERIES_TERMS is constant throughout each unit interval.
            let terms = 14_u16.max(lower.min(17) + 3);
            let upper = f64::from(lower + 1);
            let lower = f64::from(lower);
            let mut coefficient_bound = 1.0;
            for j in 0..=terms {
                let j = f64::from(j);
                coefficient_bound *= (lower - j).abs().max((upper - j).abs()) / (j + 1.0);
            }
            // Subsequent term ratios are at most radius for every supported exponent.
            let bound = coefficient_bound * radius.powi(i32::from(terms)) / (1.0 - radius);
            assert!(bound < 4e-9, "power interval {lower}..{upper}: {bound}");
        }
    }

    #[test]
    fn test_fragment_shader() {
        let shader = shader_source_for(
            ShaderType::Fragment,
            ShaderKey {
                variant: ShaderVariant::Standard,
            },
        );
        assert!(shader.contains("fn main_fs"));
        assert!(shader.contains("fn main_vs"));
        assert!(shader.contains("Algorithm_Mandelbrot"));
        assert!(shader.contains("struct FragmentConstants"));
        println!("{shader}");
    }

    #[test]
    fn test_compute_shader() {
        let shader = shader_source_for(
            ShaderType::Compute,
            ShaderKey {
                variant: ShaderVariant::Standard,
            },
        );
        assert!(shader.contains("fn main_cs"));
        assert!(shader.contains("Algorithm_Mandelbrot"));
        assert!(shader.contains("struct FragmentConstants"));
    }

    fn validate(src: &str) -> Result<(), String> {
        let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .map(|_| ())
        .map_err(|e| e.emit_to_string(src))
    }

    /// Validates both shader types for every value of one dimension, holding all other
    /// dimensions at their default. Dimensions are assumed independent, so there is no need
    /// to test the Cartesian product.
    fn check_dimension<T: std::fmt::Debug + Copy>(
        values: impl IntoIterator<Item = T>,
        apply: impl Fn(&mut ShaderKey, T),
    ) {
        for v in values {
            let mut key = ShaderKey::default();
            apply(&mut key, v);
            for (name, src) in [
                ("fragment", shader_source_for(ShaderType::Fragment, key)),
                ("compute", shader_source_for(ShaderType::Compute, key)),
            ] {
                validate(&src).unwrap_or_else(|e| panic!("{name} {v:?} ({key:?}):\n{e}"));
            }
        }
    }

    #[test]
    fn default_key_validates() {
        check_dimension([()], |_, ()| {});
    }

    #[test]
    fn variants_validate() {
        use strum::IntoEnumIterator;
        check_dimension(ShaderVariant::iter(), |k, v| k.variant = v);
    }
}
