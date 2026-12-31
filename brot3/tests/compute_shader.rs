#![allow(missing_docs)]

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use brot3::app::compute::ComputeController;
use brot3::data::{Exponent, Modifier};
use brot3::{data::FragmentConstants, state::UiState};
use glam::uvec2;

const TEST_EXPONENTS: [Exponent; 8] = [
    Exponent::Integer(2),
    Exponent::Integer(3),
    Exponent::Integer(20),
    Exponent::Integer(21),
    Exponent::Real(0.5),
    Exponent::Real(2.0),
    Exponent::Real(2.5),
    Exponent::Real(21.5),
];

// The Vulkan loader can segfault if one thread names a debug object while another creates or
// destroys an instance, so GPU tests sharing a process (as under `cargo test`) must take turns.
// Take this before creating any wgpu objects, so that it is released after they are dropped.
fn lock_gpu() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns `None` if the GPU test should be skipped
fn lock_gpu_unless_ci() -> Option<MutexGuard<'static, ()>> {
    if std::env::var("CI").as_deref() == Ok("true") {
        eprintln!("Skipping GPU test because CI=true");
        return None;
    }
    Some(lock_gpu())
}

#[test]
fn merged_shader_power_modes() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::shader::ShaderConstants;

    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    for exponent in TEST_EXPONENTS {
        for brightness in [Modifier::Standard, Modifier::Filaments] {
            let mut state = UiState {
                exponent: exponent.into(),
                viewport_size: size,
                ..UiState::default()
            };
            state.palette.brightness_style = brightness;
            let constants = FragmentConstants::from(&state);
            let shader_constants = ShaderConstants::from(&state);
            let mut controller =
                ComputeController::new(size, 1, (&state).into(), &shader_constants)?;
            let mut rendered = false;
            let _timings = controller.run(constants, size.extend(1), 1, &[], |rgba| {
                assert_eq!(rgba.len(), (size.x * size.y * 4) as usize);
                rendered = true;
                Ok(())
            })?;
            assert!(rendered, "{exponent:?}, {brightness:?}");
        }
    }
    Ok(())
}

#[test]
fn merged_fragment_shader_power_modes() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::shader::{ShaderConstants, ShaderType, shader_source_for};

    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = futures::executor::block_on(
        instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
    )?;
    let (device, _queue) =
        futures::executor::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::IMMEDIATES,
            required_limits: wgpu::Limits {
                max_immediate_size: 128,
                ..Default::default()
            },
            ..Default::default()
        }))?;
    let state = UiState::default();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(
            shader_source_for(ShaderType::Fragment, (&state).into()).into(),
        ),
    });

    for exponent in TEST_EXPONENTS {
        for (brightness, perturbation) in [
            (Modifier::Standard, false),
            (Modifier::Filaments, false),
            (Modifier::Filaments, true),
        ] {
            let mut state = UiState {
                exponent: exponent.into(),
                ..UiState::default()
            };
            state.palette.brightness_style = brightness;
            let mut constants = ShaderConstants::default();
            constants.update(&state, perturbation);
            let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("main_vs"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("main_fs"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants.borrowed(),
                        ..Default::default()
                    },
                }),
                multiview_mask: None,
                cache: None,
            });
        }
    }
    Ok(())
}

