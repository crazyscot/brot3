//! Command line argument definitions
// (c) 2025 Ross Younger

use std::{num::NonZeroUsize, path::PathBuf, str::FromStr};

use crate::{
    BigComplexExt, CBig,
    app::save::Renderer,
    data::{Algorithm, Colourer, Modifier, PushExponent},
    engine::DEFAULT_FRACTAL_PLANE_SIZE,
    state::{self, UiState},
    util::Size,
};
use clap::builder::{
    Styles,
    styling::{AnsiColor, Color, Style},
};

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, clap::Parser, Clone, Default)]
#[command(styles=CLAP_STYLES)]
/// Yet Another Fractal Plotter
pub(crate) struct Args {
    #[arg(short = 'V', long, help = "Print version")]
    pub version: bool,

    /// Causes the UI window to start up in fullscreen
    #[arg(long)]
    pub fullscreen: bool,

    /// Starts up with the controls hidden (press F2 to show them)
    #[arg(long)]
    pub no_controls: bool,

    /// Selects the fractal algorithm to use (default: Mandelbrot)
    #[arg(
        short = 'F',
        long,
        alias = "fractal",
        value_name = "NAME",
        ignore_case = true,
        help_heading("Fractal")
    )]
    pub fractal: Option<Algorithm>,

    /// Selects the colouring algorithm to use (default: Neon2)
    #[arg(
        short = 'C',
        long,
        alias = "colorer",
        value_name = "NAME",
        ignore_case = true,
        help_heading("Colouring")
    )]
    pub colourer: Option<Colourer>,

    /// Specifies discrete colouring (default: smooth)
    #[arg(short = 'd', long, help_heading("Colouring"))]
    pub discrete_colour: bool,

    /// Selects the brightness rendering style to use (default: Standard)
    #[arg(
        long,
        alias = "color-brightness-style",
        value_name = "NAME",
        ignore_case = true,
        help_heading("Colouring")
    )]
    pub brightness_style: Option<Modifier>,

    /// Overrides the point cache size autodetection, in the format "x,y" (e.g. "1920,1080")
    ///
    /// The cache is normally set up to suit the largest available monitor detected.
    /// If the detection fails or you have an unusual setup, it may be necessary to override.
    ///
    /// The maximum available cache size is determined at runtime by the GPU driver.
    #[arg(long, value_name = "WIDTH,HEIGHT")]
    pub cache_size: Option<LocalUVec2>,

    /// Uses parameters in the given file on startup, instead of the defaults.
    ///
    /// Any fractal and colouring arguments given override the values in the file.
    #[arg(short = 'i', long, value_name = "FILENAME")]
    pub input: Option<PathBuf>,

    /// Renders the fractal to an image file instead of showing the UI.
    /// This option specifies the output file.
    ///
    /// This will render the same image that would be shown in the UI.
    #[arg(short = 'o', long, value_name = "FILENAME")]
    pub output: Option<PathBuf>,

    /// The size of the output image when using --output. This is in the format "WIDTH,HEIGHT"
    /// (e.g. "1920,1080").
    #[arg(long, value_name = "WIDTH,HEIGHT", requires = "output")]
    pub size: Option<Size>,

    /// Renders the output image on the CPU, instead of the GPU
    #[arg(long, requires = "output", help_heading("Output"))]
    pub cpu: bool,

    /// The number of threads to use with --cpu (default: all cores)
    #[arg(long, value_name = "NUMBER", requires = "cpu", help_heading("Output"))]
    pub threads: Option<NonZeroUsize>,

    /// The maximum number of iterations to use
    #[arg(short('I'), long, value_name = "NUMBER", help_heading("Fractal"))]
    pub max_iterations: Option<u32>,

    /// The centre point of the plot, e.g. -1-1i.
    #[arg(
        short = 'c',
        long,
        value_name = "COMPLEX",
        allow_hyphen_values(true),
        value_parser = <CBig as BigComplexExt>::from_str_b3,
        help_heading("Fractal")
    )]
    pub(crate) centre: Option<crate::CBig>,

    /// The zoom depth of the plot, e.g. 1e16
    #[arg(short = 'z', long, value_name = "NUMBER", help_heading("Fractal"))]
    pub(crate) zoom: Option<f64>,

    /// The exponent to use for the fractal algorithm, e.g. 2 for the standard Mandelbrot set, 3
    /// for the cubic variant, etc. (default: 2)
    #[arg(short = 'e', long, value_name = "NUMBER", help_heading("Fractal"))]
    pub exponent: Option<PushExponent>,

    #[arg(
        short = 'Z',
        long,
        default_value = "fast",
        value_name = "LEVEL",
        ignore_case = true,
        help_heading("Output")
    )]
    /// The compression level to use when saving PNG images.
    pub compress: PngCompression,

    /// If set, starts up the inspector at the specified pixel position. This is in the format "X,Y"
    /// (e.g. "1920,1080").
    #[arg(long, value_name = "X,Y")]
    pub inspect: Option<Size>,

    #[arg(hide = true, long)]
    pub debug_wgsl: bool,
    #[arg(hide = true, long)]
    pub debug_compute: bool,
}

