//! Plugin install manifest — records where each registry-installed plugin
//! came from and what version is installed, so `anvil plugin update` has
//! something to compare against.
//!
//! Stored as one central file at `~/.anvil/plugin_manifests.json`, keyed
//! by plugin id (matches the plugin's directory name under the plugins
//! dir, and `RegistryModule::id`) — mirrors how `state.rs` centrally
//! tracks disabled plugins in `~/.anvil/plugin_state.json`, rather than
//! scattering a file per plugin.
//!
//! Plugins installed by any other means (`anvil plugin add
//! <local-path-or-url>`, or dropped in by hand — e.g. `ssh`, `git`) have
//! no entry here and are simply not update-able by this mechanism;
//! `plugin update` reports them as "no install source recorded" rather
//! than guessing.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::commands::repos::Repo;

#[derive(Serialize, Deserialize, Clone)]
pub struct PluginManifest {
    /// Registry module id (matches `RegistryModule::id` / the plugin's
    /// directory name under the plugins dir, and the key this entry is
    /// stored under).
    pub id: String,
    /// Version string as reported by the repo's `registry.json` at
    /// install/update time. Compared as dotted numeric components where
    /// possible (see `commands::is_newer_version`); falls back to a
    /// plain string comparison for anything that doesn't parse.
    pub version: String,
    pub server_url: String,
    pub user: String,
    pub repo: String,
}

impl PluginManifest {
    pub fn repo(&self) -> Repo {
        Repo {
            user: self.user.clone(),
            repo: self.repo.clone(),
            server_url: self.server_url.clone(),
            is_default: false,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct ManifestStore {
    /// Keyed by plugin id.
    plugins: HashMap<String, PluginManifest>,
}

/// Returns the path to the central plugin manifest file
/// (`~/.anvil/plugin_manifests.json`).
pub fn manifest_path() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".anvil/plugin_manifests.json"))
        .unwrap_or_else(|| PathBuf::from(".anvil/plugin_manifests.json"))
}

fn load() -> ManifestStore {
    let path = manifest_path();
    if !path.is_file() {
        return ManifestStore::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(store: &ManifestStore) -> Result<(), String> {
    let path = manifest_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

/// Writes (or overwrites) the manifest entry for a plugin id.
pub fn write(id: &str, manifest: &PluginManifest) -> Result<(), String> {
    let mut store = load();
    store.plugins.insert(id.to_string(), manifest.clone());
    save(&store)
}

/// Reads a plugin's manifest entry, if it has one. Returns `None` (not
/// an error) when the plugin was never installed through the registry
/// flow — that's the normal, expected state for locally-added plugins.
pub fn read(id: &str) -> Option<PluginManifest> {
    load().plugins.get(id).cloned()
}

/// Removes a plugin's manifest entry, if present. Idempotent — used by
/// `plugin remove` so uninstalling a plugin doesn't leave a stale entry
/// behind that `plugin update` would otherwise keep trying to check.
pub fn remove(id: &str) -> Result<(), String> {
    let mut store = load();
    if store.plugins.remove(id).is_some() {
        save(&store)?;
    }
    Ok(())
}
