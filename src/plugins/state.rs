//! Persisted plugin state — tracks which plugins are disabled.
//!
//! Stored at `~/.anvil/plugin_state.json`. Plugins not listed here are
//! treated as enabled by default (matches prior always-enabled behavior).

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct PluginState {
    disabled: Vec<String>,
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
