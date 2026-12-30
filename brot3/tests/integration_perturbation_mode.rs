#![allow(missing_docs)]

use brot3::{
    BigComplexExt as _, CBig,
    data::{Flags, FragmentConstants},
    engine,
    shader::OverrideConstants,
    state::ViewportZoom,
};
use glam::{Vec2, vec2};

/// Sets up a render centred on the real axis, with its high-precision reference orbit
fn reference_at(re: f64, max_iter: u32) -> (FragmentConstants, Vec<Vec2>) {
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &CBig::try_new(re, 0.0).unwrap(),
        OverrideConstants::default().algorithm,
        max_iter,
        128,
    );
    #[allow(clippy::cast_possible_truncation)]
    let constants = FragmentConstants {
        viewport_translate: vec2(re as f32, 0.0).into(),
        max_iter,
        ..Default::default()
    };
    (constants, points)
}

#[test]
fn reference_orbit_does_not_depend_on_centre_precision() {
    // Short binary fractions carry very few bits, as they do when loaded from a save file
    let orbit = |centre: &CBig| {
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            centre,
            OverrideConstants::default().algorithm,
            50,
            128,
        );
        points
    };
    let exact = CBig::try_new(-0.75, 0.125).unwrap();
    let low_precision = CBig::from_str_b3("-0.75 + 0.125i").unwrap();

    assert_eq!(orbit(&low_precision), orbit(&exact));
}

#[test]
fn cardioid_shortcut_not_applied_in_perturbation_mode() {
    // Just outside the cardioid cusp, but rounds to a point inside it in f32
    let (mut constants, points) = reference_at(0.25 + 1e-8, 100_000);
    constants.flags = Flags::PERTURBATION_MODE.into();

    let result = engine::render(
        &constants,
        &OverrideConstants::default(),
        Vec2::ZERO,
        &points,
    );

    assert!(!result.inside(), "{result:?}");
}

#[test]
fn perturbed_pixel_outlasting_reference_matches_direct() {
    // The reference escapes one iteration before this pixel does
    let (mut constants, points) = reference_at(0.5, 1000);
    let ovc = OverrideConstants::default();
    let offset = vec2(-0.00225, 0.0);

    let direct = engine::render(&constants, &ovc, offset, &points);
    constants.flags = Flags::PERTURBATION_MODE.into();
    let perturbed = engine::render(&constants, &ovc, offset, &points);

    assert_eq!(
        perturbed.iters_whole(),
        direct.iters_whole(),
        "perturbed={perturbed:?} direct={direct:?}"
    );
}

#[test]
fn perturbation_mode_required_at_high_zoom() {
    let zoom = ViewportZoom::from(1e10_f32);
    assert!(
        zoom.requires_perturbation_mode(),
        "Perturbation mode should be required at 1e10 zoom"
    );
}

#[test]
fn perturbation_mode_not_required_at_low_zoom() {
    let zoom = ViewportZoom::from(1.0_f32);
    assert!(
        !zoom.requires_perturbation_mode(),
        "Perturbation mode should not be required at 1.0 zoom"
    );
}

#[test]
fn perturbation_mode_threshold_boundary() {
    #![allow(clippy::cast_possible_truncation)]
    // Test boundary around the perturbation mode threshold (1.0e4)
    let zoom_values = vec![
        (1.0, false),
        (10.0, false),
        (100.0, false),
        (1000.0, false),
        (1e4 - 1.0, false),
        (1e4, false),      // Exactly at boundary
        (1e4 + 1.0, true), // Just above boundary
        (1e10, true),
    ];

    for (zoom, should_require_perturbation) in zoom_values {
        let vz = ViewportZoom::from(zoom as f32);
        let requires = vz.requires_perturbation_mode();

        assert_eq!(
            requires, should_require_perturbation,
            "Zoom {zoom} should require perturbation={should_require_perturbation}",
        );
    }
}

#[test]
fn viewport_zoom_clamp_respects_perturbation_mode() {
    let high_zoom = ViewportZoom::from(1e10_f32);

    // Without perturbation mode, should clamp to MAX_ZOOM_STANDARD
    let clamped_standard = high_zoom.clamp_to_mode(false);
    assert!(
        !clamped_standard.requires_perturbation_mode(),
        "Clamped zoom without perturbation mode should not require perturbation"
    );

    // With perturbation mode, should keep high zoom
    let clamped_perturb = high_zoom.clamp_to_mode(true);
    assert!(
        clamped_perturb.requires_perturbation_mode(),
        "Clamped zoom with perturbation mode should require perturbation"
    );
}