#[test]
#[allow(clippy::too_many_lines)]
fn merged_real_power_series_accuracy() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{
        BigComplexExt as _, CBig,
        shader::{ShaderKey, ShaderType, shader_source_for},
    };

    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = futures::executor::block_on(
        instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
    )?;
    let (device, queue) =
        futures::executor::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::IMMEDIATES,
            required_limits: wgpu::Limits {
                max_immediate_size: 128,
                ..Default::default()
            },
            ..Default::default()
        }))?;
    let source = format!(
        r"{}
@group(0) @binding(1) var<storage, read_write> series_test: array<vec2<f32>>;

@compute @workgroup_size(1)
fn test_series() {{
    series_test[0] = vec2<f32>(f32(PERTURB_SERIES_TERMS), 0.0);
    series_test[1] = real_power_series(vec2<f32>(-0.25, 0.25), POWER_F);
    series_test[2] = real_power_series(vec2<f32>(0.25, 0.25), POWER_F);
    series_test[3] = real_power_series(vec2<f32>(1e-10, -1e-10), POWER_F);
    series_test[4] = real_power_series(vec2<f32>(-0.9, 0.0), POWER_F);
    let upper = vec2<f32>(-1.0, 1e-5);
    let lower = vec2<f32>(-1.0, -1e-5);
    series_test[5] = real_power_delta(upper, vec2<f32>(0.0, -2e-5), POWER_F, vec2<f32>(), c_powf(upper, POWER_F));
    series_test[6] = real_power_delta(lower, vec2<f32>(0.0, 2e-5), POWER_F, vec2<f32>(), c_powf(lower, POWER_F));
}}
",
        shader_source_for(ShaderType::Compute, ShaderKey::default())
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let size = 7 * 2 * std::mem::size_of::<f32>() as u64;
    let result = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let powers = (2_u16..20).map(|n| f32::from(n) + 0.5).chain([
        f32::from_bits(2.0_f32.to_bits() + 1),
        2.1,
        f32::from_bits(12.0_f32.to_bits() - 1),
        12.0,
        f32::from_bits(12.0_f32.to_bits() + 1),
        f32::from_bits(17.0_f32.to_bits() - 1),
        17.0,
        f32::from_bits(17.0_f32.to_bits() + 1),
        f32::from_bits(20.0_f32.to_bits() - 1),
    ]);
    for power in powers {
        let constants = [("POWER_F", f64::from(power))];
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("test_series"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            cache: None,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: result.as_entire_binding(),
            }],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&result, 0, &staging, 0, size);
        let _ = queue.submit(Some(encoder.finish()));
        let (sender, receiver) = std::sync::mpsc::channel();
        staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            sender.send(r).unwrap();
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely())?;
        receiver.recv()??;
        let values =
            bytemuck::cast_slice::<u8, f32>(&staging.slice(..).get_mapped_range()?).to_vec();
        staging.unmap();

        assert!(
            (14.0..=20.0).contains(&values[0]) && values[0].fract().abs() < f32::EPSILON,
            "power {power}: series length {}",
            values[0]
        );
        let lower = f64::from(power.floor());
        let upper = lower + 1.0;
        let terms = f64::from(values[0]);
        let mut coefficient_bound = 1.0;
        for j in 0..=20_u16 {
            if f64::from(j) > terms {
                break;
            }
            let j = f64::from(j);
            coefficient_bound *= (lower - j).abs().max((upper - j).abs()) / (j + 1.0);
        }
        let radius: f64 = 3.0 / 8.0;
        let bound = coefficient_bound * radius.powf(terms) / (1.0 - radius);
        assert!(bound < 4e-9, "power {power}: tail bound {bound}");

        let one = CBig::try_new(1.0, 0.0)?.with_min_precision(160);
        let p = CBig::try_new(f64::from(power), 0.0)?.with_min_precision(160);
        let big = |x: f32, y: f32| {
            CBig::try_new(f64::from(x), f64::from(y))
                .unwrap()
                .with_min_precision(160)
        };
        let actual = |index: usize| {
            glam::dvec2(
                f64::from(values[2 * index]),
                f64::from(values[2 * index + 1]),
            )
        };
        for (index, (x, y)) in [(-0.25_f32, 0.25_f32), (0.25, 0.25), (1e-10, -1e-10)]
            .into_iter()
            .enumerate()
        {
            let expected = ((&one + big(x, y)).powf(&p) - &one).as_dvec2();
            let error = (actual(index + 1) - expected).length();
            assert!(
                error <= expected.length() * 2e-5,
                "power {power}, q=({x}, {y}): error {error}, expected {expected}"
            );
        }

        if power.to_bits() == 2.5_f32.to_bits() {
            let q = f64::from(-0.9_f32);
            let mut term = f64::from(power) * q;
            let mut expected = term;
            for k in 2_u16..=32 {
                term *= q * (f64::from(power) - (f64::from(k) - 1.0)) / f64::from(k);
                expected += term;
            }
            assert!(
                (actual(4).x - expected).abs() < 2e-6,
                "out-of-bound q should retain the 32-term result"
            );
        }

        if (power.fract() - 0.5).abs() < f32::EPSILON {
            for (index, y) in [(5, 1e-5_f32), (6, -1e-5_f32)] {
                let z = big(-1.0, y);
                let w = &z + big(0.0, -2.0 * y);
                let expected = (w.powf(&p) - z.powf(&p)).as_dvec2();
                let error = (actual(index) - expected).length();
                assert!(
                    error <= expected.length() * 2e-5,
                    "power {power}, branch y={y}: error {error}, expected {expected}"
                );
            }
        }
    }
    Ok(())
}

