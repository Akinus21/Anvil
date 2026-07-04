use std::path::Path;

pub fn execute(config_dir: &Path, no_fix: bool) -> i32 {
    println!("Anvil Doctor - Diagnosing issues...\n");

    let mut issues_found = 0;
    let mut fixed = 0;

    println!("=== Config Directory ===");
    if !config_dir.exists() {
        if !no_fix {
            match std::fs::create_dir_all(config_dir) {
                Ok(_) => {
                    println!("  [FIXED] Created config directory: {:?}", config_dir);
                    fixed += 1;
                }
                Err(e) => {
                    println!("  [ERROR] Failed to create config directory: {}", e);
                    issues_found += 1;
                }
            }
        } else {
            println!("  [WARN] Config directory does not exist: {:?}", config_dir);
            println!("         Run without --no-fix to create it automatically");
            issues_found += 1;
        }
    } else {
        println!("  [OK] Config directory exists");
    }

    println!("\n=== Shell Configuration ===");
    let home = dirs::home_dir().unwrap_or_default();
    let shell_files = vec![
        home.join(".bashrc"),
        home.join(".zshrc"),
    ];

    let mut anvil_in_shell = false;
    for shell_file in &shell_files {
        if shell_file.exists() {
            let content = std::fs::read_to_string(shell_file).unwrap_or_default();
            if content.contains("anvil") {
                println!("  [OK] anvil found in {:?}", shell_file);
                anvil_in_shell = true;
                break;
            }
        }
    }

    if !anvil_in_shell && !no_fix {
        let export_line = format!(r#"# Anvil
export ANVIL_HOME="{}"
export PATH="$ANVIL_HOME/bin:$PATH"
"#, config_dir.display());
        for shell_file in &shell_files {
            if shell_file.exists() {
                match std::fs::read_to_string(shell_file) {
                    Ok(content) => {
                        if !content.contains("anvil") {
                            match std::fs::write(shell_file, content.clone() + &*export_line) {
                                Ok(_) => {
                                    println!("  [FIXED] Added Anvil to {:?}", shell_file);
                                    fixed += 1;
                                    anvil_in_shell = true;
                                }
                                Err(e) => {
                                    println!("  [ERROR] Failed to update {:?}: {}", shell_file, e);
                                    issues_found += 1;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        println!("  [ERROR] Failed to read {:?}: {}", shell_file, e);
                        issues_found += 1;
                    }
                }
            }
        }
    } else if !anvil_in_shell {
        println!("  [WARN] Anvil not found in shell configuration");
        println!("         Run without --no-fix to add it automatically");
        issues_found += 1;
    }

    println!("\n=== Autoupdate Scheduler ===");
    let scheduler = detect_scheduler();
    println!("  Detected scheduler: {}", scheduler);

    match scheduler {
        "systemd" => check_systemd_autoupdate(no_fix, &mut fixed, &mut issues_found),
        "launchd" => check_launchd_autoupdate(no_fix, &mut fixed, &mut issues_found),
        "cron" => check_cron_autoupdate(no_fix, &mut fixed, &mut issues_found),
        _ => println!("  [OK] No autoupdate scheduler detected"),
    }

    println!("\n=== Binary Installation ===");
    let bin_dir = config_dir.join("bin");
    let anvil_bin = bin_dir.join("anvil");
    if anvil_bin.exists() {
        if let Ok(metadata) = std::fs::metadata(&anvil_bin) {
            println!("  [OK] anvil binary found: {} bytes", metadata.len());
        }
    } else {
        if !no_fix {
            let _ = std::process::Command::new("brew")
                .args(["update"])
                .output();

            let anvil_installed = std::process::Command::new("brew")
                .args(["list", "anvil"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);

            if anvil_installed {
                let upgrade_result = std::process::Command::new("brew")
                    .args(["upgrade", "anvil"])
                    .output();

                match upgrade_result {
                    Ok(output) => {
                        if output.status.success() {
                            println!("  [FIXED] anvil upgraded via Homebrew");
                            fixed += 1;
                        } else {
                            println!("  [WARN] upgrade failed, use 'brew upgrade anvil' manually");
                            issues_found += 1;
                        }
                    }
                    Err(e) => {
                        println!("  [WARN] failed to run brew upgrade: {}", e);
                        issues_found += 1;
                    }
                }
            } else {
                println!("  [WARN] anvil not installed via Homebrew");
                println!("         Run 'brew install anvil' to install");
                issues_found += 1;
            }
        } else {
            println!("  [WARN] anvil binary not found in {:?}", anvil_bin);
            println!("         Run without --no-fix to auto-install via Homebrew");
            issues_found += 1;
        }
    }

    println!("\n=== GitHub Update Check ===");
    if let Ok(response) = ureq::get("https://api.github.com/repos/Akinus21/anvil/releases/latest")
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if let Ok(body) = response.into_string() {
            if let Ok(releases) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(tag_name) = releases.get("tag_name").and_then(|t| t.as_str()) {
                    let current_version = env!("CARGO_PKG_VERSION");
                    if tag_name != format!("v{}", current_version) {
                        println!("  [INFO] Update available: {} -> {}", current_version, tag_name);
                    } else {
                        println!("  [OK] anvil is up to date (v{})", current_version);
                    }
                }
            }
        } else {
            println!("  [INFO] Could not parse releases");
        }
    } else {
        println!("  [INFO] Could not connect to check for updates");
    }

    println!("\n=== Completions ===");
    let completions_dir = config_dir.join("completions");
    let completion_files = vec![
        completions_dir.join("anvil"),
        completions_dir.join("_anvil"),
        completions_dir.join("anvil.fish"),
    ];
    let mut has_completion = false;
    for cf in &completion_files {
        if cf.exists() {
            has_completion = true;
            break;
        }
    }
    if has_completion {
        println!("  [OK] Shell completions found");
    } else {
        println!("  [INFO] No completions installed. Run 'anvil completion bash --install' to set up");
    }

    if !no_fix && fixed > 0 {
        println!("\n[FIXED] {} issues fixed automatically", fixed);
    }

    if issues_found > 0 {
        if !no_fix {
            println!("\n[ERROR] {} issues found (some auto-fixed).", issues_found);
        } else {
            println!("\n[ERROR] {} issues found. Run without --no-fix to auto-fix.", issues_found);
        }
        1
    } else if !no_fix && fixed == 0 {
        println!("\n[OK] Everything looks good!");
        0
    } else {
        println!("\n[OK] No issues detected");
        0
    }
}

fn detect_scheduler() -> &'static str {
    if std::process::Command::new("which")
        .arg("systemctl")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return "systemd";
    }

    if std::process::Command::new("which")
        .arg("launchctl")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return "launchd";
    }

    if std::process::Command::new("which")
        .arg("crontab")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return "cron";
    }

    "unknown"
}

