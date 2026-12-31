// Perturbation step for deep zooms (Mandelbrot and Mandelbar).
// Keep in step with mandelbrot_perturbed_iterate_algorithm() in engine/fractal.rs.

// The zero value is the correct starting state, as reference_points[0] is always zero.
struct Orbit {
    dz: ComplexF32,
    ref_z: ComplexF32,
    ref_error: ComplexF32,
    ref_power: ComplexF32,
    ref_iter: u32,
};

// Computes (z + dz)^n - z^n without the catastrophic cancellation of a direct subtraction.
// This follows the square-and-multiply chain for z^n, carrying the difference
// D_k = (z + dz)^k - z^k alongside z^k:
//   D_2k = D_k (2 z^k + D_k)
//   D_(k+1) = D_k (z + dz) + z^k dz
// Keep in step with power_delta() in maths/exponentiation.rs.
fn power_delta(z: ComplexF32, dz: ComplexF32, n: u32) -> ComplexF32 {
    let w = z + dz;
    var diff = dz;
    var zk = z;
    var bit = (1u << firstLeadingBit(n)) >> 1u;
    while (bit != 0u) {
        diff = c_mul(diff, 2.0 * zk + diff);
        zk = c_sqr(zk);
        if ((n & bit) != 0u) {
            diff = c_mul(diff, w) + c_mul(zk, dz);
            zk = c_mul(zk, z);
        }
        bit >>= 1u;
    }
    return diff;
}

// Keep in step with real_power_delta() in maths/exponentiation.rs.
fn real_pow_with_side(z: ComplexF32, error: ComplexF32, p: f32) -> ComplexF32 {
    if (z.x < 0.0 && z.y == 0.0) {
        let theta = select(PI, -PI, error.y < 0.0) * p;
        return pow(dot(z, z), 0.5 * p) * vec2<f32>(cos(theta), sin(theta));
    }
    return c_powf(z, p);
}

fn next_binomial_term(term: ComplexF32, q: ComplexF32, p: f32, k: u32) -> ComplexF32 {
    let kf = f32(k);
    return c_mul(term, q) * ((p - (kf - 1.0)) / kf);
}

fn real_power_series(q: ComplexF32, p: f32) -> ComplexF32 {
    var term = q * p;
    var sum = term;
    // For 2 <= p <= 20 and |q| <= 3/8, the omitted tail is below 4e-9 * |q|.
    for (var k = 2u; k <= PERTURB_SERIES_TERMS; k++) {
        term = next_binomial_term(term, q, p, k);
        sum += term;
    }
    // The infinity-norm cutoff can round up for subnormal values. Retain the original
    // 32-term calculation if q is outside a conservative margin of the bound.
    if (!(dot(q, q) <= 0.1369)) {
        for (var k = PERTURB_SERIES_TERMS + 1u; k <= 32u; k++) {
            term = next_binomial_term(term, q, p, k);
            sum += term;
        }
    }
    return sum;
}

fn real_power_delta(z: ComplexF32, dz: ComplexF32, p: f32, error: ComplexF32, reference_power: ComplexF32) -> ComplexF32 {
    let scale = max(abs(z.x), abs(z.y));
    let delta_scale = max(abs(dz.x), abs(dz.y));
    if (scale == 0.0) {
        return c_powf(dz, p);
    }
    if (delta_scale > 0.25 * scale) {
        return real_pow_with_side(z + dz, error, p) - reference_power;
    }
    let zs = z / scale;
    let ds = dz / scale;
    let q = c_mul(ds, c_conj(zs)) / dot(zs, zs);
    let sum = real_power_series(q, p);
    let pixel_im = z.y + dz.y;
    let pixel_re = z.x + dz.x;
    let pixel_left = pixel_re < 0.0 || (pixel_re == 0.0 && error.x < 0.0);
    let pixel_below = pixel_im < 0.0 || (pixel_im == 0.0 && error.y < 0.0);
    let reference_below = z.y < 0.0 || (z.y == 0.0 && error.y < 0.0);
    let crosses_down = pixel_left && !reference_below && pixel_below;
    let crosses_up = pixel_left && reference_below && !pixel_below;
    if (crosses_down || crosses_up) {
        let direction = select(1.0, -1.0, crosses_down);
        let angle = TAU * fract(p) * direction;
        let phase = vec2<f32>(cos(angle), sin(angle));
        let half_sin = sin(angle * 0.5);
        let phase_minus_one = vec2<f32>(-2.0 * half_sin * half_sin, phase.y);
        return c_mul(reference_power, c_mul(sum, phase) + phase_minus_one);
    }
    return c_mul(reference_power, sum);
}

// Advances the orbit by one iteration, returning the new (full) value of z.
// dc is the offset of this pixel from the reference point.
fn perturb_step(orbit: ptr<function, Orbit>, dc: ComplexF32) -> ComplexF32 {
    var ref_z = (*orbit).ref_z;
    var dz = (*orbit).dz;
    var ref_error = (*orbit).ref_error;
    if (ALGORITHM == Algorithm_Mandelbar) {
        ref_z = c_conj(ref_z);
        dz = c_conj(dz);
        ref_error = c_conj(ref_error);
    }
    // ref_power was computed from the already-conjugated high-precision reference.
    var delta: ComplexF32;
    if (INTEGER_POWER) {
        delta = power_delta(ref_z, dz, POWER_I);
    } else {
        delta = real_power_delta(ref_z, dz, POWER_F, ref_error, (*orbit).ref_power);
    }
    let next_dz = delta + dc;

    // dz is now relative to the next reference point, so we must rebase upon reaching the end
    // of the orbit, while there is still a point to add it to.
    let next = (*orbit).ref_iter + 1u;
    let at_end = next + 1u >= constants.ref_len;
    ref_z = ComplexF32();
    ref_error = ComplexF32();
    var ref_power = ComplexF32();
    // The guard only applies to degenerate orbits of fewer than two points.
    if (next < constants.ref_len) {
        let ref_point = reference_points[next];
        ref_z = ref_point.position;
        ref_error = ref_point.error;
        ref_power = ref_point.power;
    }
    let z = ref_z + next_dz;

    if ((c_abs2(z) < c_abs2(next_dz)) | at_end) {
        *orbit = Orbit(z, ComplexF32(), ComplexF32(), ComplexF32(), 0u);
    } else {
        *orbit = Orbit(next_dz, ref_z, ref_error, ref_power, next);
    }
    return z;
}