/// Perturbed GPU renders should agree with an independent reference.
#[test]
fn merged_real_power_chaotic_stable_pixels() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{
        BigComplexExt as _, CBig,
        data::Flags,
        shader::{OverrideConstants, ShaderConstants},
    };

    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    let centre = glam::dvec2(0.356_782_485_802_418_3, 0.700_991_834_517_481_6);
    let state = UiState {
        exponent: Exponent::Real(3.25).into(),
        viewport_translate: CBig::try_from_dvec2(centre)?,
        viewport_zoom: 1e8_f64.into(),
        viewport_size: size,
        max_iter: 400,
        ..UiState::default()
    };
    let mut points = Vec::new();
    brot3::engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &state.viewport_translate,
        state.algorithm,
        state.exponent,
        state.max_iter,
        state.precision_bits(),
    );
    let mut constants = FragmentConstants::from(&state);
    constants.flags.set(Flags::NEEDS_REITERATE, true);
    constants.flags.set(Flags::PERTURBATION_MODE, true);
    let mut shader_constants = ShaderConstants::default();
    shader_constants.update(&state, true);
    let mut gpu = ComputeController::new(size, 1, (&state).into(), &shader_constants)?;
    let mut pixels = Vec::new();
    let _timings = gpu.run(constants, size.extend(1), 1, &points, |rgba| {
        pixels.extend_from_slice(rgba);
        Ok(())
    })?;
    let cpu =
        brot3::util::render_frame(&constants, &OverrideConstants::from(&state), &points, false);
    #[allow(clippy::cast_precision_loss)]
    let spacing = f64::from(1.0_f32 / (1e8_f32 * size.y as f32));
    let direct = |c: glam::DVec2| {
        let mut z = glam::DVec2::ZERO;
        for i in 1..=state.max_iter {
            let r = z.length().powf(3.25);
            let theta = z.y.atan2(z.x) * 3.25;
            z = glam::dvec2(r * theta.cos(), r * theta.sin()) + c;
            if z.length_squared() >= 100.0 {
                return i;
            }
        }
        state.max_iter
    };
    let mut checked = 0;
    let mut mismatches = 0;
    assert!(
        cpu.as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel != &cpu[..4])
    );
    for y in 0..size.y {
        for x in 0..size.x {
            let offset = glam::dvec2(
                f64::from(x) - f64::from(size.x) / 2.0,
                f64::from(y) - f64::from(size.y) / 2.0,
            ) * spacing;
            let c = centre + offset;
            let expected = direct(c);
            if [
                glam::DVec2::X,
                glam::DVec2::Y,
                glam::DVec2::NEG_X,
                glam::DVec2::NEG_Y,
            ]
            .iter()
            .any(|&d| direct(c + d * spacing * 1e-3) != expected)
            {
                continue;
            }
            let i = (y as usize * size.x as usize + x as usize) * 4;
            mismatches += usize::from(
                cpu[i..i + 4]
                    .iter()
                    .zip(&pixels[i..i + 4])
                    .any(|(a, b)| a.abs_diff(*b) > 8),
            );
            checked += 1;
        }
    }
    println!("chaotic stable pixels: {mismatches}/{checked} differ");
    assert!(checked > 1500);
    assert!(
        mismatches * 100 <= checked,
        "{mismatches}/{checked} stable pixels differ"
    );
    Ok(())
}

