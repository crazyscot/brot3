// ComplexF32 arithmetic helpers

alias ComplexF32 = vec2<f32>;

fn c_add(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  return a + b;
}

fn c_sub(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  return a - b;
}

fn c_conj(z: ComplexF32) -> ComplexF32 {
  return ComplexF32(z.x, -z.y);
}

fn c_abs2(z: ComplexF32) -> f32 {
  return dot(z, z);
}

// Absolute value of the complex, fast and naive:
// prone to intermediate overflow.
fn c_abs_naive(z: ComplexF32) -> f32 {
  return length(z);
}

// Variant of c_abs which scales by largest component first,
// to avoid unnecessary overflow or underflow.
fn c_abs_lcf(z: vec2<f32>) -> f32 {
    let a = abs(z);
    let max_c = max(a.x, a.y);
    if (max_c == 0.0) {
        return 0.0;
    }
    let min_c = min(a.x, a.y);
    let r = min_c / max_c;
    return max_c * sqrt(1.0 + r * r);
}


fn c_mul(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  return ComplexF32(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn c_sqr(z: ComplexF32) -> ComplexF32 {
  return ComplexF32(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y);
}

// inverse (reciprocal) function
fn c_inv(z: ComplexF32) -> ComplexF32 {
  let denom = dot(z, z);
  return ComplexF32(z.x, -z.y) / denom;
}

// TODO: Consider Smith's algorithm to avoid unnecessary overflows
fn c_div(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  let denom = dot(b, b);
  return ComplexF32(dot(a, b), a.y * b.x - a.x * b.y) / denom;
}

fn c_exp(z: ComplexF32) -> ComplexF32 {
  return exp(z.x) * ComplexF32(cos(z.y), sin(z.y));
}

fn c_log(z: ComplexF32) -> ComplexF32 {
  return ComplexF32(log(length(z)), atan2(z.y, z.x));
}

fn c_log_abs(z: vec2<f32>) -> f32 {
    let a = abs(z);
    let max_c = max(a.x, a.y);
    if (max_c == 0.0) {
        return -1e38; // Avoid -inf if needed
    }
    let min_c = min(a.x, a.y);
    let r = min_c / max_c;
    // log(max_c * sqrt(1 + r^2)) = log(max_c) + 0.5 * log(1 + r^2)
    return log(max_c) + 0.5 * log(1.0 + r * r);
}


fn c_arg(z: ComplexF32) -> f32 {
  let theta = atan2(z.y, z.x);
  let signs = sign(z);
  if (signs.x == 1.0) { return theta; }
  if (signs.x == -1.0) {
      if (signs.y >= 0.0) {
        return theta + PI;
      } else {
        return theta - PI;
      }
    }
  // else signs.x must be 0.0
  if (signs.y > 0.0) {
    return PI / 2.0;
  } else if (signs.y < 0.0) {
    return -PI / 2.0;
  } else {
    return 0.0; // z is 0, argument is strictly indeterminate
  }
}

fn c_powc(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  if (all(a == ComplexF32(0.0))) {
    return ComplexF32(0.0);
  }
  return c_exp(c_mul(b, c_log(a)));
}

fn c_powf(z: ComplexF32, p: f32) -> ComplexF32 {
    // convert to polar
    let r2 = dot(z, z);
    if (r2 == 0.0) {
        return ComplexF32(0.0);
    }
    let theta = atan2(z.y, z.x);

    // raise abs to power P
    let r_p = pow(r2, 0.5 * p);
    // multiply theta by P
    let theta_p = theta * p;

    return r_p * ComplexF32(cos(theta_p), sin(theta_p));
}

// unrolled z^n for integer n, this works well with overrides
fn c_powi(z_in: ComplexF32, n: u32) -> ComplexF32 {
    if (n==0) { return ComplexF32(1.0, 0.0); }
    if (n==1) { return z_in;}
    //let is_neg = n < 0;
    //let exp = u32(abs(n));
    //let z = select(z_in, c_inv(z_in), is_neg);

    let z = z_in;
    let exp = u32(n);
    let z2 = c_sqr(z);

    switch (exp) {
        case 2u:  { return z2; }
        case 3u:  { return c_mul(z2, z); }
        case 4u:  { return c_sqr(z2); }
        case 5u:  { return c_mul(c_sqr(z2), z); }
        case 6u:  { let z3 = c_mul(z2, z); return c_sqr(z3); }
        case 7u:  { let z3 = c_mul(z2, z); return c_mul(c_sqr(z3), z); }
        case 8u:  { let z4 = c_sqr(z2); return c_sqr(z4); }
        case 9u:  { let z4 = c_sqr(z2); return c_mul(c_sqr(z4), z); }
        case 10u: { let z5 = c_mul(c_sqr(z2), z); return c_sqr(z5); }
        case 11u: { let z5 = c_mul(c_sqr(z2), z); return c_mul(c_sqr(z5), z); }
        case 12u: { let z4 = c_sqr(z2); let z6 = c_mul(z4, z2); return c_sqr(z6); }
        case 13u: { let z4 = c_sqr(z2); let z6 = c_mul(z4, z2); return c_mul(c_sqr(z6), z); }
        case 14u: { let z3 = c_mul(z2, z); let z7 = c_mul(c_sqr(z3), z); return c_sqr(z7); }
        case 15u: { let z3 = c_mul(z2, z); let z6 = c_sqr(z3); let z12 = c_sqr(z6); return c_mul(z12, z3); }
        case 16u: { let z4 = c_sqr(z2); let z8 = c_sqr(z4); return c_sqr(z8); }
        case 17u: { let z4 = c_sqr(z2); let z8 = c_sqr(z4); return c_mul(c_sqr(z8), z); }
        case 18u: { let z3 = c_mul(z2, z); let z6 = c_sqr(z3); let z9 = c_mul(z6, z3); return c_sqr(z9); }
        case 19u: { let z3 = c_mul(z2, z); let z6 = c_sqr(z3); let z9 = c_mul(z6, z3); return c_mul(c_sqr(z9), z); }
        case 20u: { let z5 = c_mul(c_sqr(z2), z); let z10 = c_sqr(z5); return c_sqr(z10); }
        default: {
            // Binary exponentiation fallback for |n| > 20
            var result = vec2f(1.0, 0.0);
            var base = z;
            var e = exp;
            while (e > 0u) {
                if ((e & 1u) == 1u) {
                    result = c_mul(result, base);
                }
                base = c_mul(base, base);
                e >>= 1u;
            }
            return result;

        }
    }
}