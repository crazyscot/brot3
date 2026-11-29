//! SPIR-V entrypoints (testing)
//!
//! (c) 2025-6 Ross Younger, with inspiration from earlier work by Abel <abel465@gmail.com>; see <https://github.com/abel465/mandelbrot>

use easy_cast::Cast as _;

use crate::{
    INSPECTOR_MARKER_SIZE, UVec3, Vec2, Vec3Swizzles as _, Vec4, Vec4Swizzles as _,
    data::{Flags, FragmentConstants},
    engine,
    util::{GridRefMut, PackedRgba8, RgbVec},
    vec2,
    wgsl::OverrideConstants,
};

/// SPIRV `fragment` entrypoint.
/// This does the iteration and rendering work.
pub(crate) fn main_fs(
    frag_coord: Vec4,
    constants: &FragmentConstants,
    override_consts: &OverrideConstants,
    perturbation_reference_points: &[Vec2],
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

    // Draw the inspector marker
    let dist = engine::new_york_distance(constants.inspector_point_pixel_address.into(), coord);
    let component = if dist < INSPECTOR_MARKER_SIZE * 0.667 {
        0.0
    } else {
        1.0
    };
    let inspector_colour = RgbVec(crate::Vec3::splat(component));

    #[allow(clippy::needless_bitwise_bool, reason = "saves a branch on spir-v")]
    let inspected =
        if constants.flags.contains(Flags::INSPECTOR_ACTIVE) & (dist < INSPECTOR_MARKER_SIZE) {
            inspector_colour
        } else {
            colour
        };

    *output = inspected.0.extend(1.0);
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use float_eq::assert_float_eq;

    use super::{PackedRgba8, RgbVec};
    use crate::{
        UVec2, Vec2, Vec3, Vec4,
        data::{Algorithm, Colourer, Flags, FragmentConstants, Palette, PushExponent},
        engine::new_york_distance,
        util::Size,
        uvec2, uvec3, vec2, vec3, vec4,
        wgsl::OverrideConstants,
    };

    const TEST_GRID_SIZE: UVec2 = uvec2(2560, 1440);

    fn test_frag_consts() -> FragmentConstants {
        FragmentConstants {
            flags: Flags::NEEDS_REITERATE.into(),
            viewport_zoom: 0.3,
            viewport_size: Size::new(1024, 1024),
            buffer_size: TEST_GRID_SIZE.into(),
            max_iter: 10,
            palette: Palette::default(),
            ..Default::default()
        }
    }

    #[test]
    fn an_inspector_calls() {
        let cases = &[
            // Centre of inspector is black, up to distance 6
            ((0.0, 0.0), (0.0, 0.0, 0.0)),
            ((5.0, 0.0), (0.0, 0.0, 0.0)),
            ((0.0, 5.0), (0.0, 0.0, 0.0)),
            ((5.0, 1.0), (0.0, 0.0, 0.0)),
            // 7 to 8 pixels out is white
            ((7.0, 0.0), (1.0, 1.0, 1.0)),
            ((8.0, 0.0), (1.0, 1.0, 1.0)),
            // 10 or more pixels out is unaltered
            ((9.0, 0.0), (0.0, 0.875, 0.875)),
        ];
        let mut empty = vec![]; // Complex

        for (point, expect_rgb) in cases {
            let mut res = Vec4::default();

            // Set up to inspect the pixel we're rendering
            let inspector = FragmentConstants {
                flags: (Flags::INSPECTOR_ACTIVE | Flags::NEEDS_REITERATE).into(),
                inspector_point_pixel_address: Vec2::from(*point).into(),
                ..test_frag_consts()
            };
            crate::render(
                vec4(0., 0., 0., 0.),
                &inspector,
                &OverrideConstants::default(),
                empty.as_mut(),
                &mut res,
            );
            let expected = Vec3::from(*expect_rgb).extend(1.0);
            assert!(
                res.abs_diff_eq(expected, 0.000_000_1),
                "mismatch for point {point:?}: {res} vs {expected}"
            );
        }
    }

    #[test]
    fn big_apple() {
        let cases = &[
            ((0.0f32, 0.0f32), (0.0f32, 0.0f32), 0.0),
            ((0.0, 0.0), (0.0, 1.0), 1.0),
            ((0.0, 0.0), (1.0, 0.0), 1.0),
            ((0.0, 0.0), (1.0, 1.0), 2.0),
        ];
        for (a, b, result) in cases {
            assert_float_eq!(
                new_york_distance(Vec2::from(*a), Vec2::from(*b)),
                result,
                ulps <= 4
            );
        }
    }
}
