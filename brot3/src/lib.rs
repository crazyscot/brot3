//! Fractal engine, state, shader assembly, and application entrypoint.

#![cfg_attr(all(coverage_nightly, test), feature(coverage_attribute))]

// //! ## Feature flags
// #![doc = document_features::document_features!()]

#[allow(clippy::single_component_path_imports, reason = "used by macros")]
pub(crate) use easy_cast;
/// Local glam re-exports for convenience
pub(crate) use glam::{
    DVec2, UVec2, UVec3, Vec2, Vec3, Vec3Swizzles, Vec4, Vec4Swizzles, dvec2, f32, uvec2, uvec3,
    vec2, vec3, vec4,
};

pub mod app;
#[macro_use]
mod bignum;

pub mod data;
pub mod engine;
pub mod maths;
pub mod shader;
pub mod state;
pub mod util;

#[cfg(feature = "ui")]
pub(crate) use state::dynfmt::dynfmt;

// Items used by integration tests
#[doc(hidden)]
pub use self::{
    app::{compute::ComputeController, main, write_png},
    bignum::BigComplexExt,
};
#[doc(hidden)]
pub use dashu_cmplx::CBig;

use crate::{
    data::{FragmentConstants, ReferencePoint},
    shader::OverrideConstants,
};

/// Complex type used throughout the engine and application
pub type Complex = abels_complex::Complex<f32>;

/// Size of the inspector marker diamond in pixels
const INSPECTOR_MARKER_SIZE: f32 = 9.;

#[doc(hidden)]
const ESCAPE_THRESHOLD: f32 = 10.0;
const ESCAPE_THRESHOLD_SQ: f32 = ESCAPE_THRESHOLD * ESCAPE_THRESHOLD;
const ESCAPE_THRESHOLD_LOGLOG2: f32 = 1.732_020_9; // ESCAPE_THRESHOLD.log2().log2(); alas, log2 isn't a const fn at the moment.

/// SPIRV `fragment` entrypoint.
/// This does the iteration and rendering work.
pub(crate) fn render(
    frag_coord: Vec4,

    constants: &FragmentConstants,
    override_consts: &OverrideConstants,

    perturbation_reference_points: &[ReferencePoint],
    output: &mut Vec4,
) {
    engine::entrypoints::main_fs(
        frag_coord,
        constants,
        override_consts,
        perturbation_reference_points,
        output,
    );
}

/// Number of threads per workgroup for the compute shader
const COMPUTE_SHADER_THREADS: UVec3 = uvec3(16, 8, 1);
