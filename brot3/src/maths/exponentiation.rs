//! Exponentiation strategies for fractals, as a trait to allow monomorphisation and inlining
//!
//! (c) 2025-6 Ross Younger

#![allow(missing_docs)]

use num_traits::AsPrimitive as _;

use crate::Complex;

#[doc(hidden)]
pub trait Exponentiator: Copy + Clone {
    fn apply_to(self, z: Complex) -> Complex;
    fn apply_power_minus_1_to(self, z: Complex) -> Complex;
    /// For the function z := z^k + c, what is the real power k so that we can compute the
    /// derivative?
    fn power(self) -> f32;
    /// What is the log2 of the exponent?
    fn log2(self) -> f32;
}

macro_rules! unroll_int {
    ($pow:expr, $z:ident) => {
        match $pow {
            1 => $z,
            2 => $z * $z,
            3 => $z * $z * $z,
            4 => {
                let z2 = $z * $z;
                z2 * z2
            }
            5 => {
                let z2 = $z * $z;
                let z4 = z2 * z2;
                z4 * $z
            }
            6 => {
                let z2 = $z * $z;
                let z4 = z2 * z2;
                z4 * z2
            }
            _ => unreachable!(),
        }
    };
}

macro_rules! power_unrolled {
    ($pow:literal) => {
        paste::paste! {
            #[derive(Copy, Clone, Debug)]
            #[doc(hidden)]
            pub struct [<Power $pow>] {}
            impl Exponentiator for [<Power $pow>] {
                #[inline(always)]
                fn apply_to(self, z: Complex) -> Complex {
                    unroll_int!($pow, z)
                }
                #[inline(always)]
                fn apply_power_minus_1_to(self, z: Complex) -> Complex {
                    unroll_int!($pow - 1, z)
                }
                #[inline(always)]
                fn power(self) -> f32 {
                    // Cast with precision loss is OK here. Power is limited to 20.
                    $pow.as_()
                }
                #[inline(always)]
                fn log2(self) -> f32 {
                    self.power().log2()
                }
            }
        }
    };
}

macro_rules! int_powers {
    ($($pow:literal),+) => {
        $(power_unrolled!($pow);)+
    }
}

int_powers!(2, 3, 4, 5, 6);

/// Computes `|x + dx| - |x|` without subtracting nearly equal values.
/// Keep in step with `abs_delta()` in perturb.wgsl.
#[inline]
pub(crate) fn abs_delta(x: f32, dx: f32) -> f32 {
    if x >= 0.0 {
        if x + dx >= 0.0 { dx } else { -2.0 * x - dx }
    } else if x + dx <= 0.0 {
        -dx
    } else {
        2.0 * x + dx
    }
}

/// Computes `(z + dz)^n - z^n`, the heart of perturbation theory, without the catastrophic
/// cancellation of a direct subtraction. `n` must be at least 1.
///
/// This follows the square-and-multiply chain for `z^n`, carrying the difference
/// `D_k = (z + dz)^k - z^k` alongside `z^k`:
/// * `D_2k = D_k (2 z^k + D_k)`
/// * `D_(k+1) = D_k (z + dz) + z^k dz`
///
/// Keep in step with `power_delta()` in perturb.wgsl.
#[doc(hidden)]
#[inline]
#[must_use]
pub fn power_delta(z: Complex, dz: Complex, n: u32) -> Complex {
    let w = z + dz;
    let mut diff = dz;
    let mut zk = z;
    for bit in (0..n.ilog2()).rev() {
        diff = diff * (2.0 * zk + diff);
        zk = zk * zk;
        if n & (1 << bit) != 0 {
            diff = diff * w + zk * dz;
            zk *= z;
        }
    }
    diff
}

