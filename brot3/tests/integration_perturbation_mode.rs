#![allow(missing_docs)]

use std::f64::consts::TAU;

use brot3::{
    BigComplexExt as _, CBig,
    data::{Algorithm, Exponent, Flags, FragmentConstants, PushExponent, ReferencePoint},
    engine,
    shader::OverrideConstants,
    state::ViewportZoom,
};
use glam::{DVec2, Vec2, dvec2, vec2};

/// Sets up a render centred on the real axis, with its high-precision reference orbit
fn reference_at(re: f64, max_iter: u32) -> (FragmentConstants, Vec<ReferencePoint>) {
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &CBig::try_new(re, 0.0).unwrap(),
        OverrideConstants::default().algorithm,
        PushExponent::default(),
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
            PushExponent::default(),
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
fn integer_reference_orbits_handle_zero_and_periodic_points() {
    for algorithm in [
        Algorithm::Mandelbrot,
        Algorithm::Mandelbar,
        Algorithm::BurningShip,
    ] {
        for centre in [0.0, -1.0] {
            let mut points = vec![];
            engine::mandelbrot_perturbed_compute_reference_iters(
                &mut points,
                &CBig::try_new(centre, 0.0).unwrap(),
                algorithm,
                PushExponent::default(),
                4,
                128,
            );
            let expected = [0.0, centre, 0.0, centre, 0.0];
            assert_eq!(points.len(), expected.len());
            for (point, re) in points.iter().zip(expected) {
                assert_eq!(point.position, vec2(re, 0.0).into());
            }
        }
    }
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

/// A Misiurewicz point of `z^n + c`, i.e. a point on the boundary of the set with structure at
/// every scale: `z_2 = w z_1`, where `w` is an n'th root of unity, so `z_3 = z_2`.
fn boundary_point(n: i32) -> DVec2 {
    let omega = DVec2::from_angle(TAU / f64::from(n));
    let w = omega - DVec2::X;
    let k = f64::from(n - 1);
    DVec2::from_angle(w.to_angle() / k) * w.length().powf(1.0 / k)
}

#[test]
fn perturbed_integer_powers_match_direct_f64() {
    // Deep enough to need perturbation, but shallow enough for f64 to be a reliable reference
    const SPACING: f64 = 1e-10;
    const MAX_ITER: u32 = 1000;

    for n in [2, 3, 4, 7, 20] {
        let centre = boundary_point(n);
        let ovc = OverrideConstants {
            exponent: PushExponent::try_from(n).unwrap(),
            ..Default::default()
        };
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_new(centre.x, centre.y).unwrap(),
            ovc.algorithm,
            ovc.exponent,
            MAX_ITER,
            128,
        );
        let constants = FragmentConstants {
            flags: Flags::PERTURBATION_MODE.into(),
            max_iter: MAX_ITER,
            ..Default::default()
        };

        let direct = |c: DVec2| {
            let mut z = DVec2::ZERO;
            let mut iters = 0;
            while iters < MAX_ITER && z.length_squared() < 100.0 {
                z = (1..n).fold(z, |acc, _| acc.rotate(z)) + c;
                iters += 1;
            }
            iters
        };
        let mut counts = vec![];
        let mut mismatches = 0;
        for y in -10..10 {
            for x in -10..10 {
                #[allow(clippy::cast_possible_truncation)]
                let offset = (dvec2(f64::from(x) + 0.5, f64::from(y) + 0.5) * SPACING).as_vec2();
                let c = centre + offset.as_dvec2();
                let expected = direct(c);
                // Some pixels are so chaotic that even rounding errors change the answer.
                // Skip any which are not stable under a sub-pixel jitter.
                let jitter = SPACING * 1e-3;
                if [DVec2::X, DVec2::Y, DVec2::NEG_X, DVec2::NEG_Y]
                    .iter()
                    .any(|&d| direct(c + d * jitter) != expected)
                {
                    continue;
                }

                let result = engine::render(&constants, &ovc, offset, &points);
                let actual = if result.inside() {
                    MAX_ITER
                } else {
                    result.iters_whole()
                };
                mismatches += usize::from(actual != expected);
                counts.push(expected);
            }
        }
        println!("n={n}: {mismatches}/{} stable pixels differ", counts.len());
        assert!(
            counts.len() > 200 && counts.iter().any(|&i| i != counts[0]),
            "n={n}: featureless or unstable test area"
        );
        assert!(
            mismatches * 100 <= counts.len(),
            "n={n}: {mismatches}/{} stable pixels differ",
            counts.len()
        );
    }
}

#[test]
fn perturbed_real_powers_match_direct_f64() {
    const SPACING: f64 = 1e-9;
    const MAX_ITER: u32 = 400;
    for (power, centre) in [
        (2.1, dvec2(0.269_269_289_234_639_4, 0.529_049_436_424_238_3)),
        (2.5, dvec2(0.379_476_337_822_029, 0.745_579_799_433_183_5)),
        (
            3.25,
            dvec2(0.534_974_645_613_954_6, 1.127_435_182_228_517_8),
        ),
        (
            8.5,
            dvec2(0.385_878_069_680_794_36, 0.758_157_663_925_809_2),
        ),
        (
            19.5,
            dvec2(0.936_279_995_765_299_5, 0.087_908_134_959_018_89),
        ),
    ] {
        let exponent: PushExponent = Exponent::Real(power).into();
        let power = f64::from(power);
        let ovc = OverrideConstants {
            exponent,
            ..Default::default()
        };
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_new(centre.x, centre.y).unwrap(),
            ovc.algorithm,
            exponent,
            MAX_ITER,
            160,
        );
        let constants = FragmentConstants {
            flags: Flags::PERTURBATION_MODE.into(),
            max_iter: MAX_ITER,
            ..Default::default()
        };
        let direct = |c: DVec2| {
            let mut z = DVec2::ZERO;
            for iter in 1..=MAX_ITER {
                let r = z.length().powf(power);
                let theta = z.y.atan2(z.x) * power;
                z = dvec2(r * theta.cos(), r * theta.sin()) + c;
                if z.length_squared() >= 100.0 {
                    return iter;
                }
            }
            MAX_ITER
        };
        let (mut checked, mut mismatches, mut first, mut varied) = (0, 0, None, false);
        for y in -10..10 {
            for x in -10..10 {
                #[allow(clippy::cast_possible_truncation)]
                let offset = (dvec2(f64::from(x) + 0.5, f64::from(y) + 0.5) * SPACING).as_vec2();
                let c = centre + offset.as_dvec2();
                let expected = direct(c);
                if [DVec2::X, DVec2::Y, DVec2::NEG_X, DVec2::NEG_Y]
                    .iter()
                    .any(|&d| direct(c + d * SPACING * 1e-3) != expected)
                {
                    continue;
                }
                let result = engine::render(&constants, &ovc, offset, &points);
                let actual = if result.inside() {
                    MAX_ITER
                } else {
                    result.iters_whole()
                };
                mismatches += usize::from(actual != expected);
                varied |= first.is_some_and(|previous| previous != expected);
                first = Some(expected);
                checked += 1;
            }
        }
        assert!(
            checked > 200 && varied,
            "p={power}: {checked} stable pixels"
        );
        assert!(
            mismatches * 100 <= checked,
            "p={power}: {mismatches}/{checked} stable pixels differ"
        );
    }
}

