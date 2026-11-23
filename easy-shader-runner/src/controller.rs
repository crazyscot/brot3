use std::borrow::Cow;

use egui_winit::winit::{
    event::{ElementState, KeyEvent, Modifiers, MouseButton, TouchPhase},
    event_loop::ActiveEventLoop,
};
#[cfg(feature = "compute")]
use glam::UVec3;
use glam::{DVec2, UVec2, Vec2, u32, u64};

use crate::GraphicsContext;

pub trait ControllerTrait: 'static {
    fn resize(&mut self, _size: UVec2);

    fn touch(&mut self, _id: u64, _phase: TouchPhase, _position: DVec2) {}

    fn mouse_move(&mut self, _position: DVec2) {}

    fn mouse_scroll(&mut self, _delta: DVec2) {}

    fn mouse_input(&mut self, _state: ElementState, _button: MouseButton) {}

    fn keyboard_input(&mut self, _key: KeyEvent) {}

    fn modifiers_changed(&mut self, _mods: Modifiers) {}

    fn prepare_render(
        &mut self,
        gfx_ctx: &GraphicsContext,
        offset: Vec2,
    ) -> impl bytemuck::NoUninit;

    /// Run the compute shader after rendering
    #[cfg(feature = "compute")]
    fn update<
        F: Fn(
            UVec3, // dimensions
            UVec3, // threads (same as declared in compute shader)
            &[u8], // push_constants
        ),
    >(
        &mut self,
        _gfx_ctx: &GraphicsContext,
        _compute: F,
        _allowed_duration: f32,
    ) {
    }

    fn describe_bind_groups(
        &mut self,
        _gfx_ctx: &GraphicsContext,
    ) -> (Vec<wgpu::BindGroupLayout>, Vec<wgpu::BindGroup>) {
        (vec![], vec![])
    }

    fn describe_vertex_buffer_layouts(
        &mut self,
        _gfx_ctx: &GraphicsContext,
    ) -> Vec<Option<wgpu::VertexBufferLayout<'static>>> {
        vec![]
    }

    /// Called every frame.
    /// return Vertex buffer and number of vertices as well as Index buffer and number of indices
    #[allow(clippy::type_complexity)]
    fn get_vertex_index_buffer(
        &self,
    ) -> (Option<(&wgpu::Buffer, u32)>, Option<(&wgpu::Buffer, u32)>) {
        (None, None)
    }

    fn describe_wgpu_features_and_limits(
        &self,
        _supported_features: wgpu::Features,
        _supported_limits: wgpu::Limits,
    ) -> (wgpu::Features, wgpu::Limits) {
        (wgpu::Features::default(), wgpu::Limits::default())
    }

    fn ui(
        &mut self,
        _ctx: &egui::Context,
        _ui_state: &mut crate::ui::UiState,
        _gfx_ctx: &GraphicsContext,
    ) {
    }

    fn current_shader_key(&self) -> Option<std::borrow::Cow<'static, str>> {
        None
    }

    /// Supplies WGSL source for a shader key the runner does not know about yet.
    /// Called when `current_shader_key` names an unregistered shader; the result is cached under
    /// that key.
    fn shader_source(&mut self, _key: &str) -> Option<String> {
        None
    }

    /// Returns the shader constants as a slice of name-value pairs.
    fn current_shader_constants(&self) -> Cow<'_, [(&'static str, f64)]> {
        Cow::Borrowed(&[])
    }

    #[cfg(all(feature = "hot-reload-shader", not(target_arch = "wasm32")))]
    fn new_shader_module(&mut self, _shader_key: std::borrow::Cow<'static, str>) {}

    fn loaded_wgsl_module(&mut self, _shader_key: std::borrow::Cow<'static, str>) {}

    /// This callback is invoked during initialision, before the wgpu context is created.
    /// For example, it allows you to detect the available screen resolutions before the shader is
    /// first launched.
    fn app_resumed(&mut self, _event_loop: &ActiveEventLoop) {}
}
