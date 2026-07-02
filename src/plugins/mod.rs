//! Plugin system — manages Rhai script plugins for Anvil.

pub mod commands;
pub mod discovery;
pub mod engine;

use std::fs;
use std::path::{Path, PathBuf};

use rhai::Dynamic;

/// A discovered Anvil plugin backed by a `.rhai` script file.
pub struct Plugin {
    /// Human-readable plugin name.
    pub name: String,
    /// Absolute path to the plugin file or directory.
    pub path: PathBuf,
    /// Whether the plugin is currently enabled.
    pub enabled: bool,
}

/// Manages plugin discovery, loading, and execution.
pub struct PluginManager {
    plugins: Vec<Plugin>,
}

impl PluginManager {
    /// Creates a new plugin manager and immediately discovers available plugins.
    pub fn new() -> Self {
        Self {
            plugins: discovery::discover_plugins(),
        }
    }

    /// Scans `~/.anvil/plugins/` for `.rhai` files and directories containing `plugin.rhai`.
    pub fn discover_plugins(&self) -> Vec<Plugin> {
        discovery::discover_plugins()
    }

    /// Returns the path to the plugins directory (`~/.anvil/plugins/`).
    pub fn plugins_dir(&self) -> PathBuf {
        dirs::home_dir()
            .map(|h| h.join(".anvil/plugins"))
            .unwrap_or_else(|| PathBuf::from(".anvil/plugins"))
    }

    /// Loads and compiles a plugin script, making it available for execution.
    pub fn load_plugin(&self, name: &str) -> Result<(), String> {
        // Find plugin by name
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.name == name && p.enabled)
            .ok_or_else(|| format!("plugin not found or disabled: {}", name))?;

        let path = &plugin.path;

        // Determine the script path
        let script_path: PathBuf = if path.is_dir() {
            path.join("plugin.rhai")
        } else {
            path.clone()
        };

        if !script_path.is_file() {
            return Err(format!("plugin script not found: {}", script_path.display()));
        }

        let source = fs::read_to_string(&script_path)
            .map_err(|e| format!("failed to read plugin script: {}", e))?;

        // Compile the script to catch syntax errors early
        let engine = engine::ScriptEngine::new();
        engine
            .engine()
            .compile(&source)
            .map_err(|e| format!("failed to compile plugin '{}': {}", name, e))?;

        Ok(())
    }

    /// Executes a loaded plugin and returns its result as a `Dynamic` value.
    pub fn run_plugin(&self, name: &str) -> Result<Dynamic, String> {
        // Find plugin by name
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.name == name && p.enabled)
            .ok_or_else(|| format!("plugin not found or disabled: {}", name))?;

        let path = &plugin.path;

        // Determine the script path
        let script_path: PathBuf = if path.is_dir() {
            path.join("plugin.rhai")
        } else {
            path.clone()
        };

        if !script_path.is_file() {
            return Err(format!("plugin script not found: {}", script_path.display()));
        }

        let source = fs::read_to_string(&script_path)
            .map_err(|e| format!("failed to read plugin script: {}", e))?;

        let engine = engine::ScriptEngine::new();
        engine
            .engine()
            .eval::<Dynamic>(&source)
            .map_err(|e| format!("failed to execute plugin '{}': {}", name, e))
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}
