//! `egui_wgpu` paint callback hosting the isolated [`AntaresRenderer`] inside the 100% 3D viewport.

use std::sync::Arc;

use antares_render::{AntaresRenderer, Camera3D, RenderScene};
use eframe::egui_wgpu;

/// Paint callback submitted to `egui` each frame to render the 3D scene via `wgpu`.
pub struct ViewportPaintCallback {
    /// Prepared [`RenderScene`] IR packet for the current frame.
    pub scene: Arc<RenderScene>,
    /// Active camera snapshot for the current frame.
    pub camera: Camera3D,
    /// Viewport pixel dimensions `[width, height]`.
    pub viewport_px: [u32; 2],
}

impl egui_wgpu::CallbackTrait for ViewportPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = callback_resources.get_mut::<AntaresRenderer>() {
            *renderer.camera_mut() = self.camera;
            renderer.prepare(device, queue, &self.scene, self.viewport_px);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(renderer) = callback_resources.get::<AntaresRenderer>() {
            renderer.render(render_pass);
        }
    }
}