fn direct_modified(algorithm: Algorithm, power: f64, c: DVec2, max_iter: u32) -> u32 {
    let mut z = DVec2::ZERO;
    for iter in 0..max_iter {
        if algorithm == Algorithm::BurningShip {
            z.x = z.x.abs();
        }
        if matches!(algorithm, Algorithm::BurningShip | Algorithm::BirdOfPrey) {
            z.y = z.y.abs();
        }
        let radius = z.length().powf(power);
        let angle = z.y.atan2(z.x) * power;
        z = radius * dvec2(angle.cos(), angle.sin());
        if algorithm == Algorithm::Celtic || (algorithm == Algorithm::Variant && iter % 2 == 1) {
            z.x = z.x.abs();
        }
        z += c;
        if z.length_squared() >= 100.0 {
            return iter + 1;
        }
    }
    max_iter
}

#[test]
fn perturbed_abs_algorithms_match_direct_f64() {
    const MAX_ITER: u32 = 200;
    for algorithm in [
        Algorithm::BurningShip,
        Algorithm::Celtic,
        Algorithm::Variant,
        Algorithm::BirdOfPrey,
    ] {
        let (deep_integer, deep_real) = match algorithm {
            Algorithm::BurningShip => (
                dvec2(0.424_385_554_842_840_6, 0.307_845_531_754_985_97),
                dvec2(-1.147_986_408_264_535, 0.010_823_661_127_288_123),
            ),
            Algorithm::Celtic => (
                dvec2(-0.883_270_150_908_475_5, -0.127_516_490_776_055_73),
                dvec2(0.361_704_653_322_294_4, -0.012_676_591_337_323_09),
            ),
            Algorithm::Variant => (
                dvec2(-0.908_965_447_674_521, -0.249_970_488_787_723_8),
                dvec2(0.410_946_077_667_767_9, 0.095_659_687_208_099_48),
            ),
            Algorithm::BirdOfPrey => (
                dvec2(-0.555_103_944_203_635_2, -0.042_517_748_224_125_726),
                dvec2(0.782_834_311_030_747_6, -0.867_481_934_285_957_9),
            ),
            _ => unreachable!(),
        };
        for (exponent, centre, spacing) in [
            (Exponent::Integer(2), dvec2(-2.0, 0.0), 1e-8),
            (Exponent::Integer(2), deep_integer, 1e-9),
            (Exponent::Integer(3), dvec2(-0.5, -0.4), 0.02),
            (Exponent::Real(2.0), dvec2(-2.0, 0.0), 1e-8),
            (Exponent::Real(2.5), dvec2(0.0, 1.0), 0.02),
            (Exponent::Real(2.5), deep_real, 1e-9),
        ] {
            let power = f64::from(f32::from(PushExponent::from(exponent)));
            let ovc = OverrideConstants {
                algorithm,
                exponent: exponent.into(),
                ..Default::default()
            };
            let mut points = vec![];
            engine::mandelbrot_perturbed_compute_reference_iters(
                &mut points,
                &CBig::try_from_dvec2(centre).unwrap(),
                algorithm,
                ovc.exponent,
                MAX_ITER,
                160,
            );
            let constants = FragmentConstants {
                flags: Flags::PERTURBATION_MODE.into(),
                max_iter: MAX_ITER,
                ..Default::default()
            };
            let direct = |c| direct_modified(algorithm, power, c, MAX_ITER);
            let (mut checked, mut mismatches, mut first, mut varied) = (0, 0, None, false);
            for y in -10..10 {
                for x in -10..10 {
                    #[allow(clippy::cast_possible_truncation)]
                    let offset =
                        (dvec2(f64::from(x) + 0.5, f64::from(y) + 0.5) * spacing).as_vec2();
                    let c = centre + offset.as_dvec2();
                    let expected = direct(c);
                    if [DVec2::X, DVec2::Y, DVec2::NEG_X, DVec2::NEG_Y]
                        .iter()
                        .any(|&d| direct(c + d * spacing * 1e-3) != expected)
                    {
                        continue;
                    }
                    let result = engine::render(&constants, &ovc, offset, &points);
                    let actual = if result.inside() {
                        MAX_ITER
                    } else {
                        result.iters_whole()
                    };
                    mismatches += usize::from(actual != expected);
                    varied |= first.is_some_and(|previous| previous != expected);
                    first = Some(expected);
                    checked += 1;
                }
            }
            assert!(
                checked > 200 && varied,
                "{algorithm:?} {exponent:?}: {checked} stable pixels"
            );
            assert!(
                mismatches * 100 <= checked,
                "{algorithm:?} {exponent:?}: {mismatches}/{checked} stable pixels differ"
            );
        }
    }
}

