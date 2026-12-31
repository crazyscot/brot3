use std::sync::Arc;

use egui_winit::winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{
        ElementState, KeyEvent, Modifiers, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
    },
    event_loop::{ActiveEventLoop, EventLoopProxy, OwnedDisplayHandle},
    keyboard::{Key, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

use crate::{
    Parameters, ShaderDescriptor,
    context::GraphicsContext,
    controller::ControllerTrait,
    render_pass::RenderPass,
    ui::{Ui, UiState},
    user_event::CustomEvent,
};

pub(crate) struct Graphics<C: ControllerTrait> {
    rpass: RenderPass,
    ctx: GraphicsContext,
    controller: C,
    ui: Ui,
    ui_state: UiState,
    window: Arc<Window>,
}

pub(crate) struct Builder<C: ControllerTrait + Send> {
    event_proxy: EventLoopProxy<CustomEvent<C>>,
    shaders: Vec<ShaderDescriptor>,
    params: Parameters<C>,
}

pub(crate) enum App<C: ControllerTrait + Send> {
    Builder(Builder<C>),
    Building(#[cfg(target_arch = "wasm32")] Option<PhysicalSize<u32>>),
    Graphics(Box<Graphics<C>>),
}

impl<C: ControllerTrait + Send> App<C> {
    pub(crate) fn new(
        event_proxy: EventLoopProxy<CustomEvent<C>>,
        shaders: Vec<ShaderDescriptor>,
        params: crate::Parameters<C>,
    ) -> Self {
        Self::Builder(Builder {
            event_proxy,
            shaders,
            params,
        })
    }

    pub(crate) fn resize(&mut self, size: PhysicalSize<u32>) {
        let Self::Graphics(gfx) = self else {
            #[cfg(target_arch = "wasm32")]
            if let Self::Building(_) = self {
                *self = Self::Building(Some(size));
            }
            return;
        };
        if size.width != 0 && size.height != 0 {
            gfx.ctx.config.width = size.width;
            gfx.ctx.config.height = size.height;
            gfx.ctx.surface.configure(&gfx.ctx.device, &gfx.ctx.config);
        }
    }

    pub(crate) fn keyboard_input(&mut self, event: KeyEvent) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        gfx.controller.keyboard_input(event);
    }

    pub(crate) fn modifiers_changed(&mut self, event: Modifiers) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        gfx.controller.modifiers_changed(event);
    }

    pub(crate) fn mouse_input(&mut self, state: ElementState, button: MouseButton) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        gfx.controller.mouse_input(state, button);
    }

    pub(crate) fn touch(&mut self, id: u64, phase: TouchPhase, location: PhysicalPosition<f64>) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        gfx.controller
            .touch(id, phase, glam::dvec2(location.x, location.y));
    }

    pub(crate) fn mouse_move(&mut self, position: PhysicalPosition<f64>) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        let position = glam::dvec2(position.x, position.y) - gfx.rpass.shader_offset().as_dvec2();
        gfx.controller.mouse_move(position);
    }

    pub(crate) fn mouse_scroll(&mut self, delta: MouseScrollDelta) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        let delta = match delta {
            MouseScrollDelta::LineDelta(x, y) => glam::dvec2(f64::from(x), f64::from(y)),
            MouseScrollDelta::PixelDelta(p) => glam::dvec2(p.x, p.y) * 0.02,
        };
        #[cfg(target_arch = "wasm32")]
        let delta = delta * 0.2777778;
        gfx.controller.mouse_scroll(delta);
    }

    #[cfg(feature = "compute")]
    pub(crate) fn update(&mut self) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        #[allow(clippy::cast_precision_loss)]
        let frame_time = gfx
            .window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz().map(|x| x as f32 / 1000.0))
            .unwrap_or(60.0)
            .recip();
        gfx.controller.update(
            &gfx.ctx,
            |dimensions, threads, push_constants| {
                gfx.rpass
                    .compute(&gfx.ctx, dimensions, threads, push_constants);
            },
            frame_time,
        );
    }

    pub(crate) fn render(&mut self) -> bool {
        let Self::Graphics(gfx) = self else {
            return true;
        };
        gfx.window.request_redraw();
        let result = gfx.rpass.render(
            &mut gfx.ctx,
            &gfx.window,
            &mut gfx.ui,
            &mut gfx.ui_state,
            &mut gfx.controller,
        );
        #[cfg(not(target_arch = "wasm32"))]
        gfx.ctx.set_vsync(gfx.ui_state.vsync);
        gfx.ui_state.last_elapsed = gfx.rpass.last_elapsed;
        gfx.ui_state.last_elapsed_scale = gfx.rpass.last_elapsed_scale;
        gfx.ctx.invalid = false;

        // Fullscreen is tricky!
        // On macOS, the keypress Ctrl+Command+F (fullscreen) is handled by the OS.
        // In other words, the fullscreen state may change for reasons we can't otherwise detect.

        if let Some(should_be_fullscreen) = gfx.ui_state.fullscreen_requested {
            // This is an event that tells us the application wishes to assert the fullscreen state.
            if should_be_fullscreen {
                let _ = gfx.window.current_monitor().map(|monitor| {
                    monitor.video_modes().next().map(|mode| {
                        if cfg!(any(target_os = "macos", unix)) {
                            gfx.window
                                .set_fullscreen(Some(Fullscreen::Borderless(Some(monitor))));
                        } else {
                            gfx.window.set_fullscreen(Some(Fullscreen::Exclusive(mode)));
                        }
                    })
                });
            } else {
                gfx.window.set_fullscreen(None);
            }
            gfx.ui_state.fullscreen_requested = None;
        }
        // Always send the current state back to the app.
        gfx.ui_state.fullscreen_active = gfx.window.fullscreen().is_some();

        result
    }

    pub(crate) fn ui_consumes_event(&mut self, event: &WindowEvent) -> bool {
        let Self::Graphics(gfx) = self else {
            return false;
        };
        gfx.ui.consumes_event(&gfx.window, event)
    }

    #[cfg(all(feature = "hot-reload-shader", not(target_arch = "wasm32")))]
    pub(crate) fn new_module(
        &mut self,
        shader_key: std::borrow::Cow<'static, str>,
        shader_path: &std::path::Path,
    ) {
        let Self::Graphics(gfx) = self else {
            return;
        };
        match gfx.rpass.new_module(&gfx.ctx, &shader_key, shader_path) {
            Ok(active_shader_changed) => {
                gfx.controller.new_shader_module(shader_key);
                if active_shader_changed {
                    gfx.window.request_redraw();
                }
            }
            Err(error) => {
                log::error!("{error}");
            }
        }
    }
}