fn perturbation_gpu_render(
    state: &UiState,
    points: &[brot3::data::ReferencePoint],
) -> Result<(FragmentConstants, Vec<u8>), Box<dyn std::error::Error>> {
    use brot3::data::Flags;
    use brot3::shader::ShaderConstants;

    let size = state.viewport_size;
    let perturbed = !points.is_empty();
    let mut constants = FragmentConstants::from(state);
    constants.flags.set(Flags::NEEDS_REITERATE, true);
    constants.flags.set(Flags::PERTURBATION_MODE, perturbed);
    let mut shader_constants = ShaderConstants::default();
    shader_constants.update(state, perturbed);
    let mut controller = ComputeController::new(size, 1, state.into(), &shader_constants)?;
    let mut pixels = Vec::new();
    let _timings = controller.run(constants, size.extend(1), 1, points, |rgba| {
        pixels.extend_from_slice(rgba);
        Ok(())
    })?;
    Ok((constants, pixels))
}

fn assert_similar_pixels(name: &str, tolerance: u8, expected: &[u8], actual: &[u8]) {
    assert_eq!(actual.len(), expected.len(), "{name}");
    let expected = expected.as_chunks::<4>().0;
    let actual = actual.as_chunks::<4>().0;
    assert!(
        expected.iter().any(|p| p != &expected[0]),
        "{name}: featureless test image"
    );
    // Allow for differences in float rounding
    let mismatches = expected
        .iter()
        .zip(actual)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > tolerance))
        .count();
    let pixels = expected.len();
    println!("{name}: {mismatches}/{pixels} pixels differ");
    assert!(
        mismatches * 50 < pixels,
        "{name}: {mismatches}/{pixels} pixels differ"
    );
}

fn compare_perturbation(
    name: &str,
    state: &UiState,
    compare_cpu: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut points = Vec::new();
    brot3::engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &state.viewport_translate,
        state.algorithm,
        state.exponent,
        state.max_iter,
        state.precision_bits(),
    );

    let (constants, perturbed) = perturbation_gpu_render(state, &points)?;
    let expected = if compare_cpu {
        brot3::util::render_frame(
            &constants,
            &brot3::shader::OverrideConstants::from(state),
            &points,
            false,
        )
    } else {
        perturbation_gpu_render(state, &[])?.1
    };
    assert_similar_pixels(name, 8, &expected, &perturbed);
    Ok(())
}

#[test]
fn merged_perturbation_matches_reference_mandelbrot() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{BigComplexExt as _, CBig};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    // (description, exponent, centre, zoom, max_iter, compare with CPU)
    // The centres for powers 3 and 7 are Misiurewicz points, so have detail at any depth.
    let cases = [
        // Too deep for direct f32 iteration, so compare with the CPU implementation
        (
            "deep",
            Exponent::Integer(2),
            glam::dvec2(0.0, 1.0),
            1e20,
            1000,
            true,
        ),
        (
            "deep cubic",
            Exponent::Integer(3),
            glam::dvec2(0.340_625_019_316_606_4, 1.271_229_878_418_706_3),
            1e12,
            1000,
            true,
        ),
        (
            "deep septic",
            Exponent::Integer(7),
            glam::dvec2(0.921_832_915_338_704_2, 0.322_563_288_047_471),
            1e12,
            1000,
            true,
        ),
        // The reference orbit escapes early, so pixels must rebase at its end. Compare with direct
        // iteration.
        (
            "short reference",
            Exponent::Integer(2),
            glam::dvec2(0.5, 0.0),
            0.3,
            100,
            false,
        ),
        (
            "deep real power",
            Exponent::Real(2.5),
            glam::dvec2(0.379_476_337_822_029, 0.745_579_799_433_183_5),
            1e8,
            400,
            true,
        ),
        (
            "deep real power 3.25",
            Exponent::Real(3.25),
            glam::dvec2(0.534_974_645_613_954_6, 1.127_435_182_228_517_8),
            1e8,
            400,
            true,
        ),
        (
            "real power branch cut",
            Exponent::Real(2.5),
            glam::dvec2(-1.0, 0.0),
            1.0,
            100,
            false,
        ),
        (
            "real integer power",
            Exponent::Real(2.0),
            glam::dvec2(-0.5, 0.2),
            1.0,
            100,
            false,
        ),
    ];
    for (name, exponent, centre, zoom, max_iter, compare_cpu) in cases {
        let state = UiState {
            exponent: exponent.into(),
            viewport_translate: CBig::try_from_dvec2(centre)?,
            viewport_zoom: zoom.into(),
            viewport_size: size,
            max_iter,
            ..UiState::default()
        };
        compare_perturbation(name, &state, compare_cpu)?;
    }
    Ok(())
}