/// Computes the principal-branch difference `(z + dz)^p - z^p` for a real power.
///
/// Keep in step with `real_power_delta()` in perturb.wgsl.
#[doc(hidden)]
#[must_use]
pub(crate) fn real_power_delta(
    z: Complex,
    dz: Complex,
    p: f32,
    error: glam::Vec2,
    reference_power: Complex,
) -> Complex {
    let scale = z.re.abs().max(z.im.abs());
    let delta_scale = dz.re.abs().max(dz.im.abs());
    let pow = |v: Complex| v.powf(p).to_rectangular();
    let correct_side = |v: Complex| {
        if v.im == 0.0 {
            Complex::new(v.re, if error.y < 0.0 { -0.0 } else { 0.0 })
        } else {
            v
        }
    };
    if scale == 0.0 {
        return pow(dz);
    }
    if delta_scale > 0.25 * scale {
        return pow(correct_side(z + dz)) - reference_power;
    }

    // Scale before division to avoid underflow in |z|².
    let zs = z / scale;
    let ds = dz / scale;
    let q = ds * Complex::new(zs.re, -zs.im) / zs.abs_sq();
    // Keep all 32 terms here as a numerical reference for the shorter shader series.
    let mut term = q * p;
    let mut sum = term;
    for k in 2..=32 {
        #[allow(clippy::cast_precision_loss)]
        let k = k as f32;
        term = term * q * ((p - (k - 1.0)) / k);
        sum += term;
    }

    // The series follows the branch at z; correct it if the pixel crosses the cut.
    let negative = |v: f32, e: f32| v < 0.0 || (v == 0.0 && e < 0.0);
    let pixel_below = negative(z.im + dz.im, error.y);
    let reference_below = negative(z.im, error.y);
    let pixel_left = negative(z.re + dz.re, error.x);
    let crosses_down = pixel_left && !reference_below && pixel_below;
    let crosses_up = pixel_left && reference_below && !pixel_below;
    if crosses_down || crosses_up {
        let angle = std::f32::consts::TAU * p.fract() * if crosses_down { -1.0 } else { 1.0 };
        let (sin, cos) = angle.sin_cos();
        let phase = Complex::new(cos, sin);
        let phase_minus_one = Complex::new(-2.0 * (angle * 0.5).sin().powi(2), sin);
        return reference_power * (sum * phase + phase_minus_one);
    }
    reference_power * sum
}

/*
 * We used to have separate IntegerPower, RealPower and ComplexPower structs.
 * Integer benchmarked much slower than Real/ComplexPower on both CPU and GPU.
 * This appears to be because `powi` becomes a software loop, whereas RealPower uses hardware
 * powf instructions. RealPower benchmarked about the same as Complex, but there was no point in
 * keeping it separate.
 */

#[derive(Copy, Clone, Debug)]
#[doc(hidden)]
pub struct RealPower(pub f32);
impl Exponentiator for RealPower {
    #[inline]
    fn apply_to(self, z: Complex) -> Complex {
        z.powf(self.0).to_rectangular()
    }

    #[allow(clippy::float_cmp)]
    #[inline]
    fn apply_power_minus_1_to(self, z: Complex) -> Complex {
        z.powf(self.0 - 1.0).to_rectangular()
    }

    fn power(self) -> f32 {
        self.0
    }

