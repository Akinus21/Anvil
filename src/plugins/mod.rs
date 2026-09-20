//! Plugin system — manages Rhai script plugins for Anvil.

pub mod commands;
pub mod discovery;
pub mod engine;
pub mod manifest;
pub mod state;

use std::fs;
use std::path::PathBuf;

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

    /// Ensures all required Anvil directories exist, creating them if necessary.
    /// Creates: ~/.anvil, ~/.local/share/anvil/plugins, ~/.local/bin
    pub fn ensure_directories() -> Result<(), String> {
        // ~/.anvil (config directory — matches get_config_dir() in main.rs)
        let config_dir = dirs::home_dir()
            .map(|h| h.join(".anvil"))
            .unwrap_or_else(|| PathBuf::from(".anvil"));
        if !config_dir.exists() {
            fs::create_dir_all(&config_dir)
                .map_err(|e| format!("failed to create config directory '{}': {}", config_dir.display(), e))?;
        }

        // ~/.local/share/anvil/plugins (plugins directory)
        let plugins_dir = discovery::plugins_dir();
        if !plugins_dir.exists() {
            fs::create_dir_all(&plugins_dir)
                .map_err(|e| format!("failed to create plugins directory '{}': {}", plugins_dir.display(), e))?;
        }

        // ~/.local/bin (for the `anv` symlink)
        let local_bin = dirs::home_dir()
            .map(|h| h.join(".local/bin"))
            .unwrap_or_else(|| PathBuf::from(".local/bin"));
        if !local_bin.exists() {
            fs::create_dir_all(&local_bin)
                .map_err(|e| format!("failed to create local bin directory '{}': {}", local_bin.display(), e))?;
        }

        Ok(())
    }

    /// Scans `~/.local/share/anvil/plugins/` for `.rhai` files and directories containing `plugin.rhai`.
    pub fn discover_plugins(&self) -> Vec<Plugin> {
        discovery::discover_plugins()
    }

    /// Returns the path to the plugins directory (`~/.local/share/anvil/plugins/`).
    pub fn plugins_dir(&self) -> PathBuf {
        discovery::plugins_dir()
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
        let mut engine = engine::ScriptEngine::new();
        engine
            .engine()
            .compile(&source)
            .map_err(|e| format!("failed to compile plugin '{}': {}", name, e))?;

        Ok(())
    }

    /// Executes a loaded plugin and returns its result as a `Dynamic` value.
    /// Args are passed to the plugin script as the `args` global variable.
    pub fn run_plugin(&self, name: &str, args: Vec<String>) -> Result<Dynamic, String> {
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

        let mut engine = engine::ScriptEngine::new();

        let plugin_dir = script_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string());

        let result = engine
            .run_with_args(&source, args, &plugin_dir)
            .map_err(|e| format!("failed to execute plugin '{}': {}", name, e))?;

        // If the script returned our completion marker, it was a dry-run
        // for completions enumeration — discard the real plugin logic result.
        if result
            .clone()
            .as_string()
            .map(|s| s == engine::COMPLETION_MARKER)
            .unwrap_or(false)
        {
            return Err("completion-mode".to_string());
        }

        // Collect any help text registered during plugin execution
        let _plugin_help = engine::get_all_plugin_help();

        Ok(result)
    }

    /// Runs a plugin in completion-registration mode and returns the
    /// completions it registered. The plugin's actual logic is skipped —
    /// only its register_completion() calls are executed.
    pub fn run_completions(&self, name: &str, action: &str) -> Result<Vec<String>, String> {
        // Find plugin by name
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.name == name && p.enabled)
            .ok_or_else(|| format!("plugin not found or disabled: {}", name))?;

        let path = &plugin.path;

        let script_path: PathBuf = if path.is_dir() {
            path.join("plugin.rhai")
        } else {
            path.clone()
        };

        if !script_path.is_file() {
            return Err(format!("plugin script not found: {}", script_path.display()));
        }

        // Clear any prior completions for this plugin before re-registering
        state::clear_completions(name).ok();

        let source = fs::read_to_string(&script_path)
            .map_err(|e| format!("failed to read plugin script: {}", e))?;

        let mut engine = engine::ScriptEngine::new();

        let plugin_dir = script_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string());

        // Run with the action as the argument so the plugin knows what
        // position we're completing for (e.g. "update" or "start")
        let args = vec![name.to_string(), action.to_string()];
        let _ = engine.run_with_args(&source, args, &plugin_dir);

        // Collect whatever the plugin registered
        let completions = state::get_completions(name);
        let for_action = completions.get(action).cloned().unwrap_or_default();
        Ok(for_action)
    }

    /// Returns all registered plugin help texts.
    pub fn get_plugin_help() -> std::collections::HashMap<String, String> {
        engine::get_all_plugin_help()
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}
