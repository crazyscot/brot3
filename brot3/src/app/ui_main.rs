use crate::app::error::MainError;
use crate::app::version::version_string;
use crate::app::{cli, render};
use crate::shader::{self, ShaderKey};

use clap::Parser;
/// Main CLI entrypoint
#[tokio::main]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(start))]
#[allow(clippy::missing_panics_doc)]
pub async fn main() -> Result<(), MainError> {
    let args = cli::Args::parse();
    if args.version {
        println!("{}", version_string("brot3 "));
        return Ok(());
    }

    if args.debug_wgsl {
        let state = args
            .initial_state()
            .map_err(render::RenderError::LoadFailed)?;
        let typ = if args.debug_compute {
            crate::shader::ShaderType::Compute
        } else {
            crate::shader::ShaderType::Fragment
        };
        let shader = shader::shader_source_for(typ, ShaderKey::from(&state));
        if let Some(output) = &args.output {
            std::fs::write(output, &shader)
                .map_err(|_| MainError::WgslDebugOutputFailed("Failed to write output".into()))?;
        } else {
            println!("{shader}");
        }
        Ok(())
    } else if args.output.is_some() {
        render::main(&args)
    } else {
        #[cfg(feature = "ui")]
        {
            ui_main(&args)
        }
        #[cfg(not(feature = "ui"))]
        Err(MainError::UilessBuild)
    }
}

#[cfg(feature = "ui")]
fn ui_main(args: &cli::Args) -> Result<(), MainError> {
    use crate::app::controller;

    easy_shader_runner::setup_logging();
    let controller = controller::Controller::new(args);
    #[allow(unused_variables, reason = "false positive")]
    let params = easy_shader_runner::Parameters::new(controller, version_string("brot3 "))
        .esc_key_exits(false)
        .default_shader_key("Fragment_MandelbrotPow2");

    Ok(easy_shader_runner::run_with_wgsl_shaders(params, &[])?)
}