// Sigh! png::Compression does not implement FromStr. So we map to it.
#[derive(Debug, Default, Clone, Copy, PartialEq, clap::ValueEnum)]
pub enum PngCompression {
    /// No compression
    None,
    /// Extremely fast compression but relatively large files
    Fastest,
    #[default]
    /// Very fast compression, with a good decompression ratio
    Fast,
    /// Balances encoding speed and compression ratio
    Balanced,
    /// Slow compression, slightly smaller files than Balanced
    High,
}

impl From<PngCompression> for png::Compression {
    fn from(value: PngCompression) -> Self {
        match value {
            PngCompression::None => png::Compression::NoCompression,
            PngCompression::Fastest => png::Compression::Fastest,
            PngCompression::Fast => png::Compression::Fast,
            PngCompression::Balanced => png::Compression::Balanced,
            PngCompression::High => png::Compression::High,
        }
    }
}

// A simple tuple struct to represent a 2D u32 vector.
// You can also use a custom struct if you prefer named fields.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct LocalUVec2(pub u32, pub u32);

// Implement FromStr for UVec2 to use the standard parse() method.
// This allows clap's built-in value_parser! macro to work seamlessly.
impl FromStr for LocalUVec2 {
    // Use a String for a simple error type
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 2 {
            return Err(format!("'{s}' is not in the format 'u32,u32'"));
        }

        let x = parts[0]
            .parse::<u32>()
            .map_err(|e| format!("Invalid x value: {e}"))?;
        let y = parts[1]
            .parse::<u32>()
            .map_err(|e| format!("Invalid y value: {e}"))?;

        Ok(LocalUVec2(x, y))
    }
}

impl From<LocalUVec2> for glam::UVec2 {
    fn from(value: LocalUVec2) -> Self {
        Self {
            x: value.0,
            y: value.1,
        }
    }
}

impl Args {
    pub(crate) fn renderer(&self) -> Renderer {
        if self.cpu {
            Renderer::Cpu {
                threads: self.threads,
            }
        } else {
            Renderer::Gpu
        }
    }

    /// The state to start with: the system defaults, overlaid with the input file (if given),
    /// overlaid with any arguments given.
    pub(crate) fn initial_state(&self) -> Result<UiState, state::Error> {
        let mut state = match &self.input {
            Some(path) => UiState::load_magic(path)?,
            None => UiState::default(),
        };
        self.apply_to(&mut state);
        Ok(state)
    }

    /// Overwrites those parts of `state` for which an argument was given.
    pub(crate) fn apply_to(&self, state: &mut UiState) {
        if let Some(algorithm) = self.fractal {
            state.algorithm = algorithm;
        }
        if let Some(colourer) = self.colourer {
            state.palette.colourer = colourer;
        }
        if self.discrete_colour {
            state.palette.smooth_colour = false;
        }
        if let Some(style) = self.brightness_style {
            state.palette.brightness_style = style;
        }
        if let Some(max_iter) = self.max_iterations {
            state.max_iter = max_iter;
        }
        if let Some(centre) = &self.centre {
            state.viewport_translate = centre.clone();
        }
        if let Some(zoom) = self.zoom {
            state.viewport_zoom = (zoom / DEFAULT_FRACTAL_PLANE_SIZE).into();
        }
        if let Some(exponent) = self.exponent {
            state.exponent = exponent;
        }
    }
}