impl<C: ControllerTrait + Send> ApplicationHandler<CustomEvent<C>> for App<C> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Builder(mut builder) = std::mem::replace(
            self,
            Self::Building(
                #[cfg(target_arch = "wasm32")]
                None,
            ),
        ) {
            builder.params.controller.app_resumed(event_loop);

            let window_attributes =
                Window::default_attributes().with_title(builder.params.title.clone());
            let window_attributes = {
                cfg_if::cfg_if! {
                    if #[cfg(target_arch = "wasm32")] {
                        use egui_winit::winit::platform::web::WindowAttributesExtWebSys;
                        window_attributes.with_append(true)
                    } else if #[cfg(target_os = "linux")] {
                        use egui_winit::winit::platform::wayland::WindowAttributesExtWayland;
                        window_attributes.with_name(builder.params.title.clone(), "")
                    } else {
                        window_attributes
                    }
                }
            };
            let window = event_loop.create_window(window_attributes).unwrap();

            cfg_if::cfg_if! {
                if #[cfg(target_arch = "wasm32")] {
                    let size = web_sys::window()
                        .map(|win| {
                            win.document()
                                .and_then(|doc| doc.body().and_then(|body| {
                                    doc.get_element_by_id("loader").and_then(|loader| {
                                        body.remove_child(&loader.into()).ok()
                                    })
                                }));
                            let width = win.inner_width().unwrap().unchecked_into_f64() as u32;
                            let height = win.inner_height().unwrap().unchecked_into_f64() as u32;
                            PhysicalSize { width, height }
                        })
                        .expect("couldn't get window size");
                    wasm_bindgen_futures::spawn_local(create_graphics(builder, size, window, event_loop.owned_display_handle()));
                } else {
                    futures::executor::block_on(create_graphics(builder, window.inner_size(), window, event_loop.owned_display_handle()));
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.ui_consumes_event(&event) {
            return;
        }
        match event {
            WindowEvent::RedrawRequested if !self.render() => {
                event_loop.exit();
                #[cfg(feature = "compute")]
                self.update();
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        state: ElementState::Pressed,
                        logical_key: Key::Named(NamedKey::Escape),
                        ..
                    },
                ..
            } => {
                let Self::Graphics(gfx) = self else {
                    return;
                };
                if gfx.ui_state.escape_exits {
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.keyboard_input(event),
            WindowEvent::ModifiersChanged(mods) => self.modifiers_changed(mods),
            WindowEvent::Resized(size) => self.resize(size),
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed
                    && button == MouseButton::Left
                    && let Self::Graphics(gfx) = self
                    && let Some(position) = gfx.ui.mouse_position()
                {
                    self.mouse_move(position);
                }
                self.mouse_input(state, button);
            }
            WindowEvent::Touch(touch) => self.touch(touch.id, touch.phase, touch.location),
            WindowEvent::MouseWheel { delta, .. } => self.mouse_scroll(delta),
            WindowEvent::CursorMoved { position, .. } => self.mouse_move(position),
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: CustomEvent<C>) {
        match event {
            CustomEvent::CreateWindow(gfx) => {
                gfx.window.request_redraw();
                cfg_if::cfg_if! {
                    if #[cfg(target_arch = "wasm32")] {
                        if let Self::Building(Some(size)) = std::mem::replace(self, Self::Graphics(gfx)) {
                            self.resize(size);
                        };
                    } else {
                        *self = Self::Graphics(gfx);
                    }
                };
            }
            #[cfg(all(feature = "hot-reload-shader", not(target_arch = "wasm32")))]
            CustomEvent::NewModule {
                shader_key,
                shader_path,
            } => self.new_module(shader_key, &shader_path),
        }
    }
}

async fn create_graphics<C: ControllerTrait + Send>(
    builder: Builder<C>,
    initial_size: PhysicalSize<u32>,
    window: Window,
    display: OwnedDisplayHandle,
) {
    let options = builder.params.options;
    let default_shader_key = options
        .default_shader_key
        .map_or_else(|| builder.shaders[0].key.clone(), std::convert::Into::into);
    let mut controller = builder.params.controller;
    let window = Arc::new(window);
    let ctx = GraphicsContext::new(window.clone(), initial_size, &controller, display).await;

    let ui = Ui::new(&window);

    let ui_state = UiState::new(options);
    let rpass = match RenderPass::new(&ctx, builder.shaders, default_shader_key, &mut controller) {
        Ok(rpass) => rpass,
        Err(error) => {
            log::error!("{error}");
            return;
        }
    };

    let gfx = Graphics {
        rpass,
        ctx,
        controller,
        ui,
        ui_state,
        window,
    };

    let _ = builder
        .event_proxy
        .send_event(CustomEvent::CreateWindow(Box::new(gfx)))
        .ok();
}
