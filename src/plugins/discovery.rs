//! Plugin discovery — scans `~/.local/share/anvil/plugins/` for valid Rhai plugins.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Plugin, PluginManager};

/// Returns the path to the plugins directory (`~/.local/share/anvil/plugins/`).
pub fn plugins_dir() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".local/share/anvil/plugins"))
        .unwrap_or_else(|| PathBuf::from(".local/share/anvil/plugins"))
}

/// Scans `~/.local/share/anvil/plugins/` and returns all discovered plugins.
pub fn discover_plugins() -> Vec<Plugin> {
    let plugins_dir = plugins_dir();

    // Auto-create the plugins directory if it doesn't exist
    if !plugins_dir.exists() {
        if let Err(e) = fs::create_dir_all(&plugins_dir) {
            eprintln!("Warning: could not create plugins directory: {}", e);
            return Vec::new();
        }
    }

    if !plugins_dir.is_dir() {
        return Vec::new();
    }

    fs::read_dir(plugins_dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let path = entry.path();
                    if is_plugin_dir(&path) || is_rhai_file(&path) {
                        Some(plugin_from_path(path))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Returns `true` if the path is a directory containing `plugin.rhai`.
fn is_plugin_dir(path: &Path) -> bool {
    path.is_dir() && path.join("plugin.rhai").exists()
}

/// Returns `true` if the path is a `.rhai` file.
fn is_rhai_file(path: &Path) -> bool {
    path.is_file() && path.extension().map_or(false, |ext| ext == "rhai")
}

/// Derives the plugin name from a path.
///
/// - For `~/.anvil/plugins/myplugin/plugin.rhai` → `"myplugin"`
/// - For `~/.anvil/plugins/myplugin.rhai`          → `"myplugin"`
fn plugin_name_from_path(path: &Path) -> String {
    path.file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("unknown")
        .to_string()
}

/// Constructs a `Plugin` from a filesystem path.
fn plugin_from_path(path: PathBuf) -> Plugin {
    Plugin {
        name: plugin_name_from_path(&path),
        path,
        enabled: true,
    }
}
