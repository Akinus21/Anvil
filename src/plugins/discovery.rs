//! Plugin discovery — scans `~/.anvil/plugins/` for valid Rhai plugins.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Plugin, PluginManager};

/// Scans `~/.anvil/plugins/` and returns all discovered plugins.
pub fn discover_plugins() -> Vec<Plugin> {
    let plugins_dir = dirs::home_dir()
        .map(|h| h.join(".anvil/plugins"))
        .unwrap_or_else(|| PathBuf::from(".anvil/plugins"));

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
                        Some(plugin_from_path(&path))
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
