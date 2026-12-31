//! Cycle-based benchmarking

#![allow(missing_docs)]

use std::{hint::black_box, sync::LazyLock};

use brot3::data::{NumericType, PushExponent};
use brot3::{
    BigComplexExt as _, CBig, Complex,
    data::{Algorithm, Colourer, FragmentConstants, PointResult},
    engine::{
        self, AlgorithmDetail as _, MandelbrotFamily, MandelbrotPerturbed, RunningConstants,
        RunningVariables,
    },
    maths::{Exponentiator, Power2, Power3, Power4, Power5, Power6, RealPower},
    shader::OverrideConstants,
    state::UiState,
    util::Size,
};
use easy_cast::{Cast as _, CastApprox as _, ConvApprox as _};
use glam::{Vec2, vec2};
use gungraun::{library_benchmark, library_benchmark_group, main};

// ..........................................................

fn it_setup<E: Exponentiator>(e: E) -> RunningConstants<'static, E> {
    RunningConstants::standard_with(Complex::new(-0.75, 0.0), e, Algorithm::Mandelbrot)
}

#[allow(dead_code)]
fn it_alg_setup(algorithm: Algorithm) -> RunningConstants<'static, Power2> {
    RunningConstants::standard_with(Complex::new(-0.75, 0.0), Power2 {}, algorithm)
}

#[library_benchmark]
#[bench::special2(it_setup(Power2{}))]
#[bench::special3(it_setup(Power3{}))]
#[bench::special6(it_setup(Power6{}))]
#[bench::real2(it_setup(RealPower(2.0)))]
#[bench::real3(it_setup(RealPower(3.0)))]
#[bench::real6(it_setup(RealPower(6.0)))]
#[bench::real7(it_setup(RealPower(7.0)))]
#[bench::real20(it_setup(RealPower(20.0)))]
//#[bench::mbar(it_alg_setup(Algorithm::Mandelbar))] // same result as m2
//#[bench::bird(it_alg_setup(Algorithm::BirdOfPrey))] // same result as m2
fn iterate_std<E: Exponentiator>(consts: RunningConstants<'_, E>) {
    let mut vars = RunningVariables::default();
    let mut z = Complex::ZERO;
    MandelbrotFamily::iterate_algorithm(
        black_box(&consts),
        black_box(&mut z),
        black_box(0),
        black_box(&mut vars),
    );
}

static CONSTS_M2_DEFAULT: LazyLock<FragmentConstants> = LazyLock::new(|| FragmentConstants {
    viewport_size: Size::new(800, 600),
    viewport_translate: Vec2::new(-1.0, 0.0).into(),
    ..Default::default()
});

fn prep_render(x: u32, y: u32, constants: &FragmentConstants) -> (Vec2, FragmentConstants) {
    let coord = vec2(f32::conv_approx(x) + 0.5, f32::conv_approx(y) + 0.5);
    let size = constants.viewport_size.as_vec2();
    let pixel_spacing = constants.pixel_spacing();
    let complex_offset = (coord - 0.5 * size) * pixel_spacing;
    (complex_offset, *constants)
}

#[library_benchmark]
#[bench::small_iters(prep_render(40, 58, &CONSTS_M2_DEFAULT))] // iters = 2
#[bench::large_iters(prep_render(539,200, &CONSTS_M2_DEFAULT))] // iters = 97
#[bench::in_set(prep_render(497,311, &CONSTS_M2_DEFAULT))] // the full default 250
fn render_point(params: (Vec2, FragmentConstants)) {
    let (complex_offset, constants) = params;
    let render_data = engine::render(
        &constants,
        &OverrideConstants::default(),
        complex_offset,
        &[], // perturbation reference points
    );
    let _ = black_box(render_data);
}

const MAXITER_REFPOINTS: usize = 250;

fn prep_bigcomplex(filename: &str) -> CBig {
    let state = UiState::load_json(&filename).expect("Failed to load state");
    state.viewport_translate
}

#[library_benchmark]
#[bench::in_set(prep_bigcomplex("../data/m2-minibrot-perturbation-neon.json"))]
fn reference_points(centre: CBig) {
    let mut points = Vec::with_capacity(MAXITER_REFPOINTS);
    // The precision required depends on the zoom; use enough for the deepest zoom supported.
    engine::mandelbrot_perturbed_compute_reference_iters(
        &mut points,
        &centre,
        Algorithm::Mandelbrot,
        PushExponent::default(),
        MAXITER_REFPOINTS.cast(),
        192,
    );
}

struct PerturbedSetup<'a> {
    constants: RunningConstants<'a, Power2>,
    reference_points: Vec<brot3::data::ReferencePoint>,
}

impl PerturbedSetup<'_> {
    fn new(filename: &str, x: u32, y: u32) -> PerturbedSetup<'_> {
        let state = UiState::load_json(&filename).expect("Failed to load state");

        let mut reference_points = Vec::with_capacity(MAXITER_REFPOINTS);
        engine::mandelbrot_perturbed_compute_reference_iters(
            &mut reference_points,
            &state.viewport_translate,
            Algorithm::Mandelbrot,
            PushExponent::default(),
            MAXITER_REFPOINTS.cast(),
            state.precision_bits(),
        );

        // viewport pixel size e.g. 1920x1080
        let viewport_size = vec2(800.0, 600.0);
        // pixel address within the viewport
        let pixel_address = vec2(x.cast_approx(), y.cast_approx());
        let constants = FragmentConstants::from(&state);
        // convert pixel coordinates to complex units such that (0,0) is at the centre of the
        // viewport
        let complex_offset = (pixel_address - 0.5 * viewport_size) * constants.pixel_spacing();

        PerturbedSetup {
            constants: RunningConstants::perturbed_with(
                state.viewport_translate.as_vec2().into(),
                Power2 {},
                Algorithm::Mandelbrot,
                complex_offset.into(),
                &[],
            ),
            reference_points,
        }
    }
}

