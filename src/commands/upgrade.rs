use std::path::{Path, PathBuf};

pub fn execute(_config_dir: &Path, args: Vec<String>) -> i32 {
    let subcommand = args.first().map(|s| s.as_str()).unwrap_or("plugins");

    match subcommand {
        "anvil" | "self" => upgrade_anvil(),
        "plugins" | _ => {
            upgrade_plugins()
        }
    }
}

fn upgrade_anvil() -> i32 {
    println!("Checking for Anvil updates...\n");

    let current_version = get_installed_anvil_version().unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());

    let latest_version = match ureq::get("https://api.github.com/repos/Akinus21/anvil/releases/latest")
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
    {
        Ok(resp) => {
            if let Ok(body) = resp.into_string() {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
                    json.get("tag_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim_start_matches('v').to_string())
                        .unwrap_or_else(|| current_version.to_string())
                } else {
                    current_version.to_string()
                }
            } else {
                current_version.to_string()
            }
        }
        Err(_) => current_version.to_string(),
    };

    if current_version == latest_version {
        println!("Anvil is up-to-date! (v{})", current_version);
        return 2;
    }

    println!("Update available: v{} -> v{}", current_version, latest_version);
    println!("Upgrading via Homebrew...\n");

    let update_result = std::process::Command::new("brew")
        .args(["update"])
        .output();

    if let Ok(output) = update_result {
        if !output.status.success() {
            eprintln!("Warning: 'brew update' failed:");
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        }
    } else {
        eprintln!("Error running brew update: {}", update_result.unwrap_err());
        eprintln!("Make sure Homebrew is installed and in your PATH.");
        return 1;
    }

    let upgrade_result = std::process::Command::new("brew")
        .args(["upgrade", "anvil"])
        .output();

    match upgrade_result {
        Ok(output) => {
            if output.status.success() {
                println!("Anvil upgraded successfully!");
                println!("{}", String::from_utf8_lossy(&output.stdout));
                0
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if stderr.contains("Not a keyword") || stderr.contains("Cask") {
                    println!("Anvil is a cask. Trying 'brew upgrade --cask anvil'...");
                    if let Ok(cask_output) = std::process::Command::new("brew")
                        .args(["upgrade", "--cask", "anvil"])
                        .output()
                    {
                        if cask_output.status.success() {
                            println!("Anvil upgraded successfully!");
                            println!("{}", String::from_utf8_lossy(&cask_output.stdout));
                            return 0;
                        }
                    }
                }
                eprintln!("Warning: 'brew upgrade anvil' may have failed:");
                eprintln!("{}", stderr);
                1
            }
        }
        Err(e) => {
            eprintln!("Error running brew upgrade: {}", e);
            1
        }
    }
}

fn get_installed_anvil_version() -> Option<String> {
    use std::fs;
    
    let output = std::process::Command::new("brew")
        .args(["info", "--json", "anvil"])
        .output()
        .ok()?;

    if output.status.success() {
        if let Ok(text) = String::from_utf8_lossy(&output.stdout).parse::<serde_json::Value>() {
            if let Some(arr) = text.as_array() {
                if let Some(obj) = arr.first() {
                    if let Some(versions) = obj.get("installed").and_then(|v| v.as_array()) {
                        if let Some(v) = versions.first() {
                            if let Some(version) = v.get("version").and_then(|vv| vv.as_str()) {
                                return Some(version.to_string());
                            }
                        }
                    }
                    if let Some(version) = obj.get("versions").and_then(|v| v.as_str()) {
                        return Some(version.to_string());
                    }
                }
            }
        }
    }

    let cellar_path = std::process::Command::new("brew")
        .args(["--prefix"])
        .output()
        .ok()?;

    let cellar = String::from_utf8_lossy(&cellar_path.stdout).trim().to_string();
    let anvil_cellar = format!("{}/Cellar/anvil", cellar);

    if let Ok(entries) = fs::read_dir(&anvil_cellar) {
        if let Some(entry) = entries.filter_map(|e| e.ok()).max_by(|a, b| {
            a.file_name().to_string_lossy().cmp(&b.file_name().to_string_lossy())
        }) {
            return entry.file_name().to_str().map(|s| s.to_string());
        }
    }

    None
}

