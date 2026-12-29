#![allow(missing_docs)]

use std::{path::Path, time::Instant};

use brot3_idl::{Exponent, Modifier};
use brot3_lib::{data::FragmentConstants, ui::UiState};
use brot3_ui::compute::ComputeController;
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

fn skip_gpu_in_ci() -> bool {
    let skip = std::env::var("CI").as_deref() == Ok("true");
    if skip {
        eprintln!("Skipping GPU test because CI=true");
    }
    skip
}

#[test]
fn merged_shader_power_modes() -> Result<(), Box<dyn std::error::Error>> {
    use brot3_lib::wgsl::ShaderConstants;

    if skip_gpu_in_ci() {
        return Ok(());
    }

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
    use brot3_lib::wgsl::{ShaderConstants, ShaderType, shader_source_for};

    if skip_gpu_in_ci() {
        return Ok(());
    }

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
        for brightness in [Modifier::Standard, Modifier::Filaments] {
            let mut state = UiState {
                exponent: exponent.into(),
                ..UiState::default()
            };
            state.palette.brightness_style = brightness;
            let constants = ShaderConstants::from(&state);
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
#[ignore = "This is a performance test, not a correctness test."]
fn compute_shader_test() -> Result<(), Box<dyn std::error::Error>> {
    let n_passes = 101;
    let render_size = uvec2(3840, 2160);
    let mut times = Vec::new();
    let start = Instant::now();
    let consts = FragmentConstants {
        viewport_size: render_size.into(),
        ..Default::default()
    };
    let ovc = brot3_lib::wgsl::OverrideConstants::default();
    let state = UiState::reconstitute(&consts, &ovc).unwrap();
    let shader_constants = brot3_lib::wgsl::ShaderConstants::from(&state);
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
    brot3_ui::write_png(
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