#[library_benchmark]
#[bench::deepzoom(PerturbedSetup::new("../data/m2-minibrot-perturbation-neon.json", 322, 246))]
fn iterate_perturbed(setup: PerturbedSetup<'_>) {
    let mut vars = RunningVariables::default();
    let mut consts = setup.constants;
    consts.reference_points = &setup.reference_points;
    MandelbrotPerturbed::prepare_vars(&consts, &mut vars);
    let mut z = Complex::ZERO;
    // This is a single iteration, so the numbers are quite small.
    MandelbrotPerturbed::iterate_algorithm(
        black_box(&consts),
        black_box(&mut z),
        black_box(0),
        black_box(&mut vars),
    );
}

library_benchmark_group!(
    name = fractal,
    benchmarks = [
        iterate_std,
        render_point,
        reference_points,
        iterate_perturbed
    ]
);

// ..........................................................

fn col(colourer: Colourer) -> (FragmentConstants, OverrideConstants) {
    let consts = *CONSTS_M2_DEFAULT;
    let override_consts = OverrideConstants {
        colourer,
        ..Default::default()
    };
    (consts, override_consts)
}

static COLOUR_DATA: LazyLock<PointResult> = LazyLock::new(|| {
    PointResult::new(
        9,
        0.929,
        -1.249,
        10.367,
        brot3::data::BoundaryClass::NotClose,
    )
});

#[library_benchmark]
#[bench::icyblue(col(Colourer::IcyBlue), &COLOUR_DATA)]
#[bench::olc(col(Colourer::OneLoneCoder), &COLOUR_DATA)]
#[bench::neon2(col(Colourer::Neon2), &COLOUR_DATA)]
#[bench::blackfade(col(Colourer::BlackFade), &COLOUR_DATA)]
#[bench::whitefade(col(Colourer::WhiteFade), &COLOUR_DATA)]
#[bench::mandy(col(Colourer::Mandy), &COLOUR_DATA)]
fn colour_pt(
    (consts, override_consts): (FragmentConstants, OverrideConstants),
    data: &PointResult,
) {
    let colour = engine::colour_data(
        black_box(*data),
        black_box(&consts),
        black_box(&override_consts),
    );
    let _ = black_box(colour);
}

#[library_benchmark]
fn hsl_to_rgb() {
    let hsl = brot3::util::Hsl::new(128.0, 100.0, 100.0);
    let _ = black_box(brot3::util::RgbVec::from(black_box(hsl)));
}

library_benchmark_group!(name = colour, benchmarks = [colour_pt, hsl_to_rgb]);

// ..........................................................

#[library_benchmark]
#[bench::p2(Power2{})]
#[bench::p3(Power3{})]
#[bench::p4(Power4{})]
#[bench::p5(Power5{})]
#[bench::p6(Power6{})]
#[bench::r_m20(RealPower(-20.0))]
#[bench::r1(RealPower(1.0))]
#[bench::r2(RealPower(2.0))]
#[bench::r2p1(RealPower(2.1))]
#[bench::r3(RealPower(3.0))]
#[bench::r6(RealPower(6.0))]
#[bench::r10(RealPower(10.0))]
#[bench::r20(RealPower(20.0))]
fn exponent<E: Exponentiator>(e: E) {
    let z = Complex::new(0.5, -0.5);
    let _ = black_box(e.apply_to(black_box(z)));
}

#[library_benchmark]
#[bench::one(1)]
#[bench::two(2)]
fn is_multiple_of(i: u32) {
    let _ = black_box(i).is_multiple_of(black_box(2));
}

fn imo2_bithack(i: u32) -> bool {
    (i & 1) == 0
}

#[library_benchmark]
#[bench::one(1)]
#[bench::two(2)]
fn is_multiple_of_bithack(i: u32) {
    let _ = black_box(imo2_bithack(black_box(i)));
}

library_benchmark_group!(
    name = maths,
    benchmarks = [exponent, is_multiple_of, is_multiple_of_bithack,]
);

// ..........................................................

fn frame_consts(power: i32) -> (FragmentConstants, OverrideConstants) {
    let consts = FragmentConstants {
        viewport_size: Size::new(100, 100),
        ..*CONSTS_M2_DEFAULT
    };
    let ovc = OverrideConstants {
        exponent: PushExponent {
            typ: NumericType::Integer.into(),
            int: power,
            real: 0.0,
        },
        ..Default::default()
    };
    (consts, ovc)
}

#[library_benchmark]
#[bench::p2(frame_consts(2))]
#[bench::p3(frame_consts(3))]
#[bench::p6(frame_consts(6))]
#[bench::p7(frame_consts(7))]
#[bench::p8(frame_consts(8))]
fn whole_frame((consts, ovc): (FragmentConstants, OverrideConstants)) {
    // let _ = black_box(imo2_bithack(black_box(i)));

    let _ = black_box(brot3::util::render_frame(&consts, &ovc, &[], false));
}

library_benchmark_group!(name = frame, benchmarks = [whole_frame]);

// ..........................................................

main!(library_benchmark_groups = fractal, colour, maths, frame);