    fn log2(self) -> f32 {
        self.0.log2()
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    #![allow(clippy::cognitive_complexity)]

    use crate::data::WgslEnum;
    use easy_cast::Conv as _;
    use float_eq::{assert_float_eq, float_ne};
    use pretty_assertions::assert_eq;

    use crate::{
        Complex,
        data::PushExponent,
        maths::{Exponentiator, Power2, Power3, Power4, RealPower},
    };

    #[test]
    #[allow(clippy::float_cmp)]
    fn abs_delta_handles_axis_crossings_and_tiny_offsets() {
        for (x, dx, expected) in [
            (2.0, 0.25, 0.25),
            (-2.0, 0.25, -0.25),
            (2.0, -3.0, -1.0),
            (-2.0, 3.0, -1.0),
            (0.0, -0.25, 0.25),
            (1.0, 1e-10, 1e-10),
            (-1.0, 1e-10, -1e-10),
        ] {
            assert_eq!(super::abs_delta(x, dx), expected, "{x} {dx}");
        }
    }

    macro_rules! assert_complex_eq {
        ($a:expr, $b:expr) => {
            assert_float_eq!($a.re, $b.re, abs <= 0.000_001);
            assert_float_eq!($a.im, $b.im, abs <= 0.000_001);
        };
    }
    macro_rules! assert_complex_ne {
        ($a:expr, $b:expr) => {
            assert!(
                float_ne!($a.re, $b.re, abs <= 0.000_001)
                    || float_ne!($a.im, $b.im, abs <= 0.000_001),
                "complexes are too close: {} vs {}",
                $a,
                $b
            );
        };
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn int_basics() {
        let z_two = Complex::ONE + Complex::ONE;
        macro_rules! expo_object {
            ($expo:expr,$alg:ty) => {{
                let expo = $expo;
                (expo.apply_to(z_two), expo.power(), expo.log2())
            }};
        }
        for i in 2..=7 {
            let (z, pow, log2) = crate::exponent_monomorph!(
                PushExponent {
                    typ: WgslEnum(crate::data::NumericType::Integer),
                    int: i,
                    ..Default::default()
                },
                expo_object,
                MandelbrotFamily
            );
            assert_eq!(pow, f32::conv(i));
            assert_eq!(log2, f32::conv(i).log2());
            assert_eq!(z.im, 0.0);
            assert_eq!(z.re, 2.0_f32.powi(i));
        }
    }

    #[test]
    fn power_delta_matches_direct_subtraction() {
        use abels_complex::Complex as C;
        let pow = |z: C<f64>, n| (1..n).fold(z, |acc, _| acc * z);
        let (z, dz) = (Complex::new(-0.7, 0.6), Complex::new(0.01, -0.02));
        let z64 = C::new(f64::from(z.re), f64::from(z.im));
        let w64 = z64 + C::new(f64::from(dz.re), f64::from(dz.im));
        for n in 1..=20 {
            let expected = pow(w64, n) - pow(z64, n);
            let actual = super::power_delta(z, dz, n);
            let error = (C::new(f64::from(actual.re), f64::from(actual.im)) - expected).abs();
            assert!(
                error <= expected.abs() * 1e-5,
                "n={n}: {actual} vs {expected}"
            );
        }
    }

    #[test]
    fn real_power_delta_matches_high_precision() {
        use crate::{BigComplexExt as _, CBig};

        for (z, dz, p) in [
            ((0.7, 0.6), (1e-10, -2e-10), 2.5),
            ((-1.0, 1e-10), (0.0, -2e-10), 2.5),
            ((-1.0, -1e-10), (0.0, 2e-10), 3.25),
            ((-1.0, 1e-10), (0.0, -2e-10), 2.000_000_2),
            ((-1.0, 0.0), (0.0, -1e-10), 2.5),
            ((0.0, 0.0), (0.3, -0.2), 2.5),
            ((0.5, 0.3), (-0.8, 0.1), 19.5),
            ((1.0, 0.2), (-0.25, 0.0), 19.5),
        ] {
            let z = Complex::new(z.0, z.1);
            let dz = Complex::new(dz.0, dz.1);
            let big = |v: Complex| {
                CBig::try_new(f64::from(v.re), f64::from(v.im))
                    .unwrap()
                    .with_min_precision(160)
            };
            let power = CBig::try_new(f64::from(p), 0.0)
                .unwrap()
                .with_min_precision(160);
            let bz = big(z);
            let bw = &bz + big(dz);
            let pow = |v: &CBig| {
                if v.is_zero() {
                    CBig::ZERO
                } else {
                    v.powf(&power)
                }
            };
            let expected_power = pow(&bz);
            let expected = (pow(&bw) - &expected_power).as_dvec2();
            let actual = super::real_power_delta(
                z,
                dz,
                p,
                glam::Vec2::ZERO,
                expected_power.as_vec2().into(),
            );
            let error =
                (glam::dvec2(f64::from(actual.re), f64::from(actual.im)) - expected).length();
            assert!(
                error <= expected.length().max(1e-30) * 2e-5,
                "z={z}, dz={dz}, p={p}: {actual} vs {expected:?} (error {error})"
            );
        }
    }

    #[test]
    fn real_power_delta_detects_rounded_cut_crossing() {
        let y = 1e-10_f32;
        let delta = super::real_power_delta(
            Complex::new(-1.0, y),
            Complex::new(0.0, -y),
            2.5,
            glam::vec2(0.0, -1.0),
            Complex::new(0.0, 1.0),
        );
        assert!(delta.im < -1.99, "{delta}");
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn real_basics() {
        let rp = RealPower(2.5);
        let z = Complex::new(1.0, 1.0);
        let z1 = rp.apply_to(z);
        assert_float_eq!(z1.re, -0.91018, abs <= 0.000_1);
        assert_float_eq!(z1.im, 2.19737, abs <= 0.000_1);
        assert_eq!(rp.power(), 2.5);
        assert_float_eq!(rp.log2(), 1.32192, abs <= 0.000_1);
    }

    #[test]
    fn complex_basics() {
        let ec = RealPower(2.0);
        let sc = Power2 {};

        let mut z = Complex::new(0., 1.);
        // Test that i^2 = -1 and that -1^2 = 1:
        for _ in 0..2 {
            let zc = ec.apply_to(z);
            let zsc = sc.apply_to(z);
            assert_complex_eq!(zc, zsc);
            assert_complex_ne!(z, zc);
            z = zc;
        }

        let z = crate::vec2(-0.75, 0.75).into();
        let zc = ec.apply_to(z);
        let zsc = sc.apply_to(z);
        println!("{zc}");
        assert_complex_eq!(zc, zsc);
    }

    #[test]
    fn apply_power_minus_1_to_power2() {
        let exp = Power2 {};
        let z = Complex::new(2.0, 0.0);
        let z_pow_minus_1 = exp.apply_power_minus_1_to(z);
        // 2^(2-1) = 2^1 = 2
        assert_complex_eq!(z_pow_minus_1, Complex::new(2.0, 0.0));
    }

    #[test]
    fn apply_power_minus_1_to_power3() {
        let exp = Power3 {};
        let z = Complex::new(2.0, 0.0);
        let z_pow_minus_1 = exp.apply_power_minus_1_to(z);
        // 2^(3-1) = 2^2 = 4
        assert_complex_eq!(z_pow_minus_1, Complex::new(4.0, 0.0));
    }

    #[test]
    fn apply_power_minus_1_to_real_power() {
        let exp = RealPower(3.5);
        let z = Complex::new(2.0, 0.0);
        let z_pow_minus_1 = exp.apply_power_minus_1_to(z);
        // 2^(3.5-1) = 2^2.5 ≈ 5.657
        let z_pow_2_5 = RealPower(2.5).apply_to(z);
        assert_complex_eq!(z_pow_minus_1, z_pow_2_5);
    }

    #[test]
    fn apply_power_minus_1_to_integer_powers() {
        let z = Complex::new(1.5, 0.0);

        let p2 = Power2 {};
        let p2_result = p2.apply_power_minus_1_to(z);
        assert_complex_eq!(p2_result, z); // 1.5^1

        let p3 = Power3 {};
        let p3_result = p3.apply_power_minus_1_to(z);
        let expected = z * z; // 1.5^2
        assert_complex_eq!(p3_result, expected);

        let p4 = Power4 {};
        let p4_result = p4.apply_power_minus_1_to(z);
        let expected = z * z * z; // 1.5^3
        assert_complex_eq!(p4_result, expected);
    }
}
