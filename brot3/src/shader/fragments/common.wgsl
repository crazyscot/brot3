const FLAG_INSPECTOR_ACTIVE: u32 = 1<<1;
const FLAG_ITERATION_CULL: u32 = 1<<3;
// TODO: Auto-sync these flag definitions with flags.rs
// (there isn't a tidy way to do this right now; maybe a second-order macro, maybe we ditch bitflags)

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const FRAC_PI_2: f32 = 1.5707963;

const ESCAPE_THRESHOLD: f32 = 10.0;
const ESCAPE_THRESHOLD_SQ: f32 = 100.0;
const ESCAPE_THRESHOLD_LOGLOG2: f32 = log2(log2(ESCAPE_THRESHOLD)); // Keep in step with lib.rs

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

var<immediate> constants: FragmentConstants;
// Additional constants treated as pipeline overrides
override POWER_F: f32 = 2.0;
override INTEGER_POWER: bool = true;
override COLOURER: u32 = Colourer_Neon2;
override SMOOTH_COLOURING: bool = true;
override BRIGHTNESS_STYLE: u32 = Modifier_Standard;
override ALGORITHM: u32 = Algorithm_Mandelbrot;
override PERTURBATION: bool = false;

// Derived constants, do not pass as pipeline overrides
override POWER_I: u32 = u32(POWER_F);
override LOG2_POWER_F: f32 = log2(POWER_F);
override PERTURB_SERIES_TERMS: u32 = max(14u, min(POWER_I, 17u) + 3u);

@group(0) @binding(0)
var<storage, read> reference_points: array<ReferencePoint>;

// Many years ago, my previous fractal plotter `brot2` had a bug where
// the number of iterations was incorrectly clamped between passes.
//
// The effect was serendipitous: it increased the colour contrast and gradient
// in some regions (close to the set, where the number of iterations > 256:
// typically found at zooms of factor 1000x or more).
//
// This function reimplements that effect.
fn cull_iterations(iters_in: u32) -> u32 {
    // k := floor(log2(floor(iters / 640) + 1))
    let pair_index = iters_in / 640u + 1u;
    let k = 31u - countLeadingZeros(pair_index);
    // r := iters - 640 * (2^k - 1)
    let scale = 1u << k;
    let r = iters_in - 640u * (scale - 1u);
    let first_pass = 256u * scale;
    if (r < first_pass) {
        return r;
    }
    return r - first_pass;
}

// Returns true if any component of the vector is infinite
fn any_inf(v: vec2<f32>) -> bool {
    let bits = bitcast<vec2<u32>>(v);
    let abs_bits = bits & vec2<u32>(0x7fffffffu);
    return any(abs_bits == vec2<u32>(0x7f800000u));
}

/// Returns the distance estimate classification for a point in the Mandelbrot set.
/// z: The current complex value.
/// dz_dist: The derivative of the distance estimate.
/// pixel_spacing: The spacing of pixels in the complex plane.
/// Returns a BoundaryClass indicating the proximity to the set.
fn distance_est_class(z: vec2<f32>, dz_dist: vec2<f32>, pixel_spacing: f32, inside: bool) -> u32 {
    if (inside) {
        return BoundaryClass_Inside;
    }
    let log_zn = c_log_abs(z);
    let log_dzn = c_log_abs(dz_dist);
    // Combine in log-space to avoid overflowing in |z| / |dz|
    let log_dist = log(2.0) + log_zn + log(max(log_zn, 1e-10)) - log_dzn;
    let distance = exp(log_dist);
    let threshold = pixel_spacing / 4.0;
    return select(BoundaryClass_NotClose, BoundaryClass_Close, distance < threshold);
}


// Constant modifications by algorithm
// Default is to do nothing
// Mandeldrop takes the reciprocal of the point i.e. 1.0 / z
fn const_for_algorithm(z: vec2<f32>) -> vec2<f32> {
    switch (ALGORITHM) {
        case Algorithm_Mandeldrop {
            return c_inv(z);
        }
        default {
            return z;
        }
    }
}

// Point pre-modification (before raising z to the given power):
// Default is to do nothing
// Mandelbar takes the complex conjugate of the point i.e. negates z.im
// Burning Ship takes the abs of both parts of z
// Bird of Prey takes the abs of z.im
fn pre_modify_point(z: vec2<f32>) -> vec2<f32> {
    switch (ALGORITHM) {
        case Algorithm_Mandelbar {
            return c_conj(z);
        }
        case Algorithm_BurningShip {
            return abs(z);
        }
        case Algorithm_BirdOfPrey {
            return vec2<f32>(z.x, abs(z.y));
        }
        default {
            return z;
        }
    }
}

// Point post-modification (after raising z to the given power, before adding c):
// Default is to do nothing
// Celtic applies abs() to z.re
// Variant applies abs() to z.re IFF iters is odd.
fn post_modify_point(z: vec2<f32>, iters: u32) -> vec2<f32> {
    switch (ALGORITHM) {
        case Algorithm_Celtic {
            return vec2<f32>(abs(z.x), z.y);
        }
        case Algorithm_Variant {
            if (iters % 2u == 1u) {
                return vec2<f32>(abs(z.x), z.y);
            }
        }
        default {
        }
    }
    return z;
}
