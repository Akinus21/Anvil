//! Persisted plugin state — tracks which plugins are disabled, and
//! registered shell completions for dynamic plugin-provided completions.
//!
//! Stored at `~/.anvil/plugin_state.json`. Plugins not listed here are
//! treated as enabled by default (matches prior always-enabled behavior).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct PluginState {
    disabled: Vec<String>,
    /// Dynamic shell completions registered by plugins.
    /// Map<plugin_name, Map<action, candidates>>
    completions: HashMap<String, HashMap<String, Vec<String>>>,
}

/// Returns the path to the plugin state file (`~/.anvil/plugin_state.json`).
pub fn state_path() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".anvil/plugin_state.json"))
        .unwrap_or_else(|| PathBuf::from(".anvil/plugin_state.json"))
}

fn load() -> PluginState {
    let path = state_path();
    if !path.is_file() {
        return PluginState::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(state: &PluginState) -> Result<(), String> {
    let path = state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Returns the set of currently-disabled plugin names.
pub fn disabled_set() -> HashSet<String> {
    load().disabled.into_iter().collect()
}

/// Marks a plugin as disabled and persists it. Idempotent.
pub fn disable(name: &str) -> Result<(), String> {
    let mut state = load();
    if !state.disabled.iter().any(|n| n == name) {
        state.disabled.push(name.to_string());
    }
    save(&state)
}

/// Marks a plugin as enabled (removes it from the disabled list) and persists it. Idempotent.
pub fn enable(name: &str) -> Result<(), String> {
    let mut state = load();
    let before = state.disabled.len();
    state.disabled.retain(|n| n != name);
    if state.disabled.len() != before {
        save(&state)?;
    }
    Ok(())
}

// ===========================================================================
// Dynamic shell completions
// ===========================================================================

/// Returns all registered completions for a plugin, or empty map if none.
pub fn get_completions(plugin: &str) -> HashMap<String, Vec<String>> {
    load().completions.get(plugin).cloned().unwrap_or_default()
}

/// Registers a completion candidate for a plugin+action.
/// Overwrites any prior candidate for that (plugin, action) pair.
pub fn register_completion(plugin: &str, action: &str, candidates: Vec<String>) -> Result<(), String> {
    let mut state = load();
    state.completions
        .entry(plugin.to_string())
        .or_default()
        .insert(action.to_string(), candidates);
    save(&state)
}

/// Clears all completions for a plugin (call before re-registering on update).
pub fn clear_completions(plugin: &str) -> Result<(), String> {
    let mut state = load();
    state.completions.remove(plugin);
    save(&state)
}
