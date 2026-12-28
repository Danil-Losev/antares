//! Desktop application entry point for Antares Furniture CAD (`eframe` + `wgpu` + `egui`).
//!
//! Forces `PowerPreference::HighPerformance` (discrete external GPU) and uses native DX12 on Windows
//! to avoid stale Vulkan loader overlay errors and maximize viewport frame rate.

mod app;
mod config;
mod render_bridge;
mod theme;
mod ui;
mod viewport_widget;

use std::sync::Arc;

use eframe::egui_wgpu;

use crate::app::AntaresApp;

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    #[cfg(target_os = "windows")]
    let backends = wgpu::Backends::DX12;
    #[cfg(not(target_os = "windows"))]
    let backends = wgpu::Backends::PRIMARY;

    let wgpu_options = egui_wgpu::WgpuConfiguration {
        present_mode: wgpu::PresentMode::AutoVsync,
        wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(egui_wgpu::WgpuSetupCreateNew {
            instance_descriptor: wgpu::InstanceDescriptor {
                backends,
                ..Default::default()
            },
            power_preference: wgpu::PowerPreference::HighPerformance,
            device_descriptor: Arc::new(|adapter| {
                let info = adapter.get_info();
                tracing::info!(
                    "Antares GPU selected: {} ({:?}, {:?})",
                    info.name,
                    info.device_type,
                    info.backend
                );
                wgpu::DeviceDescriptor {
                    label: Some("antares_device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::Performance,
                }
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Antares Furniture CAD")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 620.0]),
        depth_buffer: 32,
        wgpu_options,
        ..eframe::NativeOptions::default()
    };

    eframe::run_native(
        "Antares Furniture CAD",
        native_options,
        Box::new(|cc| Ok(Box::new(AntaresApp::new(cc)))),
    )
}
