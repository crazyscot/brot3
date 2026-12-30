//! CLI rendering mode

use env_logger::Env;

use crate::app::{MainError, cli::Args, save::do_save_image};

#[derive(thiserror::Error, Debug)]
pub enum RenderError {
    #[error("Failed to load input file: {0}")]
    LoadFailed(#[from] crate::state::Error),
    #[error("Failed to save output file: {0}")]
    SaveFailed(crate::app::save::LoadSaveError),
}

pub(crate) fn main(args: &Args) -> Result<(), MainError> {
    let _ = env_logger::Builder::from_env(Env::default().default_filter_or("warn")).try_init();

    let mut state = args.initial_state().map_err(RenderError::LoadFailed)?;

    state.viewport_size = args.size.unwrap_or_default().as_uvec2();
    let mut perturbation_points: Vec<glam::Vec2> = Vec::new();
    if state.viewport_zoom.requires_perturbation_mode() && state.perturbation_implemented() {
        crate::engine::mandelbrot_perturbed_compute_reference_iters(
            &mut perturbation_points,
            &state.viewport_translate,
            state.algorithm,
            state.exponent,
            state.max_iter,
            state.precision_bits(),
        );
        // do_save_image will set the perturbation_mode flag
    }

    let output = args.output.as_ref().unwrap();
    let renderer = args.renderer();
    log::debug!("Renderer is {renderer:?}");
    do_save_image(
        output,
        &state,
        &perturbation_points,
        renderer,
        args.compress.into(),
    )
    .map_err(RenderError::SaveFailed)?;
    log::info!("Successfully rendered image to {}", output.display());
    Ok(())
}
