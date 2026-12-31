//! SPIR-V entrypoints (testing)
//!
//! (c) 2025-6 Ross Younger, with inspiration from earlier work by Abel <abel465@gmail.com>; see <https://github.com/abel465/mandelbrot>

use easy_cast::Cast as _;

use crate::{
    UVec3, Vec3Swizzles as _, Vec4, Vec4Swizzles as _,
    data::{Flags, FragmentConstants, ReferencePoint},
    engine,
    shader::OverrideConstants,
    util::{GridRefMut, PackedRgba8, RgbVec},
    vec2,
};

/// SPIRV `fragment` entrypoint.
/// This does the iteration and rendering work.
pub(crate) fn main_fs(
    frag_coord: Vec4,
    constants: &FragmentConstants,
    override_consts: &OverrideConstants,
    perturbation_reference_points: &[ReferencePoint],
    output: &mut Vec4,
) {
    // window-relative coords (0,W) x (0,H) (they might be half pixels e.g. 0.5 to 1023.5); we
    // ignore depth & 1/w
    let coord = frag_coord.xy();

    // viewport pixel size e.g. 1920x1080
    let size = constants.viewport_size.as_vec2();
    let pixel_spacing = constants.pixel_spacing();

    // convert pixel coordinates to complex units such that (0,0) is at the centre of the viewport
    let complex_offset = (coord - 0.5 * size) * pixel_spacing;

    let render_data = engine::render(
        constants,
        override_consts,
        complex_offset,
        perturbation_reference_points,
    );

    let colour = engine::colour_data(render_data, constants, override_consts);

    *output = colour.0.extend(1.0);
}
