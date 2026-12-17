use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const MAX_RECENT_FILES: usize = 12;
pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub window_width: f32,
    pub window_height: f32,
    pub theme: ThemeMode,
    pub zoom: f32,
    pub editor_command: String,
    pub editor_args: String,
    pub recent_files: Vec<PathBuf>,
    pub allow_remote_images: bool,
    pub show_toc: bool,
    pub full_width: bool,
    pub show_status_bar: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            window_x: None,
            window_y: None,
            window_width: 1080.0,
            window_height: 780.0,
            theme: ThemeMode::Auto,
            zoom: 1.0,
            editor_command: String::new(),
            editor_args: String::new(),
            recent_files: Vec::new(),
            allow_remote_images: true,
            show_toc: false,
            full_width: false,
            show_status_bar: true,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        let dirs = ProjectDirs::from("", "", "markdown-preview")?;
        Some(dirs.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut cfg: Self = toml::from_str(&raw).unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = fs::write(path, serialized);
        }
    }

    pub fn sanitize(&mut self) {
        self.window_width = self.window_width.clamp(360.0, 7680.0);
        self.window_height = self.window_height.clamp(280.0, 4320.0);
        self.zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        // Basic off-screen sanity clamp in case a disconnected monitor left absurd coordinates.
        if let (Some(x), Some(y)) = (self.window_x, self.window_y) {
            if !(-4000.0..=7680.0).contains(&x) || !(-2000.0..=4320.0).contains(&y) {
                self.window_x = None;
                self.window_y = None;
            }
        }
        self.recent_files.truncate(MAX_RECENT_FILES);
    }

    pub fn add_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(MAX_RECENT_FILES);
    }
}