#[test]
fn variant_rebase_preserves_iteration_parity() {
    let centre = dvec2(-0.48, -1.2);
    let ovc = OverrideConstants {
        algorithm: Algorithm::Variant,
        ..Default::default()
    };
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &CBig::try_from_dvec2(centre).unwrap(),
        ovc.algorithm,
        ovc.exponent,
        100,
        128,
    );
    assert!(points.len() >= 4);
    points.truncate(4);
    let constants = FragmentConstants {
        flags: Flags::PERTURBATION_MODE.into(),
        max_iter: 6,
        ..Default::default()
    };
    for offset in [vec2(0.0, 0.0), vec2(0.01, -0.01), vec2(-0.01, 0.01)] {
        let c = centre + offset.as_dvec2();
        let mut z = DVec2::ZERO;
        for iter in 0..5 {
            z = z.rotate(z);
            if iter % 2 == 1 {
                z.x = z.x.abs();
            }
            z += c;
        }
        let result = engine::render(&constants, &ovc, offset, &points);
        assert!(
            (f64::from(result.radius_sqr()) - z.length_squared()).abs() < 1e-5,
            "{offset:?}: {result:?}, expected {z:?}"
        );
    }
}

#[test]
fn post_modified_reference_records_power_before_absolute_value() {
    for algorithm in [Algorithm::Celtic, Algorithm::Variant] {
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_new(0.25, 0.5).unwrap(),
            algorithm,
            Exponent::Integer(2).into(),
            3,
            128,
        );
        assert_eq!(Vec2::from(points[1].power), vec2(-0.1875, 0.25));
        assert_eq!(Vec2::from(points[2].position), vec2(0.4375, 0.75));
    }
}