#[test]
fn merged_perturbation_matches_reference_mandelbar() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{BigComplexExt as _, CBig};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    for (name, exponent, centre, zoom, compare_cpu) in [
        (
            "mandelbar deep",
            Exponent::Integer(2),
            glam::dvec2(-2.0, 0.0),
            1e8,
            true,
        ),
        (
            "mandelbar cubic",
            Exponent::Integer(3),
            glam::dvec2(-0.5, 0.2),
            1.0,
            false,
        ),
        (
            "mandelbar real integer",
            Exponent::Real(2.0),
            glam::dvec2(-0.5, 0.2),
            1.0,
            false,
        ),
        (
            "mandelbar branch cut",
            Exponent::Real(2.5),
            glam::dvec2(-1.0, 0.0),
            1.0,
            false,
        ),
        (
            "mandelbar short reference",
            Exponent::Integer(2),
            glam::dvec2(0.5, 0.0),
            0.3,
            false,
        ),
    ] {
        let state = UiState {
            algorithm: brot3::data::Algorithm::Mandelbar,
            exponent: exponent.into(),
            viewport_translate: CBig::try_from_dvec2(centre)?,
            viewport_zoom: zoom.into(),
            viewport_size: size,
            max_iter: 200,
            ..UiState::default()
        };
        compare_perturbation(name, &state, compare_cpu)?;
    }
    Ok(())
}

#[test]
fn merged_perturbation_matches_reference_mandeldrop() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{BigComplexExt as _, CBig};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    let inverse = |z: glam::DVec2| glam::dvec2(z.x, -z.y) / z.length_squared();
    for (name, exponent, centre, zoom, compare_cpu) in [
        (
            "mandeldrop deep",
            Exponent::Integer(2),
            glam::dvec2(-0.5, 0.0),
            1e8,
            true,
        ),
        (
            "mandeldrop cubic",
            Exponent::Integer(3),
            inverse(glam::dvec2(
                0.340_625_019_316_606_4,
                1.271_229_878_418_706_3,
            )),
            1e8,
            true,
        ),
        (
            "mandeldrop real integer",
            Exponent::Real(2.0),
            glam::dvec2(-0.5, 0.0),
            1e8,
            true,
        ),
        (
            "mandeldrop real",
            Exponent::Real(2.5),
            inverse(glam::dvec2(0.379_476_337_822_029, 0.745_579_799_433_183_5)),
            1e7,
            true,
        ),
        (
            "mandeldrop pole",
            Exponent::Integer(2),
            glam::dvec2(0.0, 0.0),
            0.3,
            false,
        ),
        (
            "mandeldrop wide",
            Exponent::Real(2.5),
            glam::dvec2(-1.0, 0.1),
            0.3,
            false,
        ),
    ] {
        let state = UiState {
            algorithm: brot3::data::Algorithm::Mandeldrop,
            exponent: exponent.into(),
            viewport_translate: CBig::try_from_dvec2(centre)?,
            viewport_zoom: zoom.into(),
            viewport_size: size,
            max_iter: 400,
            ..UiState::default()
        };
        compare_perturbation(name, &state, compare_cpu)?;
    }
    Ok(())
}

