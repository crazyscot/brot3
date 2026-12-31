use std::sync::Arc;

use egui::{
    Context,
    epaint::{ClippedPrimitive, textures::TexturesDelta},
};
use egui_winit::{
    State,
    winit::{
        dpi::PhysicalPosition,
        event::{ElementState, MouseButton, WindowEvent},
        window::Window,
    },
};
use num_traits::AsPrimitive;

use crate::{GraphicsContext, controller::ControllerTrait, fps_counter::FpsCounter};

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub escape_exits: bool,
    pub default_shader_key: Option<&'static str>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            escape_exits: true,
            default_shader_key: None,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Copy, Clone)]
pub struct UiState {
    fps: u32,
    #[cfg(not(target_arch = "wasm32"))]
    pub vsync: bool,

    /// Fullscreen is tricky!
    /// On macOS, the keypress Ctrl+Command+F (fullscreen) is handled by the OS.
    /// In other words, the fullscreen state may change for reasons we can't otherwise detect.
    ///
    /// easy-shader-runner sets `fullscreen_active` to reflect the actual fullscreen state.
    pub fullscreen_active: bool,
    /// Controller sets this when it wants to change the state. easy-shader-runner will clear it
    /// once actioned.
    pub fullscreen_requested: Option<bool>,
    pub escape_exits: bool,

    /// When true, hold the previous frame's rendered output and do not present new shader renders.
    /// The flag is controlled by the controller/UI and must be cleared to resume normal rendering.
    pub suppress_render: bool,

    /// Linear resolution of the next shader render, as a fraction of the window: 1.0 is full
    /// resolution. A reduced image is stretched to fill the window; the UI is unaffected.
    /// The controller sets this.
    pub render_scale: f32,

    pub last_elapsed: Option<std::time::Duration>,
    /// The `render_scale` of the pass which `last_elapsed` timed.
    pub last_elapsed_scale: f32,
}

impl UiState {
    #[must_use]
    pub fn new(options: Options) -> Self {
        Self {
            fps: 0,
            #[cfg(not(target_arch = "wasm32"))]
            vsync: true,
            fullscreen_active: false,
            fullscreen_requested: None,
            escape_exits: options.escape_exits,
            suppress_render: false,
            render_scale: 1.0,
            last_elapsed: None,
            last_elapsed_scale: 1.0,
        }
    }

    #[must_use]
    pub fn fps(&self) -> &u32 {
        &self.fps
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self::new(Options::default())
    }
}

pub(crate) struct Ui {
    egui_winit_state: State,
    fps_counter: FpsCounter,
    mouse_routing: MouseRouting,
}

#[derive(Default)]
struct MouseRouting {
    position: Option<PhysicalPosition<f64>>,
    left_consumed: Option<bool>,
    root_available_rect: Option<egui::Rect>,
}

impl MouseRouting {
    fn consumes_event(
        &mut self,
        ctx: &Context,
        event: &WindowEvent,
        pixels_per_point: f32,
        egui_consumed: bool,
    ) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.position = Some(*position);
                self.left_consumed.unwrap_or(egui_consumed)
            }
            WindowEvent::CursorLeft { .. } => {
                self.position = None;
                egui_consumed
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => {
                    // egui-winit's consumed flag can use the previous frame's pointer position.
                    *self.left_consumed.get_or_insert_with(|| {
                        self.position.map_or(egui_consumed, |position| {
                            #[allow(clippy::cast_possible_truncation)]
                            let pos = egui::pos2(
                                position.x as f32 / pixels_per_point,
                                position.y as f32 / pixels_per_point,
                            );
                            ctx.egui_is_using_pointer()
                                || ctx.layer_id_at(pos).is_some_and(|layer| {
                                    if layer.order == egui::Order::Background {
                                        self.root_available_rect
                                            .is_none_or(|rect| !rect.contains(pos))
                                    } else {
                                        true
                                    }
                                })
                        })
                    })
                }
                ElementState::Released => self.left_consumed.take().unwrap_or(egui_consumed),
            },
            _ => egui_consumed,
        }
    }
}