#[test]
fn perturbed_mandelbar_matches_direct_f64() {
    const MAX_ITER: u32 = 200;
    for (exponent, centre, spacing) in [
        (Exponent::Integer(2), dvec2(-2.0, 0.0), 1e-8),
        (Exponent::Integer(3), dvec2(-0.5, 0.2), 0.01),
        (Exponent::Real(2.0), dvec2(-2.0, 0.0), 1e-8),
        (Exponent::Real(2.5), dvec2(-1.0, 0.0), 0.01),
    ] {
        let power = f64::from(f32::from(PushExponent::from(exponent)));
        let ovc = OverrideConstants {
            algorithm: Algorithm::Mandelbar,
            exponent: exponent.into(),
            ..Default::default()
        };
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_new(centre.x, centre.y).unwrap(),
            ovc.algorithm,
            ovc.exponent,
            MAX_ITER,
            160,
        );
        let constants = FragmentConstants {
            flags: Flags::PERTURBATION_MODE.into(),
            max_iter: MAX_ITER,
            ..Default::default()
        };
        let direct = |c: DVec2| {
            let mut z = DVec2::ZERO;
            for iter in 1..=MAX_ITER {
                let z_conj = dvec2(z.x, -z.y);
                let radius = z_conj.length().powf(power);
                let angle = z_conj.y.atan2(z_conj.x) * power;
                z = dvec2(radius * angle.cos(), radius * angle.sin()) + c;
                if z.length_squared() >= 100.0 {
                    return iter;
                }
            }
            MAX_ITER
        };
        let (mut checked, mut mismatches, mut first, mut varied) = (0, 0, None, false);
        for y in -10..10 {
            for x in -10..10 {
                #[allow(clippy::cast_possible_truncation)]
                let offset = (dvec2(f64::from(x) + 0.5, f64::from(y) + 0.5) * spacing).as_vec2();
                let c = centre + offset.as_dvec2();
                let expected = direct(c);
                if [DVec2::X, DVec2::Y, DVec2::NEG_X, DVec2::NEG_Y]
                    .iter()
                    .any(|&d| direct(c + d * spacing * 1e-3) != expected)
                {
                    continue;
                }
                let result = engine::render(&constants, &ovc, offset, &points);
                let actual = if result.inside() {
                    MAX_ITER
                } else {
                    result.iters_whole()
                };
                mismatches += usize::from(actual != expected);
                varied |= first.is_some_and(|previous| previous != expected);
                first = Some(expected);
                checked += 1;
            }
        }
        assert!(
            checked > 200 && varied,
            "{exponent:?}: {checked} stable pixels"
        );
        assert!(
            mismatches * 100 <= checked,
            "{exponent:?}: {mismatches}/{checked} stable pixels differ"
        );
    }
}