fn compare_modified_algorithm(
    algorithm: brot3::data::Algorithm,
    deep_real: glam::DVec2,
) -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{BigComplexExt as _, CBig};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    for (exponent, centre, zoom, compare_cpu) in [
        (Exponent::Integer(2), glam::dvec2(-2.0, 0.0), 1e8, true),
        (Exponent::Integer(3), glam::dvec2(-0.5, -0.4), 0.3, false),
        (Exponent::Real(2.5), glam::dvec2(0.0, 1.0), 0.3, false),
        (Exponent::Real(2.5), deep_real, 1e7, true),
    ] {
        let state = UiState {
            algorithm,
            exponent: exponent.into(),
            viewport_translate: CBig::try_from_dvec2(centre)?,
            viewport_zoom: zoom.into(),
            viewport_size: size,
            max_iter: 200,
            ..UiState::default()
        };
        compare_perturbation(&format!("{algorithm:?} {exponent:?}"), &state, compare_cpu)?;
    }
    Ok(())
}

#[test]
fn merged_perturbation_matches_reference_burning_ship() -> Result<(), Box<dyn std::error::Error>> {
    compare_modified_algorithm(
        brot3::data::Algorithm::BurningShip,
        glam::dvec2(-1.147_986_408_264_535, 0.010_823_661_127_288_123),
    )
}

#[test]
fn merged_perturbation_matches_reference_celtic() -> Result<(), Box<dyn std::error::Error>> {
    compare_modified_algorithm(
        brot3::data::Algorithm::Celtic,
        glam::dvec2(0.361_704_653_322_294_4, -0.012_676_591_337_323_09),
    )
}

#[test]
fn merged_perturbation_matches_reference_variant() -> Result<(), Box<dyn std::error::Error>> {
    compare_modified_algorithm(
        brot3::data::Algorithm::Variant,
        glam::dvec2(0.410_946_077_667_767_9, 0.095_659_687_208_099_48),
    )
}

#[test]
fn merged_perturbation_matches_reference_bird_of_prey() -> Result<(), Box<dyn std::error::Error>> {
    compare_modified_algorithm(
        brot3::data::Algorithm::BirdOfPrey,
        glam::dvec2(0.782_834_311_030_747_6, -0.867_481_934_285_957_9),
    )
}

#[test]
fn merged_perturbation_matches_reference_rebasing_parity() -> Result<(), Box<dyn std::error::Error>>
{
    use brot3::{BigComplexExt as _, CBig};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let size = uvec2(64, 48);
    let state = UiState {
        algorithm: brot3::data::Algorithm::Variant,
        viewport_translate: CBig::try_new(-0.48, -1.2)?,
        viewport_zoom: 15.0.into(),
        viewport_size: size,
        max_iter: 40,
        ..UiState::default()
    };
    let mut points = Vec::new();
    brot3::engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &state.viewport_translate,
        state.algorithm,
        state.exponent,
        state.max_iter,
        state.precision_bits(),
    );
    points.truncate(4);
    let (_, perturbed) = perturbation_gpu_render(&state, &points)?;
    let (_, direct) = perturbation_gpu_render(&state, &[])?;
    assert_similar_pixels("variant rebasing parity", 8, &direct, &perturbed);
    Ok(())
}

#[test]
fn merged_perturbation_matches_reference_wide_view() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::shader::OverrideConstants;
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    // A zoomed-out view, where most pixels escape in only a few iterations, so any disagreement
    // over the smoothed iteration count is obvious
    let state = UiState {
        viewport_zoom: 0.25.into(),
        viewport_size: uvec2(64, 48),
        ..UiState::default()
    };
    let (constants, gpu) = perturbation_gpu_render(&state, &[])?;
    let cpu = brot3::util::render_frame(&constants, &OverrideConstants::from(&state), &[], false);
    // A tight tolerance, to catch e.g. truncating instead of rounding to 8 bits
    assert_similar_pixels("wide view, CPU vs GPU", 0, &cpu, &gpu);
    Ok(())
}