impl Ui {
    pub(crate) fn new(window: &Arc<Window>) -> Self {
        let context = Context::default();
        context.options_mut(|w| w.zoom_with_keyboard = false);
        let viewport_id = context.viewport_id();
        let egui_winit_state = State::new(
            context,
            viewport_id,
            &window,
            Some(window.scale_factor().as_()),
            None,
            None,
        );

        Self {
            egui_winit_state,
            fps_counter: FpsCounter::new(),
            mouse_routing: MouseRouting::default(),
        }
    }

    pub(crate) fn consumes_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        let response = self.egui_winit_state.on_window_event(window, event);
        let ctx = self.egui_winit_state.egui_ctx();
        self.mouse_routing.consumes_event(
            ctx,
            event,
            egui_winit::pixels_per_point(ctx, window),
            response.consumed,
        )
    }

    pub(crate) fn mouse_position(&self) -> Option<PhysicalPosition<f64>> {
        self.mouse_routing.position
    }

    pub(crate) fn prepare<C: ControllerTrait>(
        &mut self,
        window: &Window,
        ui_state: &mut UiState,
        controller: &mut C,
        graphics_context: &GraphicsContext,
    ) -> (Vec<ClippedPrimitive>, TexturesDelta, egui::Rect, f32) {
        ui_state.fps = self.fps_counter.tick();
        let raw_input = self.egui_winit_state.take_egui_input(window);
        let mut available_rect = egui::Rect::NAN;
        let mut root_available_rect = None;
        let full_output = self.egui_winit_state.egui_ctx().run_ui(raw_input, |ui| {
            Self::ui(ui, ui_state, controller, graphics_context);
            available_rect = ui.content_rect();
            // Match egui's background-layer hit test for top-level panels.
            root_available_rect = Some(ui.available_rect_before_wrap());
        });
        self.mouse_routing.root_available_rect = root_available_rect;
        self.egui_winit_state
            .handle_platform_output(window, full_output.platform_output);
        let clipped_primitives = self
            .egui_winit_state
            .egui_ctx()
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        (
            clipped_primitives,
            full_output.textures_delta,
            available_rect,
            self.egui_winit_state.egui_ctx().pixels_per_point(),
        )
    }

    fn ui<C: ControllerTrait>(
        ctx: &Context,
        ui_state: &mut UiState,
        controller: &mut C,
        graphics_context: &GraphicsContext,
    ) {
        controller.ui(ctx, ui_state, graphics_context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_winit::winit::event::DeviceId;

    fn setup() -> (Context, MouseRouting) {
        let ctx = Context::default();
        let mut routing = MouseRouting::default();
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = egui::Area::new(egui::Id::new("menu"))
                    .fixed_pos(egui::pos2(10.0, 10.0))
                    .show(ui.ctx(), |ui| {
                        let _ =
                            ui.allocate_exact_size(egui::vec2(100.0, 100.0), egui::Sense::click());
                    });
                routing.root_available_rect = Some(ui.available_rect_before_wrap());
            });
            output.textures_delta.clear();
        }
        (ctx, routing)
    }

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(x, y),
        }
    }

    fn left(state: ElementState) -> WindowEvent {
        WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: MouseButton::Left,
        }
    }

    #[test]
    fn menu_press_uses_latest_position_and_owns_release() {
        let (ctx, mut routing) = setup();
        assert!(!routing.consumes_event(&ctx, &moved(40.0, 40.0), 2.0, false));
        assert!(routing.consumes_event(&ctx, &left(ElementState::Pressed), 2.0, false));
        assert!(routing.consumes_event(&ctx, &moved(400.0, 400.0), 2.0, false));
        assert!(routing.consumes_event(&ctx, &left(ElementState::Released), 2.0, false));
    }

    #[test]
    fn canvas_drag_keeps_motion_and_release_when_egui_consumes_them() {
        let (ctx, mut routing) = setup();
        assert!(!routing.consumes_event(&ctx, &moved(400.0, 400.0), 2.0, false));
        assert!(!routing.consumes_event(&ctx, &left(ElementState::Pressed), 2.0, true));
        assert!(!routing.consumes_event(&ctx, &moved(40.0, 40.0), 2.0, true));
        assert!(!routing.consumes_event(&ctx, &left(ElementState::Released), 2.0, true));
        assert!(routing.consumes_event(&ctx, &left(ElementState::Pressed), 2.0, false));
    }
}
