//! CLI commands for plugin management.

use crate::plugins::{manifest, PluginManager};
use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct Registry {
    #[allow(dead_code)]
    version: u32,
    modules: Vec<RegistryModule>,
}

#[derive(serde::Deserialize, Clone)]
struct RegistryModule {
    id: String,
    name: String,
    version: String,
    description: String,
    author: String,
}

/// Fetches and parses `registry.json` from a configured repo's raw
/// content URL. Returns a descriptive error including the URL tried,
/// since registry fetch failures are the most common reason
/// install/search come back empty.
fn fetch_registry(repo: &crate::commands::repos::Repo) -> Result<Registry, String> {
    let url = crate::commands::repos::construct_raw_url(
        &repo.server_url,
        &repo.user,
        &repo.repo,
        "registry.json",
    );
    let response = ureq::get(&url)
        .call()
        .map_err(|e| format!("failed to fetch {}: {}", url, e))?;
    let body = response
        .into_string()
        .map_err(|e| format!("failed to read response from {}: {}", url, e))?;
    serde_json::from_str(&body)
        .map_err(|e| format!("registry.json at {} is not valid: {}", url, e))
}

/// Formats a repo as "user/repo (server_url)" for messages.
fn repo_label(repo: &crate::commands::repos::Repo) -> String {
    format!("{}/{} ({})", repo.user, repo.repo, repo.server_url)
}

pub fn plugin_list() {
    let manager = PluginManager::new();
    let plugins = manager.discover_plugins();

    if plugins.is_empty() {
        println!("No plugins installed.");
        return;
    }

    println!("Installed plugins:");
    for plugin in &plugins {
        let status = if plugin.enabled { "enabled" } else { "disabled" };
        println!("  - {} [{}] ({})", plugin.name, status, plugin.path.display());
    }
}

pub fn plugin_add(source: &str) -> Result<(), String> {
    // If it looks like a git URL, use git clone
    // Otherwise treat as local file/directory
    if source.starts_with("http://")
        || source.starts_with("https://")
        || source.ends_with(".git")
    {
        plugin_add_git(source)
    } else {
        plugin_add_local(source)
    }
}

fn plugin_add_git(url: &str) -> Result<(), String> {
    let manager = PluginManager::new();
    let plugin_dir = manager.plugins_dir();

    // Extract plugin name from URL
    let name = url
        .split('/')
        .last()
        .unwrap_or("plugin")
        .trim_end_matches(".git");

    let _dest = plugin_dir.join(format!("{}.rhai", name));

    // For now, just clone to temp and extract
    // TODO: Implement actual git clone
    println!("Installing plugin '{}' from git: {}", name, url);
    println!("Note: git install not yet fully implemented");

    Err(format!(
        "git install not yet implemented — try copying a .rhai file directly to {}",
        plugin_dir.display()
    ))
}

fn plugin_add_local(path: &str) -> Result<(), String> {
    let manager = PluginManager::new();
    let source = PathBuf::from(path);

    if !source.exists() {
        return Err(format!("Source path does not exist: {}", path));
    }

    let plugin_dir = manager.plugins_dir();
    std::fs::create_dir_all(&plugin_dir).map_err(|e| e.to_string())?;

    if source.is_file() {
        if !source
            .extension()
            .map_or(false, |e| e == "rhai")
        {
            return Err("Plugin file must have .rhai extension".to_string());
        }
        let name = source.file_stem().unwrap().to_string_lossy();
        let dest = plugin_dir.join(source.file_name().unwrap());
        std::fs::copy(&source, &dest).map_err(|e| e.to_string())?;
        println!("Installed plugin '{}' from {}", name, path);
    } else if source.is_dir() {
        let name = source.file_name().unwrap().to_string_lossy();
        let dest = plugin_dir.join(&*name);
        // Copy directory contents
        copy_dir_recursive(&source, &dest)?;
        println!("Installed plugin '{}' from {}", name, path);
    }

    Ok(())
}

fn copy_dir_recursive(src: &PathBuf, dst: &PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), &dest_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn plugin_remove(name: &str) -> Result<(), String> {
    let manager = PluginManager::new();
    let plugins = manager.discover_plugins();

    let plugin = plugins
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("Plugin '{}' not found", name))?;

    if plugin.path.is_dir() {
        std::fs::remove_dir_all(&plugin.path).map_err(|e| e.to_string())?;
    } else {
        std::fs::remove_file(&plugin.path).map_err(|e| e.to_string())?;
    }

    // Clean up any recorded install source too, so a future `plugin
    // update` doesn't keep checking a plugin id that's no longer here.
    if let Err(e) = manifest::remove(name) {
        println!("Warning: removed plugin but failed to clear its manifest entry: {}", e);
    }

    println!("Removed plugin '{}'", name);
    Ok(())
}