#[test]
fn merged_one_lone_coder_matches_cpu() -> Result<(), Box<dyn std::error::Error>> {
    use brot3::{data::Colourer, shader::OverrideConstants};
    let Some(_gpu_lock) = lock_gpu_unless_ci() else {
        return Ok(());
    };

    let mut state = UiState {
        viewport_zoom: 0.25.into(),
        viewport_size: uvec2(64, 48),
        ..UiState::default()
    };
    state.palette.colourer = Colourer::OneLoneCoder;
    let (constants, gpu) = perturbation_gpu_render(&state, &[])?;
    let cpu = brot3::util::render_frame(&constants, &OverrideConstants::from(&state), &[], false);
    assert_similar_pixels("OneLoneCoder, CPU vs GPU", 8, &cpu, &gpu);
    Ok(())
}

#[test]
#[ignore = "This is a performance test, not a correctness test."]
fn compute_shader_test() -> Result<(), Box<dyn std::error::Error>> {
    let _gpu_lock = lock_gpu();
    let n_passes = 101;
    let render_size = uvec2(3840, 2160);
    let mut times = Vec::new();
    let start = Instant::now();
    let consts = FragmentConstants {
        viewport_size: render_size.into(),
        ..Default::default()
    };
    let ovc = brot3::shader::OverrideConstants::default();
    let state = UiState::reconstitute(&consts, &ovc).unwrap();
    let shader_constants = brot3::shader::ShaderConstants::from(&state);
    let mut controller =
        ComputeController::new(render_size, n_passes, (&state).into(), &shader_constants)?;
    times.push(("initialization", start.elapsed()));
    let mut frame_data = Vec::with_capacity(render_size.element_product() as usize);

    let start = Instant::now();
    let raw_times = controller.run(
        consts,
        render_size.extend(1),
        n_passes,
        &[], // no perturbation points for this test
        |rgba| {
            frame_data.clear();
            frame_data.extend_from_slice(rgba);
            Ok(())
        },
    )?;
    let compute_time = start.elapsed();
    times.push(("compute", compute_time));
    times.push(("  compute per-pass", compute_time / n_passes));
    // N.B. Wallclock time is often much higher than GPU execution time.
    // Tune the workload & dispatch size to suit.

    let start = Instant::now();
    brot3::write_png(
        Path::new("compute_test_output.png"),
        &state,
        &frame_data,
        png::Compression::Fast,
    )?;
    times.push(("save PNG", start.elapsed()));

    println!("CPU Timing (wallclock):");
    for (name, time) in times {
        println!("  {name}: {time:?}");
    }
    if raw_times.is_empty() {
        println!("GPU Timing: No timestamps collected");
    } else {
        process_times(n_passes, &raw_times, true);
    }

    Ok(())
}

fn process_times(n_passes: u32, raw_times: &[u64], print_times: bool) {
    use easy_cast::traits::Conv as _;
    println!("GPU Timing (kernel execution time):");
    /*
    println!("Timing results (nanoseconds):");
    for (i, timestamp) in raw_times.iter().enumerate() {
        if *timestamp != 0 {
            println!("  Query {i:3}: {timestamp}");
        }
    }
    */
    let mut pass_times = Vec::with_capacity(n_passes as usize);
    let base_time = raw_times[0];
    raw_times
        .iter()
        .skip(1)
        .step_by(2)
        .zip(raw_times.iter().skip(2).step_by(2))
        .enumerate()
        .for_each(|(i, (a, b))| {
            let start_time = a.saturating_sub(base_time);
            let elapsed = b.saturating_sub(*a);
            assert!(elapsed > 0);
            // skip the first pass, which is often an outlier
            if i != 0 {
                if print_times {
                    println!("  Pass {i:3}: start {start_time:7}ns, elapsed {elapsed:7}ns");
                }
                pass_times.push(elapsed);
            }
        });
    println!(
        "  Total GPU execution time: {}ns",
        raw_times[raw_times.len() - 1].wrapping_sub(base_time)
    );
    let summarised_passes = n_passes - 1;
    let variance: average::Variance = pass_times.into_iter().map(f64::conv).collect();
    println!(
        "  Over {summarised_passes} passes: Average {:.2}ns; stddev {:.2}ns",
        variance.mean(),
        variance.sample_variance().sqrt()
    );
}
