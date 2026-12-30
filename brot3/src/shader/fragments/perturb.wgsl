// Perturbation step for deep zooms (Mandelbrot, integer powers only).
// Keep in step with mandelbrot_perturbed_iterate_algorithm() in engine/fractal.rs.

// The zero value is the correct starting state, as reference_points[0] is always zero.
struct Orbit {
    dz: ComplexF32,
    ref_z: ComplexF32,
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

// Advances the orbit by one iteration, returning the new (full) value of z.
// dc is the offset of this pixel from the reference point.
fn perturb_step(orbit: ptr<function, Orbit>, dc: ComplexF32) -> ComplexF32 {
    let dz = power_delta((*orbit).ref_z, (*orbit).dz, u32(POWER_F)) + dc;

    // dz is now relative to the next reference point, so we must rebase upon reaching the end
    // of the orbit, while there is still a point to add it to.
    let next = (*orbit).ref_iter + 1u;
    let at_end = next + 1u >= constants.ref_len;
    var ref_z = ComplexF32();
    // The guard only applies to degenerate orbits of fewer than two points.
    if (next < constants.ref_len) {
        ref_z = reference_points[next];
    }
    let z = ref_z + dz;

    if ((c_abs2(z) < c_abs2(dz)) | at_end) {
        *orbit = Orbit(z, ComplexF32(), 0u);
    } else {
        *orbit = Orbit(dz, ref_z, next);
    }
    return z;
}
