//! Resolve a theme's wallpaper gallery against a folder on disk.

use crate::theme::{WallpaperMood, WallpaperSettings};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedWallpaper {
    pub id: String,
    pub path: PathBuf,
    pub mood: WallpaperMood,
    pub overlay_dim: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WallpaperResolution {
    pub found: Vec<ResolvedWallpaper>,
    /// Ids whose file doesn't exist; the theme still loads without them.
    pub missing: Vec<String>,
}

pub fn resolve_wallpapers(w: &WallpaperSettings, root: &Path) -> WallpaperResolution {
    let mut r = WallpaperResolution::default();
    for item in &w.items {
        // Relative item paths always use '/', whatever the OS; absolute ones
        // (e.g. the auto theme's chosen image) are used as they are.
        let path = if Path::new(&item.path).is_absolute() {
            PathBuf::from(&item.path)
        } else {
            item.path.split('/').filter(|s| !s.is_empty()).fold(root.to_path_buf(), |p, s| p.join(s))
        };
        if path.is_file() {
            r.found.push(ResolvedWallpaper {
                id: item.id.clone(),
                path,
                mood: item.mood,
                overlay_dim: item.overlay_dim.unwrap_or(w.overlay_dim),
            });
        } else {
            r.missing.push(item.id.clone());
        }
    }
    r
}
