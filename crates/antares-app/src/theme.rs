//! Pluggable UI & 3D color theme system (`Theme`, `ThemeRegistry`) supporting built-in presets
//! and user-defined `.json` themes loaded from `themes/`.

use std::fs;
use std::path::Path;

use egui::{Color32, CornerRadius, Stroke, Visuals};
use serde::{Deserialize, Serialize};

/// Serializable RGBA color (`0..=255`) for JSON theme files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba8(pub u8, pub u8, pub u8, pub u8);

impl Rgba8 {
    /// Converts to [`egui::Color32`].
    #[inline]
    #[must_use]
    pub const fn to_color32(self) -> Color32 {
        Color32::from_rgba_premultiplied(self.0, self.1, self.2, self.3)
    }
}

/// Complete serializable color theme for both `egui` widgets and the 3D viewport background.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    /// Display name of the theme.
    pub name: String,
    /// Whether `egui` should use dark base visuals (`true`) or light visuals (`false`).
    pub dark_mode: bool,
    /// 3D viewport background color.
    pub bg_canvas: Rgba8,
    /// Top menu bar & status footer background.
    pub bg_topbar: Rgba8,
    /// Ribbon background.
    pub bg_ribbon: Rgba8,
    /// Floating translucent panel background.
    pub bg_panel: Rgba8,
    /// Elevated surface (cards, pills, buttons).
    pub bg_surface: Rgba8,
    /// Hover surface.
    pub bg_hover: Rgba8,
    /// Text/numeric input background.
    pub bg_input: Rgba8,
    /// Primary border stroke.
    pub border: Rgba8,
    /// Accent brand color (active tool, selection, timeline marker).
    pub accent: Rgba8,
    /// Subtle translucent accent fill.
    pub accent_soft: Rgba8,
    /// Primary text color.
    pub text_main: Rgba8,
    /// Secondary/label text color.
    pub text_dim: Rgba8,
    /// Muted section header text color.
    pub text_muted: Rgba8,
    /// Success / OK status color.
    pub ok: Rgba8,
    /// Warning status color.
    pub warn: Rgba8,
    /// Critical error / clash status color.
    pub danger: Rgba8,
}

impl Theme {
    /// Default **Antares Dark** theme matching `ui_examples/test.html` (`#16181c` + `#f97316`).
    #[must_use]
    pub fn antares_dark() -> Self {
        Self {
            name: "Antares Dark".to_owned(),
            dark_mode: true,
            bg_canvas: Rgba8(22, 24, 28, 255),
            bg_topbar: Rgba8(17, 18, 21, 255),
            bg_ribbon: Rgba8(27, 29, 34, 255),
            bg_panel: Rgba8(24, 26, 31, 242),
            bg_surface: Rgba8(34, 37, 44, 255),
            bg_hover: Rgba8(44, 48, 58, 255),
            bg_input: Rgba8(18, 19, 22, 255),
            border: Rgba8(46, 50, 59, 255),
            accent: Rgba8(249, 115, 22, 255),
            accent_soft: Rgba8(72, 42, 24, 235),
            text_main: Rgba8(229, 231, 235, 255),
            text_dim: Rgba8(156, 163, 175, 255),
            text_muted: Rgba8(107, 114, 128, 255),
            ok: Rgba8(16, 185, 129, 255),
            warn: Rgba8(245, 158, 11, 255),
            danger: Rgba8(239, 68, 68, 255),
        }
    }

    /// Deep engineering blue **Blueprint Midnight** preset.
    #[must_use]
    pub fn blueprint_midnight() -> Self {
        Self {
            name: "Blueprint Midnight".to_owned(),
            dark_mode: true,
            bg_canvas: Rgba8(15, 23, 42, 255),
            bg_topbar: Rgba8(11, 17, 32, 255),
            bg_ribbon: Rgba8(20, 30, 52, 255),
            bg_panel: Rgba8(18, 27, 47, 242),
            bg_surface: Rgba8(30, 41, 59, 255),
            bg_hover: Rgba8(43, 57, 82, 255),
            bg_input: Rgba8(12, 19, 34, 255),
            border: Rgba8(51, 65, 85, 255),
            accent: Rgba8(56, 189, 248, 255),
            accent_soft: Rgba8(24, 62, 86, 235),
            text_main: Rgba8(241, 245, 249, 255),
            text_dim: Rgba8(148, 163, 184, 255),
            text_muted: Rgba8(100, 116, 139, 255),
            ok: Rgba8(34, 197, 94, 255),
            warn: Rgba8(251, 191, 36, 255),
            danger: Rgba8(248, 113, 113, 255),
        }
    }

    /// Clean daylight **Light Studio** CAD preset.
    #[must_use]
    pub fn light_studio() -> Self {
        Self {
            name: "Light Studio".to_owned(),
            dark_mode: false,
            bg_canvas: Rgba8(228, 232, 238, 255),
            bg_topbar: Rgba8(243, 244, 246, 255),
            bg_ribbon: Rgba8(249, 250, 251, 255),
            bg_panel: Rgba8(252, 252, 254, 244),
            bg_surface: Rgba8(235, 238, 243, 255),
            bg_hover: Rgba8(222, 226, 234, 255),
            bg_input: Rgba8(255, 255, 255, 255),
            border: Rgba8(203, 213, 225, 255),
            accent: Rgba8(234, 88, 12, 255),
            accent_soft: Rgba8(255, 237, 213, 255),
            text_main: Rgba8(17, 24, 39, 255),
            text_dim: Rgba8(75, 85, 99, 255),
            text_muted: Rgba8(107, 114, 128, 255),
            ok: Rgba8(5, 150, 105, 255),
            warn: Rgba8(217, 119, 6, 255),
            danger: Rgba8(220, 38, 38, 255),
        }
    }