pub fn plugin_enable(name: &str) -> Result<(), String> {
    let manager = PluginManager::new();
    if !manager.discover_plugins().iter().any(|p| p.name == name) {
        return Err(format!("Plugin '{}' not found", name));
    }
    super::state::enable(name)?;
    println!("Enabled plugin '{}'", name);
    Ok(())
}

pub fn plugin_disable(name: &str) -> Result<(), String> {
    let manager = PluginManager::new();
    if !manager.discover_plugins().iter().any(|p| p.name == name) {
        return Err(format!("Plugin '{}' not found", name));
    }
    super::state::disable(name)?;
    println!("Disabled plugin '{}'", name);
    Ok(())
}

pub fn plugin_run(name: &str, args: Vec<String>) -> Result<(), String> {
    let manager = PluginManager::new();
    manager.run_plugin(name, args)?;
    Ok(())
}

pub fn plugin_search(query: &str) {
    let repos = crate::commands::repos::load_all_repos();

    if repos.is_empty() {
        println!("No repos configured. Add one with: anvil add-repo <user/repo>");
        return;
    }

    let query_lower = query.to_lowercase();
    let mut matches: Vec<(RegistryModule, crate::commands::repos::Repo)> = Vec::new();
    let mut unreachable: Vec<String> = Vec::new();

    for repo in &repos {
        match fetch_registry(repo) {
            Ok(registry) => {
                for m in registry.modules {
                    let hay = format!("{} {} {}", m.id, m.name, m.description).to_lowercase();
                    if query.is_empty() || hay.contains(query_lower.as_str()) {
                        matches.push((m, repo.clone()));
                    }
                }
            }
            Err(e) => unreachable.push(format!("{}: {}", repo_label(repo), e)),
        }
    }

    if matches.is_empty() {
        if query.is_empty() {
            println!("No plugins found in any configured repo.");
        } else {
            println!("No plugins found matching '{}'.", query);
        }
    } else {
        println!("Found {} matching plugin(s):", matches.len());
        for (m, repo) in &matches {
            println!(
                "  {} v{} — {}  [{}]",
                m.id,
                m.version,
                m.description,
                repo_label(repo)
            );
            if m.id != m.name {
                println!("      name: {}, author: {}", m.name, m.author);
            } else {
                println!("      author: {}", m.author);
            }
        }
    }

    if !unreachable.is_empty() {
        println!();
        println!("Warning: could not reach {} repo(s):", unreachable.len());
        for e in &unreachable {
            println!("  - {}", e);
        }
    }
}

