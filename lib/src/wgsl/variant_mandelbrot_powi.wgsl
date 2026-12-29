// shader variant: mandelbrot_powi
// this is the integer power shader path

const LOG2_LUT = array<f32, 21>(
    0.0,
    0.0,
    1.0,
    1.5849625,
    2.0,
    2.321928,
    2.5849625,
    2.807355,
    3.0,
    3.169925,
    3.321928,
    3.4594316,
    3.5849625,
    3.7004397,
    3.807355,
    3.9068906,
    4.0,
    4.0874628,
    4.169925,
    4.2479275,
    4.321928
);

fn mandelbrot_pixel(coord: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let pixel_spacing = 1.0 / max(1.0, constants.viewport_zoom * max(1.0, size.y));
    let complex_offset = (coord - 0.5 * size) * pixel_spacing;
    let c0 = complex_offset + constants.viewport_translate;
    let c = const_for_algorithm(c0);
    var z = vec2<f32>(0.0, 0.0);
    var prev_z: vec2<f32>;
    var iter: u32 = 0u;
    let max_iter = max(1u, constants.max_iter);
    var norm_sqr: f32;
    var prev_norm_sqr: f32;
    // BRIGHTNESS_STYLE == Modifier_Filaments => distance estimate is wanted
    var boundary = select(BoundaryClass_DontCare, BoundaryClass_Indeterminate, BRIGHTNESS_STYLE == Modifier_Filaments);
    let dist_est_power = POWER_I - 1;
    var dz_dist = vec2<f32>(0.0, 0.0);


    // This block applies to pow=2 & standard Mandelbrot only
    if (ALGORITHM == Algorithm_Mandelbrot && POWER_I == 2) {
        // SHORT CUT: Points within the cardioid or period-2 bulb.
        let cr14 = c.x - 0.25;
        let im2 = c.y * c.y;
        let q = cr14 * cr14 + im2;
        let cr1 = c.x + 1.0;
        if ((q * (q + cr14) <= 0.25 * im2) | (cr1 * cr1 + im2 < 0.0625)) {
            return vec3<f32>(0.0, 0.0, 0.0);
        }
    }
    loop {
        z = pre_modify_point(z);
        prev_z = z;
        prev_norm_sqr = norm_sqr;
        z = c_powi(z, POWER_I);
        z = post_modify_point(z, iter);
        z = z + c;

        if boundary == BoundaryClass_Indeterminate {
            dz_dist = POWER_F * c_mul(c_powi(prev_z, dist_est_power), dz_dist) + vec2<f32>(1.0, 0.0);
            if (any_inf(dz_dist)) {
                boundary = BoundaryClass_VeryClose;
            }
        }
        iter = iter + 1u;
        norm_sqr = dot(z, z);
        if ((iter >= max_iter) | (norm_sqr > ESCAPE_THRESHOLD_SQ)) {
            break;
        }
    }
    if boundary == BoundaryClass_Indeterminate {
        boundary = distance_est_class(z, dz_dist, pixel_spacing, iter == max_iter);
    }
    let escaped = norm_sqr >= ESCAPE_THRESHOLD_SQ;
    if (!escaped) {
        // This early return seems to not affect performance noticeably.
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    // Fractional escape count: See http://linas.org/art-gallery/escape/escape.html
    // The log(exponent) term is necessary for powers other than 2.
    // Note that the log of the exponent is not allowed to be 0 or subnormal (we divide by
    // it below), so we special case those regions.
    // For points that escape immediately, the log-log term is negative, and the escape
    // count is very close to 1.0. This can cause precision issues and even NaNs when we
    // divide by the exponent log2 below.
    // If we move to a branchless style, clamp norm_sqr to 1.000001 here.
    // take two logs, avoiding NaN.
    // by the logarithm of a power law,
    // z.norm().log() === z.norm_sqr().log() * 0.5
    var log_term = log2(log2(norm_sqr) * 0.5);
    if (POWER_I <= 20) {
        log_term /= LOG2_LUT[POWER_I];
    } else {
        log_term /= log2(f32(POWER_I));
    }
    let iter_fraction = 1.0 + ESCAPE_THRESHOLD_LOGLOG2 - log_term;
    if ((constants.flags.bits & FLAG_ITERATION_CULL) != 0u) {
        iter = cull_iterations(iter);
    }
    let angle = c_arg(prev_z);
    let result = PointResult(iter, iter_fraction, angle, prev_norm_sqr, boundary);
    return colour_pixel(result);
}
