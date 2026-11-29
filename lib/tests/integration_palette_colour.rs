#![allow(missing_docs, clippy::float_cmp)]

use brot3_lib::{
    data::{Algorithm, Colourer, FragmentConstants, Modifier, PushExponent, UIPalette},
    make_bigcomplex,
    ui::{UiState, ViewportZoom},
    wgsl::OverrideConstants,
};
use glam::uvec2;

fn test_ui_state() -> UiState {
    UiState {
        viewport_translate: make_bigcomplex!(-0.75, 0.1),
        viewport_zoom: ViewportZoom::from(2.5_f32),
        algorithm: Algorithm::Mandelbrot,
        max_iter: 256,
        palette: UIPalette::default(),
        exponent: PushExponent::default(),
        iteration_cull: false,
        viewport_size: uvec2(800, 600),
    }
}

#[test]
fn palette_gradient_preserved_in_constants() {
    let gradient_values = vec![0.0, 1.0, 2.5, 5.0, 10.0];

    for gradient in gradient_values {
        let mut state = test_ui_state();
        state.palette.gradient = gradient;

        let consts = FragmentConstants::from(&state);

        assert_eq!(
            consts.palette.gradient, gradient,
            "Gradient {gradient} should be preserved",
        );
    }
}

#[test]
fn palette_colourer_variants() {
    let colourers = vec![Colourer::BlackFade, Colourer::IcyBlue, Colourer::Neon2];

    for colourer in colourers {
        let mut state = test_ui_state();
        *state.palette.colourer = colourer;

        let consts = OverrideConstants::from(&state);

        assert_eq!(
            consts.colourer, colourer,
            "Colourer {colourer:?} should be preserved",
        );
    }
}

#[test]
fn distance_estimate_flag_with_filaments_modifier() {
    use brot3_lib::data::Flags;

    let mut state = test_ui_state();
    // Default has no filaments modifier
    let consts = FragmentConstants::from(&state);
    assert!(!consts.flags.contains(Flags::DISTANCE_ESTIMATE));

    // Add filaments to brightness_style
    *state.palette.brightness_style = Modifier::Filaments;
    let consts = FragmentConstants::from(&state);
    assert!(
        consts.flags.contains(Flags::DISTANCE_ESTIMATE),
        "Distance estimate should be enabled with Filaments brightness"
    );
}
