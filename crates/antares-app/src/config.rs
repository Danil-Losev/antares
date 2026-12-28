//! Application configuration module (`AppConfig`) with JSON persistence.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Persistent user preferences for the Antares desktop application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Active theme name (matches a built-in preset or a custom JSON file in `themes/`).
    pub active_theme: String,
    /// Active snapping grid step in millimeters (`32.0`, `10.0`, `5.0`, or `1.0`).
    pub grid_step_mm: f64,
    /// Whether the left "Scene Tree" floating panel starts expanded.
    pub left_panel_open: bool,
    /// Whether the right "Properties" floating panel starts expanded.
    pub right_panel_open: bool,
    /// Path to custom themes directory.
    pub themes_dir: PathBuf,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_theme: "Antares Dark".to_owned(),
            grid_step_mm: 1.0,
            left_panel_open: true,
            right_panel_open: true,
            themes_dir: PathBuf::from("themes"),
        }
    }
}

impl AppConfig {
    /// Default configuration file path.
    #[must_use]
    pub fn default_path() -> PathBuf {
        PathBuf::from("antares_config.json")
    }

    /// Loads configuration from `path`, falling back to [`Self::default`] if missing or unreadable.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|txt| serde_json::from_str::<Self>(&txt).ok())
            .unwrap_or_default()
    }

    /// Persists configuration as formatted JSON to `path`.
    pub fn save(&self, path: &Path) -> Result<(), std::io::Error> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}