#[test]
fn real_integer_reference_records_power() {
    for algorithm in [Algorithm::Mandelbrot, Algorithm::Mandelbar] {
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_new(0.25, 0.5).unwrap(),
            algorithm,
            Exponent::Real(2.0).into(),
            3,
            128,
        );
        let expected = if algorithm == Algorithm::Mandelbar {
            vec2(-0.1875, -0.25)
        } else {
            vec2(-0.1875, 0.25)
        };
        assert_eq!(Vec2::from(points[1].power), expected);
    }
}

#[test]
fn mandelbar_real_power_crosses_branch_cut_with_rounded_reference() {
    let centre = CBig::try_new(-1.0, 1e-46).unwrap();
    let ovc = OverrideConstants {
        algorithm: Algorithm::Mandelbar,
        exponent: Exponent::Real(2.5).into(),
        ..Default::default()
    };
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &centre,
        ovc.algorithm,
        ovc.exponent,
        100,
        256,
    );
    assert_eq!(points[1].position.y, 0.0);
    assert_eq!(points[1].error.y, 1.0);
    let constants = FragmentConstants {
        flags: Flags::PERTURBATION_MODE.into(),
        max_iter: 100,
        ..Default::default()
    };
    for offset_y in [-1e-38_f32, 1e-38] {
        let c = dvec2(-1.0, 1e-46 + f64::from(offset_y));
        let mut z = DVec2::ZERO;
        let mut expected = 100;
        for iter in 1..=100 {
            let conjugate = dvec2(z.x, -z.y);
            let angle = conjugate.y.atan2(conjugate.x) * 2.5;
            z = conjugate.length().powf(2.5) * dvec2(angle.cos(), angle.sin()) + c;
            if z.length_squared() >= 100.0 {
                expected = iter;
                break;
            }
        }
        let result = engine::render(&constants, &ovc, vec2(0.0, offset_y), &points);
        let actual = if result.inside() {
            100
        } else {
            result.iters_whole()
        };
        assert_eq!(actual, expected, "offset={offset_y}, result={result:?}");
    }
}

#[test]
fn perturbed_mandeldrop_matches_direct_f64() {
    const MAX_ITER: u32 = 400;
    let inverse = |z: DVec2| dvec2(z.x, -z.y) / z.length_squared();
    for (exponent, reference_c) in [
        (Exponent::Integer(2), dvec2(-2.0, 0.0)),
        (Exponent::Integer(3), boundary_point(3)),
        (Exponent::Real(2.0), dvec2(-2.0, 0.0)),
        (
            Exponent::Real(2.5),
            dvec2(0.379_476_337_822_029, 0.745_579_799_433_183_5),
        ),
    ] {
        let centre = inverse(reference_c);
        let spacing = 1e-9;
        let power = f64::from(f32::from(PushExponent::from(exponent)));
        let ovc = OverrideConstants {
            algorithm: Algorithm::Mandeldrop,
            exponent: exponent.into(),
            ..Default::default()
        };
        let mut points = vec![];
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &CBig::try_from_dvec2(centre).unwrap(),
            ovc.algorithm,
            ovc.exponent,
            MAX_ITER,
            160,
        );
        let constants = FragmentConstants {
            flags: Flags::PERTURBATION_MODE.into(),
            viewport_translate: centre.as_vec2().into(),
            max_iter: MAX_ITER,
            ..Default::default()
        };
        let direct = |pixel: DVec2| {
            let c = inverse(pixel);
            let mut z = DVec2::ZERO;
            for iter in 1..=MAX_ITER {
                let angle = z.y.atan2(z.x) * power;
                z = z.length().powf(power) * dvec2(angle.cos(), angle.sin()) + c;
                if z.length_squared() >= 100.0 {
                    return iter;
                }
            }
            MAX_ITER
        };
        let (mut checked, mut mismatches, mut first, mut varied) = (0, 0, None, false);
        for y in -10..10 {
            for x in -10..10 {
                #[allow(clippy::cast_possible_truncation)]
                let offset = (dvec2(f64::from(x) + 0.5, f64::from(y) + 0.5) * spacing).as_vec2();
                let pixel = centre + offset.as_dvec2();
                let expected = direct(pixel);
                if [DVec2::X, DVec2::Y, DVec2::NEG_X, DVec2::NEG_Y]
                    .iter()
                    .any(|&d| direct(pixel + d * spacing * 1e-3) != expected)
                {
                    continue;
                }
                let result = engine::render(&constants, &ovc, offset, &points);
                let actual = if result.inside() {
                    MAX_ITER
                } else {
                    result.iters_whole()
                };
                mismatches += usize::from(actual != expected);
                varied |= first.is_some_and(|previous| previous != expected);
                first = Some(expected);
                checked += 1;
            }
        }
        assert!(
            checked > 200 && varied,
            "{exponent:?}: {checked} stable pixels"
        );
        assert!(
            mismatches * 100 <= checked,
            "{exponent:?}: {mismatches}/{checked} stable pixels differ"
        );
    }
}