fn upgrade_plugins() -> i32 {
    println!("Checking for plugin updates...\n");

    let plugin_manager = crate::plugins::PluginManager::new();
    let plugins = plugin_manager.discover_plugins();

    if plugins.is_empty() {
        println!("No plugins installed.");
        return 2;
    }

    // Load configured repos
    let repos_file = dirs::home_dir()
        .map(|h| h.join(".config/anvil/repos.json"))
        .unwrap_or_else(|| PathBuf::from(".config/anvil/repos.json"));

    let repos = load_repos(&repos_file);

    if repos.is_empty() {
        println!("No repos configured. Add repos with 'anvil add-repo <user/repo>'");
        println!("Plugin upgrade unavailable without configured repos.");
        return 1;
    }

    let mut updated = 0;
    let mut failed = 0;

    for plugin in &plugins {
        // Check each plugin against all repos
        let plugin_name = &plugin.name;
        let mut found_update = false;

        for repo in &repos {
            let registry_url = format!(
                "{}/{}/{}/raw/main/registry.json",
                repo.server_url, repo.user, repo.repo
            );

            // Fetch registry from this repo
            if let Ok(resp) = ureq::get(&registry_url).call() {
                if let Ok(body) = resp.into_string() {
                    if let Ok(registry) = serde_json::from_str::<serde_json::Value>(&body) {
                        // Look for this plugin in the registry
                        if let Some(plugins_arr) = registry.get("modules").and_then(|p| p.as_array()) {
                            for item in plugins_arr {
                                if item.get("name").and_then(|n| n.as_str()) == Some(plugin_name.as_str()) {
                                    let remote_version = item.get("version")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("0.0.0");
                                    
                                    // For now, just re-download if found in registry
                                    if let Some(download_url) = item.get("download_url")
                                        .and_then(|u| u.as_str())
                                    {
                                        println!("Updating '{}' from {}/{}...", plugin_name, repo.user, repo.repo);
                                        
                                        // Download the plugin
                                        match download_plugin(plugin_name, download_url, &plugin.path) {
                                            Ok(_) => {
                                                println!("  Updated {} to version {}", plugin_name, remote_version);
                                                updated += 1;
                                                found_update = true;
                                            }
                                            Err(e) => {
                                                eprintln!("  Failed to update '{}': {}", plugin_name, e);
                                                failed += 1;
                                            }
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            if found_update {
                break; // Move to next plugin once updated
            }
        }
    }

    println!("\nUpgrade complete: {} updated, {} failed", updated, failed);

    if updated == 0 && failed == 0 {
        println!("All plugins are up-to-date.");
        2
    } else if failed > 0 {
        1
    } else {
        0
    }
}

#[derive(serde::Deserialize)]
struct Repo {
    user: String,
    repo: String,
    server_url: String,
}

fn load_repos(repos_file: &Path) -> Vec<Repo> {
    use std::fs;

    if !repos_file.exists() {
        return Vec::new();
    }

    if let Ok(content) = fs::read_to_string(repos_file) {
        if let Ok(config) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(repos_arr) = config.get("repos").and_then(|r| r.as_array()) {
                return repos_arr
                    .iter()
                    .filter_map(|r| {
                        Some(Repo {
                            user: r.get("user")?.as_str()?.to_string(),
                            repo: r.get("repo")?.as_str()?.to_string(),
                            server_url: r.get("server_url")
                                .and_then(|s| s.as_str())
                                .unwrap_or("https://github.com")
                                .to_string(),
                        })
                    })
                    .collect();
            }
        }
    }

    Vec::new()
}

fn download_plugin(name: &str, url: &str, dest: &Path) -> Result<(), String> {
    // Handle both single .rhai files and URLs pointing to directories
    let response = ureq::get(url)
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| format!("Failed to download: {}", e))?;

    let body = response
        .into_string()
        .map_err(|e| format!("Failed to read response: {}", e))?;

    if dest.is_dir() {
        // Write to plugin.rhai inside the directory
        let plugin_file = dest.join("plugin.rhai");
        std::fs::write(&plugin_file, body)
            .map_err(|e| format!("Failed to write plugin file: {}", e))?;
    } else {
        // Overwrite the file directly
        std::fs::write(dest, body)
            .map_err(|e| format!("Failed to write plugin file: {}", e))?;
    }

    Ok(())
}