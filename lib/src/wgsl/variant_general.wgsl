// variant: general

fn mandelbrot_pixel(coord: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let pixel_spacing = 1.0 / max(1.0, constants.viewport_zoom * max(1.0, size.y));
    let complex_offset = (coord - 0.5 * size) * pixel_spacing;
    let c = complex_offset + constants.viewport_translate;

    var z = vec2<f32>(0.0, 0.0);
    var iter: u32 = 0u;
    let max_iter = max(1u, constants.max_iter);
    var norm_sqr: f32;

    let power_f: f32 = select(constants.exponent.real, f32(constants.exponent.int), constants.exponent.typ == NumericType_Integer);

    loop {
        // TODO: Efficient int powers? Shader variant for real?
        z = c_powf(z, power_f) + c;

        iter = iter + 1u;
        norm_sqr = dot(z, z);
        if (iter >= max_iter) | (norm_sqr > ESCAPE_THRESHOLD_SQ) {
            break;
        }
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
    log_term /= log2(power_f); // at power==2.0, this is a no-op

    let iter_fraction = 1.0 + ESCAPE_THRESHOLD_LOGLOG2 - log_term;

    if ((constants.flags.bits & FLAG_ITERATION_CULL) != 0u) {
        iter = cull_iterations(iter);
    }
    var result = PointResult(iter, iter_fraction, 0.0, 0.0, BoundaryClass_Indeterminate);

    return colour_pixel(result);
}
