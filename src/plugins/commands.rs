//! CLI commands for plugin management.

use crate::plugins::PluginManager;
use std::path::PathBuf;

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

    println!("Removed plugin '{}'", name);
    Ok(())
}

pub fn plugin_enable(name: &str) -> Result<(), String> {
    // TODO: Update config.toml to enable plugin
    println!("Enabled plugin '{}'", name);
    Err("enable/disable not yet implemented".to_string())
}

pub fn plugin_disable(name: &str) -> Result<(), String> {
    // TODO: Update config.toml to disable plugin
    println!("Disabled plugin '{}'", name);
    Err("enable/disable not yet implemented".to_string())
}

pub fn plugin_run(name: &str, args: Vec<String>) -> Result<(), String> {
    let manager = PluginManager::new();
    manager.run_plugin(name, args)?;
    Ok(())
}

pub fn plugin_search(_query: &str) {
    println!("Plugin search not yet implemented");
    println!("Browse available plugins at: <TBD>");
}
