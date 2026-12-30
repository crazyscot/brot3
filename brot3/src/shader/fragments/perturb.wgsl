// Perturbation step for deep zooms (Mandelbrot, power 2 only).
// Keep in step with mandelbrot_perturbed_iterate_algorithm() in engine/fractal.rs.

// The zero value is the correct starting state, as reference_points[0] is always zero.
struct Orbit {
    dz: ComplexF32,
    ref_z: ComplexF32,
    ref_iter: u32,
};

// Advances the orbit by one iteration, returning the new (full) value of z.
// dc is the offset of this pixel from the reference point.
fn perturb_step(orbit: ptr<function, Orbit>, dc: ComplexF32) -> ComplexF32 {
    let dz = c_mul((*orbit).dz, 2.0 * (*orbit).ref_z + (*orbit).dz) + dc;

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