#[test]
fn mandeldrop_reference_at_pole_uses_direct_iteration() {
    let ovc = OverrideConstants {
        algorithm: Algorithm::Mandeldrop,
        ..Default::default()
    };
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &CBig::try_new(0.0, 0.0).unwrap(),
        ovc.algorithm,
        ovc.exponent,
        100,
        128,
    );
    assert_eq!(points.len(), 1);
    let mut constants = FragmentConstants {
        max_iter: 100,
        ..Default::default()
    };
    for offset in [vec2(0.0, 0.0), vec2(-0.5, 0.0), vec2(0.3, 0.4)] {
        constants.flags = Flags::empty().into();
        let direct = engine::render(&constants, &ovc, offset, &points);
        constants.flags = Flags::PERTURBATION_MODE.into();
        let perturbed = engine::render(&constants, &ovc, offset, &points);
        assert_eq!(perturbed.iters_whole(), direct.iters_whole(), "{offset:?}");
    }
}

#[test]
fn mandeldrop_far_pixels_use_direct_iteration() {
    let ovc = OverrideConstants {
        algorithm: Algorithm::Mandeldrop,
        ..Default::default()
    };
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &CBig::try_new(0.25, 0.0).unwrap(),
        ovc.algorithm,
        ovc.exponent,
        100,
        128,
    );
    let mut constants = FragmentConstants {
        viewport_translate: vec2(0.25, 0.0).into(),
        max_iter: 100,
        ..Default::default()
    };
    for offset in [vec2(-0.25, 0.0), vec2(-0.75, 0.0), vec2(0.25, 0.2)] {
        constants.flags = Flags::empty().into();
        let direct = engine::render(&constants, &ovc, offset, &points);
        constants.flags = Flags::PERTURBATION_MODE.into();
        let perturbed = engine::render(&constants, &ovc, offset, &points);
        assert_eq!(perturbed.iters_whole(), direct.iters_whole(), "{offset:?}");
        if !direct.inside() {
            assert_eq!(
                perturbed.iters_fraction(),
                direct.iters_fraction(),
                "{offset:?}"
            );
        }
    }
}

#[test]
fn real_reference_records_rounding_direction() {
    #![allow(clippy::cast_possible_truncation)]
    let y = f64::from(1e-10_f32);
    let centre = CBig::try_new(-1.0, y).unwrap().with_min_precision(160)
        + CBig::try_new(0.0, 1e-20).unwrap().with_min_precision(160);
    let mut points = vec![];
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &centre,
        OverrideConstants::default().algorithm,
        Exponent::Real(2.5).into(),
        3,
        160,
    );
    assert_eq!(points[1].position.y, y as f32);
    assert_eq!(points[1].error.y, 1.0);
    assert!(points[2].position.is_finite());
}

#[test]
fn real_reference_handles_zero_and_large_centres() {
    let mut points = vec![];
    let exponent = Exponent::Real(2.5).into();
    for (centre, max_iter) in [
        (CBig::try_new(0.0, 0.0).unwrap(), 3),
        (CBig::try_new(1e100, 0.0).unwrap(), 3),
    ] {
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut points,
            &centre,
            OverrideConstants::default().algorithm,
            exponent,
            max_iter,
            160,
        );
        assert!(points.len() > 1);
    }
    assert!(points[1].position.x.is_infinite());
    assert_eq!(points[1].error.x, -1.0);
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