/// Installs a plugin by name/id, searching every configured repo's
/// registry.json for a match and downloading the plugin directory's
/// contents (plugin.rhai, plus config.toml if present) from whichever
/// repo has it.
pub fn plugin_install(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Usage: anvil plugin install <name>".to_string());
    }

    let repos = crate::commands::repos::load_all_repos();
    if repos.is_empty() {
        return Err(
            "No repos configured. Add one first with: anvil add-repo <user/repo>".to_string(),
        );
    }

    // Fail fast if it's already installed — avoid clobbering local
    // edits (e.g. a hand-tuned config.toml) without the user asking.
    let manager = PluginManager::new();
    if manager
        .discover_plugins()
        .iter()
        .any(|p| p.name == name)
    {
        return Err(format!(
            "Plugin '{}' is already installed. Remove it first with 'anvil plugin remove {}' to reinstall.",
            name, name
        ));
    }

    let mut candidates: Vec<(RegistryModule, crate::commands::repos::Repo)> = Vec::new();
    let mut unreachable: Vec<String> = Vec::new();

    for repo in &repos {
        match fetch_registry(repo) {
            Ok(registry) => {
                for m in registry.modules {
                    if m.id == name || m.name == name {
                        candidates.push((m, repo.clone()));
                    }
                }
            }
            Err(e) => unreachable.push(format!("{}: {}", repo_label(repo), e)),
        }
    }

    if candidates.is_empty() {
        let mut msg = format!("Plugin '{}' not found in any configured repo.\n", name);
        msg.push_str(&format!("Checked {} repo(s):\n", repos.len()));
        for repo in &repos {
            msg.push_str(&format!("  - {}\n", repo_label(repo)));
        }
        if !unreachable.is_empty() {
            msg.push_str(&format!(
                "\n{} repo(s) could not be reached (results may be incomplete):\n",
                unreachable.len()
            ));
            for e in &unreachable {
                msg.push_str(&format!("  - {}\n", e));
            }
        }
        msg.push_str(&format!(
            "\nRun 'anvil plugin search {}' to look for similarly named plugins, or 'anvil list-repos' to check which repos are tracked.",
            name
        ));
        return Err(msg);
    }

    if candidates.len() > 1 {
        let mut msg = format!(
            "Plugin '{}' was found in {} different repos — ambiguous, refusing to guess:\n",
            name,
            candidates.len()
        );
        for (m, repo) in &candidates {
            msg.push_str(&format!("  - v{} from {}\n", m.version, repo_label(repo)));
        }
        msg.push_str(
            "\nRemove the duplicate registry entry from one repo, or install manually with 'anvil plugin add <path-or-url>'.",
        );
        return Err(msg);
    }

    let (module, repo) = &candidates[0];
    let plugin_dir = manager.plugins_dir().join(&module.id);
    std::fs::create_dir_all(&plugin_dir)
        .map_err(|e| format!("Failed to create plugin directory {}: {}", plugin_dir.display(), e))?;

    // plugin.rhai is required.
    let rhai_url = crate::commands::repos::construct_raw_url(
        &repo.server_url,
        &repo.user,
        &repo.repo,
        &format!("{}/plugin.rhai", module.id),
    );
    let rhai_content = ureq::get(&rhai_url)
        .call()
        .map_err(|e| {
            format!(
                "Registry listed '{}' from {} but downloading its plugin.rhai failed ({}): {}",
                module.id, repo_label(repo), rhai_url, e
            )
        })?
        .into_string()
        .map_err(|e| format!("Failed to read plugin.rhai response from {}: {}", rhai_url, e))?;
    std::fs::write(plugin_dir.join("plugin.rhai"), rhai_content)
        .map_err(|e| format!("Failed to write plugin.rhai: {}", e))?;

    // config.toml is optional — not every plugin has one, so a 404
    // here is expected and not an error.
    let config_url = crate::commands::repos::construct_raw_url(
        &repo.server_url,
        &repo.user,
        &repo.repo,
        &format!("{}/config.toml", module.id),
    );
    if let Ok(resp) = ureq::get(&config_url).call() {
        if let Ok(content) = resp.into_string() {
            if let Err(e) = std::fs::write(plugin_dir.join("config.toml"), content) {
                println!("Warning: found config.toml but failed to write it: {}", e);
            }
        }
    }

    // Record where this came from and what version it is, so
    // `anvil plugin update` has something to compare against later.
    let manifest = manifest::PluginManifest {
        id: module.id.clone(),
        version: module.version.clone(),
        server_url: repo.server_url.clone(),
        user: repo.user.clone(),
        repo: repo.repo.clone(),
    };
    if let Err(e) = manifest::write(&module.id, &manifest) {
        println!("Warning: installed but failed to record install manifest: {}", e);
    }

    println!(
        "Installed plugin '{}' v{} from {}",
        module.id,
        module.version,
        repo_label(repo)
    );
    Ok(())
}

/// Compares two dotted version strings numerically component-by-component
/// (e.g. "1.9.0" < "1.10.0", which a plain string compare would get
/// backwards). Falls back to plain string inequality for anything that
/// doesn't parse as dotted integers — good enough to detect "different"
/// even if it can't confidently say "newer" for odd version schemes.
///
/// Returns `true` if `remote` is newer than `local`.
fn is_newer_version(local: &str, remote: &str) -> bool {
    if local == remote {
        return false;
    }

    let parse = |v: &str| -> Option<Vec<u64>> {
        v.trim_start_matches('v')
            .split('.')
            .map(|part| part.parse::<u64>().ok())
            .collect()
    };

    match (parse(local), parse(remote)) {
        (Some(l), Some(r)) => r > l,
        // Couldn't parse as dotted integers — we already know they
        // differ (checked above), so treat any difference as an update
        // rather than silently doing nothing.
        _ => true,
    }
}

