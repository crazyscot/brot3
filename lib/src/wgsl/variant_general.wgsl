// variant: general

fn mandelbrot_pixel(coord: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let pixel_spacing = 1.0 / max(1.0, constants.viewport_zoom * max(1.0, size.y));
    let complex_offset = (coord - 0.5 * size) * pixel_spacing;
    let c0 = complex_offset + constants.viewport_translate;
    let c = const_for_algorithm(c0);

    var z = vec2<f32>(0.0, 0.0);
    var prev_z : vec2<f32>;
    var iter: u32 = 0u;
    let max_iter = max(1u, constants.max_iter);
    var norm_sqr: f32;
    var prev_norm_sqr: f32;
    // BRIGHTNESS_STYLE == Modifier_Filaments => distance estimate is wanted
    var boundary = select(BoundaryClass_DontCare, BoundaryClass_Indeterminate, BRIGHTNESS_STYLE == Modifier_Filaments);
    let dist_est_power = POWER_F - 1.0;
    var dz_dist = vec2<f32>(0.0, 0.0);

    loop {
        z = pre_modify_point(z);
        prev_z = z;
        prev_norm_sqr = norm_sqr;
        z = c_powf(z, POWER_F);
        z = post_modify_point(z, iter);
        z = z + c;

        if boundary == BoundaryClass_Indeterminate {
            dz_dist = POWER_F * c_mul(c_powf(prev_z, dist_est_power), dz_dist) + vec2<f32>(1.0, 0.0);
            if any_inf(dz_dist) {
                boundary = BoundaryClass_VeryClose;
            }
        }

        iter = iter + 1u;
        norm_sqr = dot(z, z);
        if (iter >= max_iter) | (norm_sqr > ESCAPE_THRESHOLD_SQ) {
            break;
        }
    }

    if boundary == BoundaryClass_Indeterminate {
        boundary = distance_est_class(z, dz_dist, pixel_spacing, iter == max_iter);
    }

    let escaped = norm_sqr >= ESCAPE_THRESHOLD_SQ;
    if (!escaped) { // This early return seems to not affect performance noticeably.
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
    // TODO: Shader variant for real?
    log_term /= log2(POWER_F); // at power==2.0, this is a no-op

    let iter_fraction = 1.0 + ESCAPE_THRESHOLD_LOGLOG2 - log_term;

    if ((constants.flags.bits & FLAG_ITERATION_CULL) != 0u) {
        iter = cull_iterations(iter);
    }
    let angle = c_arg(prev_z);
    let result = PointResult(iter, iter_fraction, angle, prev_norm_sqr, boundary);

    return colour_pixel(result);
}
