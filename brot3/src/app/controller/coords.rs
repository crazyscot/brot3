//! Co-ordinates readout, inspector and wrangling
// (c) 2025 Ross Younger

use crate::{
    BigComplexExt as _, dynfmt,
    engine::{DEFAULT_FRACTAL_PLANE_SIZE, NOMINAL_WINDOW_SIZE},
    shader::OverrideConstants,
};
use easy_cast::CastApprox as _;
use easy_shader_runner::{ControllerTrait, egui};

/// "Radius" of the inspector marker diamond, in physical pixels
const INSPECTOR_MARKER_SIZE: f32 = 9.;

#[allow(unused_results)]
impl super::Controller {
    /// Calculates the decimal precision required to satisfactorily express a fractal part
    /// co-ordinate.
    ///
    /// We need two guard digits to correctly reconstruct to desired accuracy.
    /// <http://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html#693> refers.
    fn precision_digits(&self) -> usize {
        ((0.0 - self.pixel_complex_size().log10()).ceil() + 2.0)
            .try_cast_approx()
            .unwrap_or(2)
    }

    pub(crate) fn coords_window(&mut self, ctx: &egui::Context) {
        // Don't render this on the first pass before we know the window size. That gives it a bad
        // default position (and viewport_size is 0, so pixel_complex_size is inf, so we fail to
        // compute a sensible number of precision digits).
        if self.state.viewport_size.y == 0 {
            return;
        }
        let precision = self.precision_digits();
        egui::Window::new("coords")
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_TOP, [-10.0, 10.0])
            .show(ctx, |ui| {
                ui.set_width(10.); // hack: ensures the separator doesn't inflate the window
                egui::Grid::new("coords_position").show(ui, |ui| {
                    ui.label(egui::RichText::new("Centre").italics());
                    ui.end_row();
                    ui.label("Fractal X (Re)");
                    ui.monospace(dynfmt!(
                        self.state.viewport_translate.re().to_f64().value(),
                        precision
                    ));
                    ui.end_row();
                    ui.label("Fractal Y (Im)");
                    ui.monospace(dynfmt!(
                        self.state.viewport_translate.im().to_f64().value(),
                        precision
                    ));
                    ui.end_row();
                    ui.label("Zoom");
                    ui.monospace(self.state.viewport_zoom.display_string(
                        DEFAULT_FRACTAL_PLANE_SIZE,
                        NOMINAL_WINDOW_SIZE.y,
                        self.state.viewport_size.y,
                    ));
                    ui.end_row();

                    ui.label("Mode");
                    if self.perturbation_mode {
                        ui.label(format!(
                            "Perturbation{}",
                            if self.force_perturb { "*" } else { "" }
                        ));
                    } else {
                        ui.label("Standard");
                    }
                    ui.end_row();
                    if self.perturbation_mode {
                        ui.label("Ref points");
                        ui.monospace(self.perturbation.points.len().to_string());
                        ui.end_row();
                    } else if self.force_perturb {
                        ui.label("");
                        ui.end_row();
                    }
                });

                if self.show_shader {
                    ui.separator();
                    ui.label(egui::RichText::new("Shader").italics());
                    ui.label(
                        self.current_shader_key()
                            .unwrap_or(std::borrow::Cow::Borrowed("unknown")),
                    );
                }

                if self.inspector.active {
                    ui.separator();
                    self.show_inspector_data(ui, precision);
                }
            });
    }

    fn show_inspector_data(&mut self, ui: &mut egui::Ui, precision: usize) {
        ui.label(egui::RichText::new("Marked position").italics());
        egui::Grid::new("inspect_position").show(ui, |ui| {
            let pixel_address = self
                .complex_point_to_pixel(&self.inspector.position)
                .as_uvec2();
            ui.label("Pixel");
            ui.monospace(format!("{}, {}", pixel_address.x, pixel_address.y));
            ui.end_row();

            let complex_pos = &self.inspector.position;
            ui.label("X (Re)");
            ui.monospace(dynfmt!(complex_pos.re().to_f64().value(), precision));
            ui.end_row();
            ui.label("Y (Im)");
            ui.monospace(dynfmt!(complex_pos.im().to_f64().value(), precision));
            ui.end_row();
            let inside: bool = self.inspector.data.inside();
            if self.state.iteration_cull {
                ui.label("Iterations (culled)");
            } else {
                ui.label("Iterations");
            }
            if inside {
                ui.monospace("∞");
            } else {
                // We only need to report in standard precision for iterations
                ui.monospace(dynfmt!(
                    self.inspector.data.iters(self.state.palette.smooth_colour),
                    6
                ));
            }
            ui.end_row();
            ui.label("Boundary");
            ui.label(self.inspector.data.boundary.to_string());
            ui.end_row();
            ui.label("Final angle");
            ui.monospace(dynfmt!(self.inspector.data.angle()));
            ui.end_row();
            ui.label("Final radius");
            ui.monospace(dynfmt!(self.inspector.data.radius_sqr().sqrt()));
            ui.end_row();
        });
        if ui.button("Close inspector").clicked() {
            self.inspector.active = false;
        }
    }

    /// Paints the marker over the fractal at full resolution, underneath any windows
    pub(crate) fn draw_inspector_marker(&self, ctx: &egui::Context) {
        if !self.inspector.active {
            return;
        }
        let scale = ctx.pixels_per_point();
        let pixel = self
            .complex_point_to_pixel(&self.inspector.position)
            .as_vec2();
        // The fractal fills the content rect
        let centre = ctx.content_rect().min + egui::vec2(pixel.x, pixel.y) / scale;
        let painter = ctx.layer_painter(egui::LayerId::background());
        for (size, colour) in [
            (INSPECTOR_MARKER_SIZE, egui::Color32::WHITE),
            (INSPECTOR_MARKER_SIZE * 0.667, egui::Color32::BLACK),
        ] {
            let r = size / scale;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    centre + egui::vec2(0., -r),
                    centre + egui::vec2(r, 0.),
                    centre + egui::vec2(0., r),
                    centre + egui::vec2(-r, 0.),
                ],
                colour,
                egui::Stroke::NONE,
            ));
        }
    }

    pub(crate) fn mouse_on_marker(&self) -> bool {
        self.inspector.active
            && self
                .mouse_position
                .distance_squared(self.complex_point_to_pixel(&self.inspector.position))
                < f64::from(INSPECTOR_MARKER_SIZE) * f64::from(INSPECTOR_MARKER_SIZE)
    }

    pub(crate) fn set_mouse_pointer(&mut self, ctx: &egui::Context) {
        if self.inspector.dragging {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if self.mouse_on_marker() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        } else {
            ctx.set_cursor_icon(egui::CursorIcon::Default);
        }
    }

    pub(crate) fn update_inspector(&mut self) {
        self.inspector.stale = false;
        let consts = self.fragment_constants(false);
        let override_consts = OverrideConstants::from(&self.state);
        let offset = (&self.inspector.position - &self.state.viewport_translate).as_vec2();
        self.inspector.data =
            crate::engine::render(&consts, &override_consts, offset, &self.perturbation.points);
    }
}