fn check_systemd_autoupdate(no_fix: bool, fixed: &mut i32, issues_found: &mut i32) {
    let home = dirs::home_dir().unwrap_or_default();
    let service_path = home.join(".config/systemd/user/anvil-updater.service");
    let timer_path = home.join(".config/systemd/user/anvil-updater.timer");

    let mut needs_update = false;

    if service_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&service_path) {
            if content.contains("brew update && brew upgrade anvil") {
                needs_update = true;
                println!("  [WARN] Found deprecated autoupdate service (uses 'brew update')");
                *issues_found += 1;
            } else if content.contains("anvil upgrade") {
                println!("  [OK] Autoupdate service is up to date");
            }
        }
    }

    if needs_update && !no_fix {
        let service_content = r#"[Unit]
Description=Anvil Auto Update

[Service]
Type=oneshot
ExecStart=/bin/bash -c 'anvil upgrade'
"#;

        if std::fs::write(&service_path, service_content).is_ok() {
            println!("    [FIXED] Updated autoupdate service to use 'anvil upgrade'");
            *fixed += 1;
            *issues_found -= 1;

            let _ = std::process::Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .output();
            let _ = std::process::Command::new("systemctl")
                .args(["--user", "enable", "anvil-updater.timer"])
                .output();
            let _ = std::process::Command::new("systemctl")
                .args(["--user", "start", "anvil-updater.timer"])
                .output();
        }
    }

    if !service_path.exists() && !timer_path.exists() {
        println!("  [INFO] No autoupdate timers installed");
    }
}

fn check_launchd_autoupdate(no_fix: bool, fixed: &mut i32, issues_found: &mut i32) {
    let plist_path = dirs::home_dir()
        .map(|h| h.join("Library/LaunchAgents/com.anvil.autoupdate.plist"))
        .unwrap_or_default();

    if plist_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&plist_path) {
            if content.contains("brew update && brew upgrade") {
                println!("  [WARN] Found deprecated autoupdate plist (uses 'brew update')");
                *issues_found += 1;

                if !no_fix {
                    let home = dirs::home_dir().unwrap_or_default();
                    let new_plist = home.join("Library/LaunchAgents/com.anvil.autoupdate.plist");
                    let new_content = content.replace(
                        "brew update && brew upgrade anvil",
                        "anvil upgrade"
                    );
                    if std::fs::write(&new_plist, new_content).is_ok() {
                        println!("    [FIXED] Updated autoupdate plist to use 'anvil upgrade'");
                        *fixed += 1;
                        *issues_found -= 1;

                        let _ = std::process::Command::new("launchctl")
                            .args(["unload", plist_path.to_str().unwrap_or_default()])
                            .output();
                        let _ = std::process::Command::new("launchctl")
                            .args(["load", new_plist.to_str().unwrap_or_default()])
                            .output();
                    }
                }
            } else if content.contains("anvil upgrade") {
                println!("  [OK] Autoupdate plist is up to date");
            }
        }
    } else {
        println!("  [INFO] No autoupdate plist installed");
    }
}

fn check_cron_autoupdate(no_fix: bool, fixed: &mut i32, issues_found: &mut i32) {
    let result = std::process::Command::new("crontab")
        .args(["-l"])
        .output();

    if let Ok(output) = result {
        let crontab = String::from_utf8_lossy(&output.stdout);
        if crontab.contains("anvil") {
            if crontab.contains("brew update && brew upgrade") {
                println!("  [WARN] Found deprecated cron entry (uses 'brew update')");
                *issues_found += 1;

                if !no_fix {
                    let new_crontab = crontab.lines()
                        .map(|line| {
                            if line.contains("brew update && brew upgrade anvil") {
                                line.replace("brew update && brew upgrade anvil", "anvil upgrade")
                            } else {
                                line.to_string()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n");

                    let result = std::process::Command::new("bash")
                        .args(["-c", &format!("echo '{}' | crontab -", new_crontab)])
                        .output();

                    if result.map(|o| o.status.success()).unwrap_or(false) {
                        println!("    [FIXED] Updated cron entry to use 'anvil upgrade'");
                        *fixed += 1;
                        *issues_found -= 1;
                    }
                }
            } else if crontab.contains("anvil upgrade") {
                println!("  [OK] Autoupdate cron entry is up to date");
            }
        } else {
            println!("  [INFO] No anvil cron entry found");
        }
    } else {
        println!("  [INFO] No crontab entries");
    }
}
