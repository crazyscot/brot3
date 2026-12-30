
@group(1) @binding(0)
var<storage, read_write> pixels: array<u32>;

@compute @workgroup_size(16, 8, 1)
fn main_cs(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = gid.x;
    let y = gid.y;
    let width = constants.viewport_size.width;
    let height = constants.viewport_size.height;
    if x >= width || y >= height {
        return;
    }

    let coord = vec2<f32>(f32(x), f32(y));
    let size = vec2<f32>(f32(width), f32(height));

    let rgb = mandelbrot_pixel(coord, size);

    let ix = y * width + x;
    // This rounds to the nearest 8-bit value, as the CPU renderer does
    pixels[ix] = pack4x8unorm(vec4<f32>(rgb, 1.0));
}