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

fn c_abs(z: ComplexF32) -> f32 {
  return length(z);
}

fn c_mul(a: ComplexF32, b: ComplexF32) -> ComplexF32 {
  return ComplexF32(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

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