
fn factor_for(style: u32, data: PointResult) -> f32 {
    switch style {
        case Modifier_Standard: {
            return 1.0;
        }
        case Modifier_Filaments: {
            return select(0.1, 1.0, data.boundary == BoundaryClass_NotClose);
        }
        case Modifier_FinalAngle: {
            return data.angle / TAU + 0.5;
        }
        case Modifier_FinalRadius: {
            return data.radius_sqr / ESCAPE_THRESHOLD_SQ;
        }
        default: {
            return 1.0;
        }
    }
}

fn colour_pixel(data: PointResult) -> vec3<f32> {
    if data.iters >= constants.max_iter {
        // if it's inside, return black (see also the short cut in the iteration function)
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    return colour_pixel_inner(data) * factor_for(BRIGHTNESS_STYLE, data);
}
fn colour_pixel_inner(data: PointResult) -> vec3<f32> {
    let iters = select(f32(data.iters), f32(data.iters) + data.iters_fraction, SMOOTH_COLOURING);
    switch COLOURER {
        case Colourer_BlackFade: {
            return simple_cos(log(max(iters-3.0, 1.0)), vec3<f32>(1.0, 2.0, 3.0), vec3<f32>(0.0), -0.5);
        }
        case Colourer_IcyBlue: {
            return powered_cos(log((iters + PI) / PI), vec3(PI, PI, 0.0), vec3(1.0, 1.0, -1.0), vec3(0.0, 0.0, 1.0), 4.0, 1.9);
        }
        case Colourer_Mandy: {
            return simple_cos(sqrt(max(iters-3.0, 0.0)) * TAU, vec3<f32>(0.2, 0.14285, 0.090090), vec3<f32>(0.0), 0.5);
        }
        case Colourer_Monochrome2:{
            return simple_cos(2.0*log(max(iters-3.0, 1.0)), vec3(1.0), vec3(0.0), 0.5);
        }
        case Colourer_Neon2: {
            return powered_cos(log(max(iters-3.0, 1.0)) * 2.0, vec3(0.0, 2.0*PI/3.0, 4.0*PI/3.0), vec3(-1.0), vec3(1.0), 1.5, 1.2);
        }
        case Colourer_OneLoneCoder: {
            return simple_cos(iters * 0.1, vec3(1.0), vec3(-FRAC_PI_2, -FRAC_PI_2 + TAU / 3.0, -FRAC_PI_2 + 2.0 * TAU / 3.0), 0.5);
        }
        case Colourer_WhiteFade: {
            return simple_cos(log(max(iters-3.0, 1.0)), vec3<f32>(2.0, 1.5, 1.0), vec3<f32>(0.0), 0.5);
        }
        case Colourer_None, default: {
            return vec3(1.0, 1.0, 1.0);
        }
    }
}

fn scaled_palette_offset() -> f32 {
    // Offset is applied before cos(), so scale the input (0..10) to 2pi.
    return constants.palette.offset * TAU / 10.0;
}

fn simple_cos(processed_iters: f32, vec_scale: vec3<f32>, vec_offset: vec3<f32>, cos_factor: f32) -> vec3<f32> {
    var v: vec3<f32> = vec_scale * processed_iters * constants.palette.gradient + vec3<f32>(scaled_palette_offset()) + vec_offset;
    v = cos(v) * cos_factor + vec3<f32>(0.5);
    return v;
}

fn powered_cos(processed_iters: f32, vec_offset: vec3<f32>, pow_factor: vec3<f32>, pow_offset: vec3<f32>, power: f32, gamma: f32) -> vec3<f32> {
    var v = vec3(pow(processed_iters * constants.palette.gradient, gamma)) + scaled_palette_offset() + vec_offset;
    v = cos(v) * 0.5 + vec3(0.5);
    v = pow(v, vec3(power));
    v = v * pow_factor + pow_offset;
    return v;
}