// CLI styling for clap.
// We don't need to make this conditional, as clap already reads the CLICOLOR environment variables.
pub(crate) const CLAP_STYLES: Styles = Styles::styled()
    .usage(
        Style::new()
            .bold()
            .underline()
            .fg_color(Some(Color::Ansi(AnsiColor::Yellow))),
    )
    .header(
        Style::new()
            .bold()
            .underline()
            .fg_color(Some(Color::Ansi(AnsiColor::Yellow))),
    )
    .literal(Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green))))
    .invalid(
        Style::new()
            .bold()
            .fg_color(Some(Color::Ansi(AnsiColor::Red))),
    )
    .error(
        Style::new()
            .bold()
            .fg_color(Some(Color::Ansi(AnsiColor::Red))),
    )
    .valid(
        Style::new()
            .bold()
            .underline()
            .fg_color(Some(Color::Ansi(AnsiColor::Green))),
    )
    .placeholder(Style::new().fg_color(Some(Color::Ansi(AnsiColor::Cyan))));

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use clap::Parser as _;

    use super::Args;
    use crate::{
        app::save::Renderer,
        data::{Algorithm, Colourer, Modifier, PushExponent},
        state::UiState,
    };

    fn saved_state() -> UiState {
        let mut state = UiState {
            algorithm: Algorithm::Celtic,
            max_iter: 1234,
            exponent: PushExponent::try_from(3).unwrap(),
            ..Default::default()
        };
        state.palette.colourer = Colourer::Mandy;
        state.palette.brightness_style = Modifier::Filaments;
        state.palette.smooth_colour = false;
        state.palette.gradient = 2.0;
        state
    }

    #[test]
    fn absent_args_change_nothing() {
        let mut state = saved_state();
        Args::parse_from(["brot3"]).apply_to(&mut state);
        assert_eq!(state, saved_state());
        assert_eq!(
            Args::parse_from(["brot3"]).initial_state().unwrap(),
            UiState::default()
        );
        assert_eq!(UiState::default().palette.colourer, Colourer::Neon2);
    }

    #[test]
    fn given_args_override_only_their_own_fields() {
        let mut state = saved_state();
        // Explicitly giving a default value still overrides
        Args::parse_from(["brot3", "-C", "Neon2", "-e", "2", "-I", "99"]).apply_to(&mut state);
        let mut expected = saved_state();
        expected.palette.colourer = Colourer::Neon2;
        expected.exponent = PushExponent::default();
        expected.max_iter = 99;
        assert_eq!(state, expected);
    }

    #[test]
    fn enum_values_ignore_case() {
        let args = Args::parse_from([
            "brot3",
            "-F",
            "burningship",
            "-C",
            "ICYBLUE",
            "--brightness-style",
            "finalangle",
            "-Z",
            "High",
        ]);
        assert_eq!(args.fractal, Some(Algorithm::BurningShip));
        assert_eq!(args.colourer, Some(Colourer::IcyBlue));
        assert_eq!(args.brightness_style, Some(Modifier::FinalAngle));
    }

    #[test]
    fn renderer_selection() {
        let renderer = |extra: &[&str]| {
            Args::try_parse_from(["brot3", "-o", "x.png"].iter().chain(extra)).map(|a| a.renderer())
        };
        assert_eq!(renderer(&[]).unwrap(), Renderer::Gpu);
        assert_eq!(
            renderer(&["--cpu"]).unwrap(),
            Renderer::Cpu { threads: None }
        );
        assert_eq!(
            renderer(&["--cpu", "--threads", "3"]).unwrap(),
            Renderer::Cpu {
                threads: NonZeroUsize::new(3)
            }
        );
        assert!(renderer(&["--threads", "3"]).is_err());
        assert!(renderer(&["--cpu", "--threads", "0"]).is_err());
        assert!(Args::try_parse_from(["brot3", "--cpu"]).is_err());
    }
}
