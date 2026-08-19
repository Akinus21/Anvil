use std::path::Path;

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
    // `anvil upgrade plugins` used to have its own hand-rolled update
    // logic here, but it looked for a `download_url` field that
    // registry.json's schema doesn't have — so it silently updated
    // nothing, ever — and it read repos.json from the wrong path
    // (~/.config/anvil/repos.json instead of ~/.anvil/repos.json). It's
    // superseded by `anvil plugin update`, which also has an actual
    // version comparison and a per-plugin install manifest to compare
    // against. Delegate here so there's one implementation, not two.
    match crate::plugins::commands::plugin_update(None) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}