    /// Calm **Nordic Slate** dark preset.
    #[must_use]
    pub fn nordic_slate() -> Self {
        Self {
            name: "Nordic Slate".to_owned(),
            dark_mode: true,
            bg_canvas: Rgba8(46, 52, 64, 255),
            bg_topbar: Rgba8(36, 41, 51, 255),
            bg_ribbon: Rgba8(52, 59, 73, 255),
            bg_panel: Rgba8(46, 52, 64, 242),
            bg_surface: Rgba8(59, 66, 82, 255),
            bg_hover: Rgba8(67, 76, 94, 255),
            bg_input: Rgba8(38, 43, 53, 255),
            border: Rgba8(76, 86, 106, 255),
            accent: Rgba8(136, 192, 208, 255),
            accent_soft: Rgba8(55, 78, 92, 235),
            text_main: Rgba8(236, 239, 244, 255),
            text_dim: Rgba8(216, 222, 233, 255),
            text_muted: Rgba8(147, 161, 181, 255),
            ok: Rgba8(163, 190, 140, 255),
            warn: Rgba8(235, 203, 139, 255),
            danger: Rgba8(191, 97, 106, 255),
        }
    }

    /// Applies this theme cleanly to the `egui::Context` visuals and widget styling.
    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let border = Stroke::new(1.0_f32, self.border.to_color32());
        let accent_stroke = Stroke::new(1.0_f32, self.accent.to_color32());

        visuals.panel_fill = self.bg_panel.to_color32();
        visuals.window_fill = self.bg_panel.to_color32();
        visuals.window_stroke = border;
        visuals.window_corner_radius = CornerRadius::same(6);
        visuals.extreme_bg_color = self.bg_input.to_color32();
        visuals.override_text_color = Some(self.text_main.to_color32());
        visuals.selection.bg_fill = self.accent_soft.to_color32();
        visuals.selection.stroke = accent_stroke;

        visuals.widgets.noninteractive.bg_fill = self.bg_surface.to_color32();
        visuals.widgets.noninteractive.bg_stroke = border;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_dim.to_color32());
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = self.bg_surface.to_color32();
        visuals.widgets.inactive.bg_stroke = border;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_main.to_color32());
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = self.bg_hover.to_color32();
        visuals.widgets.hovered.bg_stroke = accent_stroke;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_main.to_color32());
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = self.accent_soft.to_color32();
        visuals.widgets.active.bg_stroke = accent_stroke;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text_main.to_color32());
        visuals.widgets.active.corner_radius = CornerRadius::same(4);

        ctx.set_visuals(visuals);
    }

    /// Standard floating card [`egui::Frame`] with crisp border contour and no heavy drop shadow.
    #[must_use]
    pub fn floating_frame(&self) -> egui::Frame {
        egui::Frame::NONE
            .fill(self.bg_panel.to_color32())
            .stroke(Stroke::new(1.0_f32, self.border.to_color32()))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
    }
}

/// Registry holding built-in presets plus custom `.json` themes loaded from disk.
#[derive(Debug, Clone)]
pub struct ThemeRegistry {
    themes: Vec<Theme>,
    active_index: usize,
}

impl ThemeRegistry {
    /// Creates a registry pre-loaded with built-in presets and any custom `.json` files in `themes_dir`.
    #[must_use]
    pub fn load(themes_dir: &Path, active_name: &str) -> Self {
        let mut themes = vec![
            Theme::antares_dark(),
            Theme::blueprint_midnight(),
            Theme::light_studio(),
            Theme::nordic_slate(),
        ];

        if let Ok(entries) = fs::read_dir(themes_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json")
                    && let Ok(text) = fs::read_to_string(&path)
                    && let Ok(custom) = serde_json::from_str::<Theme>(&text)
                    && !themes.iter().any(|t| t.name == custom.name)
                {
                    themes.push(custom);
                }
            }
        }

        let active_index = themes
            .iter()
            .position(|t| t.name == active_name)
            .unwrap_or(0);

        Self {
            themes,
            active_index,
        }
    }

    /// Returns the currently active [`Theme`].
    #[must_use]
    pub fn active(&self) -> &Theme {
        &self.themes[self.active_index]
    }

    /// Lists all available themes (built-in + custom).
    #[must_use]
    pub fn all(&self) -> &[Theme] {
        &self.themes
    }

    /// Switches active theme by index.
    pub fn select(&mut self, index: usize) {
        if index < self.themes.len() {
            self.active_index = index;
        }
    }

    /// Exports the active theme as a `.json` template into `themes_dir` so users can create custom themes.
    pub fn export_template(&self, themes_dir: &Path) -> Result<std::path::PathBuf, std::io::Error> {
        fs::create_dir_all(themes_dir)?;
        let mut copy = self.active().clone();
        copy.name = format!("{} (Custom)", copy.name);
        let out_path = themes_dir.join("custom_theme.json");
        let json = serde_json::to_string_pretty(&copy)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&out_path, json)?;
        Ok(out_path)
    }
}
