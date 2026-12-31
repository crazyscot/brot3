//! Save and Load support
// (c) 2026 Ross Younger

use std::{
    fs::File,
    io::Write,
    num::NonZeroUsize,
    path::Path,
    time::{Duration, Instant},
};

use crate::{
    data::{Flags, FragmentConstants, ReferencePoint},
    shader::{OverrideConstants, ShaderConstants},
    state::{Error as StateError, UiState},
    util::render_frame,
};
use easy_cast::CastApprox;
use thiserror::Error;

use crate::app::compute::ComputeController;

/// How to render an image for saving
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Renderer {
    Gpu,
    /// `threads` of `None` means use all cores
    Cpu {
        threads: Option<NonZeroUsize>,
    },
}

/// The primary error type used by this module
#[derive(Error, Debug, strum::EnumIs)]
#[allow(missing_docs)]
pub enum LoadSaveError {
    #[error(transparent)]
    Internal(#[from] LoadSaveErrorInternal),
    #[error("Compute shader controller failed: {0}")]
    ComputeController(#[from] crate::app::compute::ComputeControllerError),
}

/// Internal errors related to saving files. (The hierarchy is necessary to avoid type recursion.)
#[derive(Error, Debug, strum::EnumIs)]
#[allow(missing_docs)]
pub enum LoadSaveErrorInternal {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("PNG encoding error: {0}")]
    PngEncode(#[from] png::EncodingError),
    #[error("{0}")]
    Lib(#[from] StateError),
    #[error("{0}")]
    MapRange(#[from] wgpu::MapRangeError),
    #[error("Failed to map staging buffer")]
    StagingBufferMapFailed,
    #[error("Failed to start render threads: {0}")]
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
}

pub(crate) fn do_save_image(
    path: &Path,
    state: &UiState,
    perturbation_points: &[ReferencePoint],
    renderer: Renderer,
    compression: png::Compression,
) -> Result<(), LoadSaveError> {
    let mut constants = FragmentConstants::from(state);
    constants.flags.set(Flags::NEEDS_REITERATE, true);
    let override_consts = OverrideConstants::from(state);
    log::debug!(
        "Saving image to {} with constants: {constants:?}",
        path.display()
    );
    if !perturbation_points.is_empty() {
        constants.flags.set(Flags::PERTURBATION_MODE, true);
    }
    let start = Instant::now();
    match renderer {
        Renderer::Cpu { threads } => {
            let parallel = threads != Some(NonZeroUsize::MIN);
            let do_render =
                || render_frame(&constants, &override_consts, perturbation_points, parallel);
            let render = Instant::now();
            let pixels = match threads {
                Some(n) if parallel => rayon::ThreadPoolBuilder::new()
                    .num_threads(n.get())
                    .build()
                    .map_err(LoadSaveErrorInternal::from)?
                    .install(do_render),
                _ => do_render(),
            };
            log::debug!("CPU render took {:?}", render.elapsed());
            write_png(path, state, &pixels, compression)?;
        }
        Renderer::Gpu => {
            render_gpu(state, &constants, perturbation_points, path, compression)?;
        }
    }
    let duration = start.elapsed();
    log::debug!("Overall image save took {duration:?}");
    Ok(())
}

fn render_gpu(
    state: &UiState,
    constants: &FragmentConstants,
    perturbation_points: &[ReferencePoint],
    path: &Path,
    compression: png::Compression,
) -> Result<(), LoadSaveError> {
    use easy_cast::Conv as _;
    let render_size = constants.viewport_size.into();
    let mut shader_constants = ShaderConstants::default();
    shader_constants.update(state, !perturbation_points.is_empty());
    let mut controller = ComputeController::new(render_size, 1, state.into(), &shader_constants)?;
    let start = Instant::now();
    let times = controller.run(
        *constants,
        render_size.extend(1),
        1,
        perturbation_points,
        |rgba| write_png(path, state, rgba, compression),
    )?;
    log::debug!("GPU render and save took {:?}", start.elapsed());
    if times.len() == 4 {
        use itertools::Itertools as _;
        // The compute controller provides 4 timestamps: start, start of compute, completion of
        // compute, teardown. These in turn can be resolved into phases: setup, compute,
        // teardown.
        let resolution = controller.get_timestamp_period();
        let overall = Duration::from_nanos(
            (f64::conv(times.last().unwrap() - times[0]) * resolution).cast_approx(),
        );
        let deltas = times
            .into_iter()
            .tuple_windows()
            .map(|(start, end)| {
                Duration::from_nanos((f64::conv(end - start) * resolution).cast_approx())
            })
            .collect::<Vec<_>>();
        log::debug!(
            "GPU timing: setup {:?}, compute {:?}, teardown {:?}, overall {:?}",
            deltas[0],
            deltas[1],
            deltas[2],
            overall
        );
    } else if !times.is_empty() {
        log::warn!(
            "Expected 4 timestamps from compute controller, got {}",
            times.len()
        );
    } // else ignore: not all devices support timestamp queries, and the controller will simply return an empty Vec in that case.
    Ok(())
}

/// Writes the header for a PNG file, returning a stream writer.
///
/// The caller is responsible for writing the pixel data and calling `finish()` on the writer.
fn write_png_header<'a>(
    path: &'a Path,
    state: &'a UiState,
    compression: png::Compression,
) -> Result<png::StreamWriter<'a, std::io::BufWriter<File>>, LoadSaveErrorInternal> {
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(file),
        state.viewport_size.x,
        state.viewport_size.y,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.add_text_chunk("software".to_string(), "brot3".to_string())?;
    encoder.add_text_chunk("comment".to_string(), state.display_string(' '))?;

    encoder.set_compression(compression);
    // We don't bother to set the filter.
    // Experiments show that Fast compression is the sweet spot with images created by brot3.
    // The default adaptive filter works well for our use case.
    // Setting NoFilter on top of Fast gives marginally faster encoding (~10%) but much larger files
    // (2x-10x).

    log::debug!("PNG encoder configured with compression={compression:?}");

    serde_json::to_string(&state)
        .ok()
        .and_then(|s| encoder.add_text_chunk("uistate".to_string(), s).ok())
        .unwrap_or_else(|| {
            log::warn!("Failed to serialize UI state for embedding in PNG metadata");
        });
    encoder.set_source_gamma(png::ScaledFloat::new(1.0 / 2.2));
    let writer = encoder.write_header()?.into_stream_writer()?;
    Ok(writer)
}

/// Writes the given pixel data to a PNG file, embedding metadata about the UI state and
/// software version.
pub fn write_png(
    path: &Path,
    state: &UiState,
    pixels: &[u8],
    compression: png::Compression,
) -> Result<(), LoadSaveErrorInternal> {
    let pngstart = Instant::now();
    let mut writer = write_png_header(path, state, compression)?;
    writer.write_all(pixels)?;
    writer.finish()?;
    log::debug!("Wrote PNG in {:?}", pngstart.elapsed());
    Ok(())
}