/// Updates one or all installed plugins that have an install manifest
/// (i.e. were installed via `anvil plugin install`). Plugins without a
/// manifest — added via `anvil plugin add`, or dropped in by hand — are
/// reported as skipped rather than silently ignored, since there's no
/// recorded source to check for updates against.
pub fn plugin_update(name: Option<&str>) -> Result<(), String> {
    let manager = PluginManager::new();
    let plugins = manager.discover_plugins();

    if plugins.is_empty() {
        println!("No plugins installed.");
        return Ok(());
    }

    let targets: Vec<_> = match name {
        Some(n) => {
            let matched = plugins.iter().find(|p| p.name == n);
            match matched {
                Some(p) => vec![p],
                None => return Err(format!("Plugin '{}' not found", n)),
            }
        }
        None => plugins.iter().collect(),
    };

    let mut updated = 0;
    let mut up_to_date = 0;
    let mut skipped = 0;
    let mut failed = 0;

    for plugin in targets {
        // Registry-installed plugins always live in a directory
        // (plugin_install creates one), so a single-file .rhai plugin
        // can never have a manifest entry — but that's just the normal
        // "no recorded source" case below, no special handling needed.

        let Some(local_manifest) = manifest::read(&plugin.name) else {
            println!("Skipping '{}': no install source recorded (not installed via 'anvil plugin install')", plugin.name);
            skipped += 1;
            continue;
        };

        let repo = local_manifest.repo();

        let registry = match fetch_registry(&repo) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Failed to check '{}': {}", plugin.name, e);
                failed += 1;
                continue;
            }
        };

        let Some(remote_module) = registry.modules.iter().find(|m| m.id == local_manifest.id) else {
            println!(
                "Skipping '{}': no longer listed in {} — was it removed from the registry?",
                plugin.name,
                repo_label(&repo)
            );
            skipped += 1;
            continue;
        };

        if !is_newer_version(&local_manifest.version, &remote_module.version) {
            println!("'{}' is up-to-date (v{})", plugin.name, local_manifest.version);
            up_to_date += 1;
            continue;
        }

        println!(
            "Updating '{}': v{} -> v{}",
            plugin.name, local_manifest.version, remote_module.version
        );

        // plugin.rhai is code, not user data — always overwrite it.
        let rhai_url = crate::commands::repos::construct_raw_url(
            &repo.server_url,
            &repo.user,
            &repo.repo,
            &format!("{}/plugin.rhai", local_manifest.id),
        );
        let rhai_response = match ureq::get(&rhai_url).call() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Failed to download plugin.rhai for '{}': {}", plugin.name, e);
                failed += 1;
                continue;
            }
        };
        let rhai_content = match rhai_response.into_string() {
            Ok(content) => content,
            Err(e) => {
                eprintln!("Failed to read plugin.rhai for '{}': {}", plugin.name, e);
                failed += 1;
                continue;
            }
        };
        if let Err(e) = std::fs::write(plugin.path.join("plugin.rhai"), rhai_content) {
            eprintln!("Failed to write plugin.rhai for '{}': {}", plugin.name, e);
            failed += 1;
            continue;
        }

        // config.toml is user data (holds local settings) — only fetch it
        // if the plugin doesn't already have one locally, so an update
        // never clobbers a hand-edited config.
        let config_path = plugin.path.join("config.toml");
        if !config_path.exists() {
            let config_url = crate::commands::repos::construct_raw_url(
                &repo.server_url,
                &repo.user,
                &repo.repo,
                &format!("{}/config.toml", local_manifest.id),
            );
            if let Ok(resp) = ureq::get(&config_url).call() {
                if let Ok(content) = resp.into_string() {
                    if let Err(e) = std::fs::write(&config_path, content) {
                        println!("Warning: fetched config.toml but failed to write it: {}", e);
                    }
                }
            }
        }

        let new_manifest = manifest::PluginManifest {
            id: local_manifest.id.clone(),
            version: remote_module.version.clone(),
            server_url: repo.server_url.clone(),
            user: repo.user.clone(),
            repo: repo.repo.clone(),
        };
        if let Err(e) = manifest::write(&local_manifest.id, &new_manifest) {
            println!("Warning: updated files but failed to update manifest: {}", e);
        }

        updated += 1;
    }

    println!(
        "\nUpdate complete: {} updated, {} up-to-date, {} skipped, {} failed",
        updated, up_to_date, skipped, failed
    );

    if failed > 0 {
        Err(format!("{} plugin(s) failed to update", failed))
    } else {
        Ok(())
    }
}
