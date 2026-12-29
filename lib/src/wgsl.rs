//! Runtime WGSL assembly for the UI path.
//!
//! The shader is intentionally assembled from small, reusable fragments so the runtime path can
//! switch between a small set of variant kernels without maintaining a monolithic source string.

use std::borrow::Cow;

use brot3_idl::{Algorithm, Colourer, Modifier, PushExponent};
use log::debug;

use crate::ui::{ShaderKey, ShaderVariant, UiState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::Display)]
#[allow(missing_docs)]
pub enum ShaderType {
    Compute,
    Fragment,
}

const COMMON: &str = include_str!("wgsl/common.wgsl");
const MAIN_FS: &str = include_str!("wgsl/main_fs.wgsl");
const MAIN_CS: &str = include_str!("wgsl/main_cs.wgsl");
const COLOUR_SHARED: &str = include_str!("wgsl/colour.wgsl");
const COMPLEX_SHARED: &str = include_str!("wgsl/complex.wgsl");

// Variants may become templated at some point with mods for different fractal types
const VARIANT_GENERAL: &str = include_str!("wgsl/variant_general.wgsl");
const VARIANT_MANDELBROT_POWI: &str = include_str!("wgsl/variant_mandelbrot_powi.wgsl");
const VARIANT_MANDELBROT_POW2_DEEP: &str = include_str!("wgsl/variant_mandelbrot_powi.wgsl"); // TODO: becomes mandelbrot_pow2_deep.wgsl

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
        ShaderVariant::General => VARIANT_GENERAL,
        ShaderVariant::MandelbrotPowInt => VARIANT_MANDELBROT_POWI,
        ShaderVariant::MandelbrotPow2Deep => VARIANT_MANDELBROT_POW2_DEEP,
    };

    [
        "\n",
        &brot3_idl::ALL_WGSL,
        "\n",
        COMMON,
        "\n",
        type_fragment,
        "\n",
        COLOUR_SHARED,
        "\n",
        COMPLEX_SHARED,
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
    pub const POWER_I: &'static str = "POWER_I";
    pub const POWER_F: &'static str = "POWER_F";
    pub const COLOURER: &'static str = "COLOURER";
    pub const SMOOTH_COLOURING: &'static str = "SMOOTH_COLOURING";
    pub const BRIGHTNESS_STYLE: &'static str = "BRIGHTNESS_STYLE";
    pub const ALGORITHM: &'static str = "ALGORITHM";

    #[must_use]
    pub fn borrowed(&self) -> Cow<'_, [ShaderConst]> {
        Cow::Borrowed(&self.constants)
    }

    pub fn update(&mut self, from: &UiState) {
        self.constants[0].1 = f32::from(from.exponent).into();
        self.constants[1].1 = f32::from(from.exponent).into();
        self.constants[2].1 = from.palette.colourer.into();
        self.constants[3].1 = f64::from(u32::from(from.palette.smooth_colour));
        self.constants[4].1 = from.palette.brightness_style.into();
        self.constants[5].1 = from.algorithm.into();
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
                (Self::POWER_I, 2.0),
                (Self::POWER_F, 2.0),
                (Self::COLOURER, Colourer::Neon2.into()),
                (Self::SMOOTH_COLOURING, u32::from(true).into()),
                (Self::BRIGHTNESS_STYLE, Modifier::Standard.into()),
                (Self::ALGORITHM, Algorithm::Mandelbrot.into()),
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
        constants.update(state);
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

    #[test]
    fn test_fragment_shader() {
        let shader = shader_source_for(
            ShaderType::Fragment,
            ShaderKey {
                variant: ShaderVariant::General,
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
                variant: ShaderVariant::General,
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
