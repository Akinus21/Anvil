use std::path::Path;
use std::fs;

const DEFAULT_COMMUNITY_REPO: &str = "Akinus21/Anvil-modules";

#[derive(serde::Deserialize)]
struct RegistryJson {
    version: u32,
    modules: Vec<RegistryModule>,
}

#[derive(serde::Deserialize)]
struct RegistryModule {
    id: String,
    name: String,
    version: String,
    author: Option<String>,
    license: Option<String>,
    repository: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    min_anvil_version: Option<String>,
    last_updated: Option<String>,
}

/// Execute plugin registry commands
pub fn execute(config_dir: &Path, args: Vec<String>) -> i32 {
    let subcommand = args.first().map(|s| s.as_str()).unwrap_or("add");
    let plugins_dir = config_dir.join("plugins");
    let repos_file = config_dir.join("repos.json");

    match subcommand {
        "add" => plugin_add(&args[1..], &plugins_dir, &repos_file),
        "list" => plugin_list(&plugins_dir),
        "search" => plugin_search(&repos_file, &args[1..]),
        _ => {
            println!("Unknown subcommand: {}", subcommand);
            println!("Usage:");
            println!("  anvil plugin add <source>   Add a plugin from registry or URL");
            println!("  anvil plugin list           List installed plugins");
            println!("  anvil plugin search <term>  Search available plugins");
            1
        }
    }
}

fn plugin_add(args: &[String], plugins_dir: &Path, repos_file: &Path) -> i32 {
    if args.is_empty() {
        println!("Usage: anvil plugin add <source>");
        println!("  source: registry:plugin-name  - Install from community registry");
        println!("  source: https://...           - Install from direct URL");
        return 1;
    }

    let source = &args[0];

    // Handle registry:plugin-name syntax
    if source.starts_with("registry:") {
        let plugin_name = source.trim_start_matches("registry:");
        install_from_registry(plugin_name, plugins_dir, repos_file)
    }
    // Handle direct URL
    else if source.starts_with("http://") || source.starts_with("https://") {
        install_from_url(source, plugins_dir)
    }
    // Assume registry shorthand (just plugin name)
    else if !source.contains('/') {
        install_from_registry(source, plugins_dir, repos_file)
    }
    // Handle user/repo:plugin syntax
    else if source.contains('/') && !source.starts_with("http") {
        install_from_custom_repo(source, plugins_dir)
    }
    else {
        println!("Invalid source: {}", source);
        println!("Use 'registry:plugin-name' or a direct URL.");
        1
    }
}

fn install_from_registry(plugin_name: &str, plugins_dir: &Path, repos_file: &Path) -> i32 {
    let config = load_repos_config(repos_file);

    let repos_to_search: Vec<(String, String, String)> = if config.is_empty() {
        vec![(
            "https://github.com".to_string(),
            DEFAULT_COMMUNITY_REPO.split('/').next().unwrap().to_string(),
            DEFAULT_COMMUNITY_REPO.split('/').nth(1).unwrap().to_string(),
        )]
    } else {
        config.iter().map(|r| (r.server_url.clone(), r.user.clone(), r.repo.clone())).collect()
    };

    let plugin_name_lower = plugin_name.to_lowercase();
    let mut found = false;
    let mut installed = false;

    for (server_url, user, repo) in repos_to_search {
        let registry_url = construct_raw_url(&server_url, &user, &repo, "registry.json");

        println!("Searching in {}/{}...", user, repo);

        match ureq::get(&registry_url).call() {
            Ok(response) => {
                if let Ok(body) = response.into_string() {
                    if let Ok(registry) = serde_json::from_str::<RegistryJson>(&body) {
                        if let Some(module) = registry.modules.iter().find(|m| m.id.to_lowercase() == plugin_name_lower) {
                            println!("Found plugin: {} ({})", module.name, module.id);
                            if let Some(desc) = &module.description {
                                println!("  {}", desc);
                            }

                            // Fetch the plugin file
                            let plugin_url = construct_raw_url(&server_url, &user, &repo, &format!("{}/plugin.rhai", plugin_name));

                            match ureq::get(&plugin_url).call() {
                                Ok(resp) => {
                                    if let Ok(content) = resp.into_string() {
                                        if let Err(e) = install_plugin_file(plugin_name, &content, plugins_dir) {
                                            println!("Error installing plugin: {}", e);
                                            return 1;
                                        }
                                        println!("Installed plugin: {}", plugin_name);
                                        found = true;
                                        installed = true;
                                    }
                                }
                                Err(_e) => {
                                    // Try manifest.xml approach (for modules that work as plugins)
                                    let manifest_url = construct_raw_url(&server_url, &user, &repo, &format!("{}/manifest.xml", plugin_name));
                                    match ureq::get(&manifest_url).call() {
                                        Ok(resp) => {
                                            if let Ok(manifest) = resp.into_string() {
                                                if let Err(e) = install_plugin_from_manifest(plugin_name, &manifest, plugins_dir) {
                                                    println!("Error installing plugin: {}", e);
                                                    return 1;
                                                }
                                                println!("Installed plugin: {} (via manifest)", plugin_name);
                                                found = true;
                                                installed = true;
                                            }
                                        }
                                        Err(_) => {
                                            println!("  Plugin file not found in this repo");
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => {
                println!("  Warning: Could not fetch {}: {}", repo, e);
            }
        }

        if found {
            break;
        }
    }

    if !found {
        println!("Plugin '{}' not found in any registry", plugin_name);
        return 1;
    }

    if installed {
        0
    } else {
        1
    }
}

fn install_from_custom_repo(source: &str, plugins_dir: &Path) -> i32 {
    // Handle user/repo:plugin-name, user/repo/plugin-name, or full URL
    let parts: Vec<&str> = source.split(':').collect();
    let (user_repo, plugin_name) = if parts.len() == 2 {
        (parts[0].to_string(), parts[1])
    } else {
        let parts: Vec<&str> = source.split('/').collect();
        if parts.len() >= 2 {
            let repo = parts[parts.len() - 1];
            let user_repo_parts = &parts[..parts.len() - 1];
            (user_repo_parts.join("/"), repo)
        } else {
            println!("Invalid format. Use user/repo:plugin-name or full URL");
            return 1;
        }
    };

    // Parse the repo (handles both owner/repo and full URLs)
    let (server_url, user, repo) = match parse_repo_input(&user_repo) {
        Ok(result) => result,
        Err(e) => {
            println!("Error: {}", e);
            return 1;
        }
    };

    println!("Fetching from {}/{} ({})...", user, repo, server_url);

    let registry_url = construct_raw_url(&server_url, &user, &repo, "registry.json");

    match ureq::get(&registry_url).call() {
        Ok(response) => {
            if let Ok(body) = response.into_string() {
                if let Ok(registry) = serde_json::from_str::<RegistryJson>(&body) {
                    let plugin_name_lower = plugin_name.to_lowercase();
                    if let Some(module) = registry.modules.iter().find(|m| m.id.to_lowercase() == plugin_name_lower) {
                        println!("Found plugin: {} ({})", module.name, module.id);

                        let plugin_url = construct_raw_url(&server_url, &user, &repo, &format!("{}/plugin.rhai", plugin_name));

                        match ureq::get(&plugin_url).call() {
                            Ok(resp) => {
                                if let Ok(content) = resp.into_string() {
                                    if let Err(e) = install_plugin_file(plugin_name, &content, plugins_dir) {
                                        println!("Error installing plugin: {}", e);
                                        return 1;
                                    }
                                    println!("Installed plugin: {}", plugin_name);
                                    return 0;
                                }
                            }
                            Err(_) => {
                                println!("Plugin file not found");
                                return 1;
                            }
                        }
                    } else {
                        println!("Plugin '{}' not found in {}/{}", plugin_name, user, repo);
                        return 1;
                    }
                }
            }
            println!("Failed to parse registry");
            1
        }
        Err(e) => {
            println!("Failed to fetch registry: {}", e);
            1
        }
    }
}

fn install_from_url(url: &str, plugins_dir: &Path) -> i32 {
    println!("Fetching plugin from: {}", url);

    match ureq::get(url).call() {
        Ok(response) => {
            if let Ok(content) = response.into_string() {
                // Extract plugin name from URL
                let plugin_name = url
                    .split('/')
                    .last()
                    .unwrap_or("plugin")
                    .trim_end_matches(".rhai")
                    .trim_end_matches(".rh");

                if let Err(e) = install_plugin_file(plugin_name, &content, plugins_dir) {
                    println!("Error installing plugin: {}", e);
                    return 1;
                }
                println!("Installed plugin: {}", plugin_name);
                0
            } else {
                println!("Failed to read plugin content");
                1
            }
        }
        Err(e) => {
            println!("Failed to fetch plugin: {}", e);
            1
        }
    }
}

fn install_plugin_file(name: &str, content: &str, plugins_dir: &Path) -> std::io::Result<()> {
    if !plugins_dir.exists() {
        fs::create_dir_all(plugins_dir)?;
    }

    let plugin_path = plugins_dir.join(format!("{}.rhai", name));

    // Check if already exists
    if plugin_path.exists() {
        println!("Plugin '{}' already exists, overwriting", name);
    }

    fs::write(&plugin_path, content)?;
    Ok(())
}

fn install_plugin_from_manifest(name: &str, manifest: &str, plugins_dir: &Path) -> std::io::Result<()> {
    if !plugins_dir.exists() {
        fs::create_dir_all(plugins_dir)?;
    }

    let plugin_path = plugins_dir.join(format!("{}.rhai", name));

    // Create a wrapper script that loads the manifest and executes based on it
    let wrapper_content = format!(
        r#"// Auto-generated plugin wrapper for {}
// Manifest:
{}

{}
"#,
        name, manifest, "// Add your plugin code below"
    );

    fs::write(&plugin_path, wrapper_content)?;
    Ok(())
}

fn plugin_list(plugins_dir: &Path) -> i32 {
    if !plugins_dir.exists() {
        println!("No plugins installed.");
        return 0;
    }

    println!("Installed plugins:");

    match fs::read_dir(plugins_dir) {
        Ok(entries) => {
            let mut plugins: Vec<_> = entries
                .filter_map(|e| e.ok())
                .filter(|e| {
                    let path = e.path();
                    path.extension().map(|ext| ext == "rhai" || ext == "rh").unwrap_or(false)
                })
                .collect();

            plugins.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

            if plugins.is_empty() {
                println!("  No plugins found.");
            } else {
                for entry in plugins {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let name = name.trim_end_matches(".rhai").trim_end_matches(".rh");
                    println!("  {}", name);
                }
            }
        }
        Err(e) => {
            println!("Error reading plugins directory: {}", e);
            return 1;
        }
    }

    0
}

fn plugin_search(repos_file: &Path, args: &[String]) -> i32 {
    if args.is_empty() {
        println!("Usage: anvil plugin search <term>");
        return 1;
    }

    let query = args.join(" ").to_lowercase();
    let config = load_repos_config(repos_file);

    let repos_to_search: Vec<(String, String, String)> = if config.is_empty() {
        vec![(
            "https://github.com".to_string(),
            DEFAULT_COMMUNITY_REPO.split('/').next().unwrap().to_string(),
            DEFAULT_COMMUNITY_REPO.split('/').nth(1).unwrap().to_string(),
        )]
    } else {
        config.iter().map(|r| (r.server_url.clone(), r.user.clone(), r.repo.clone())).collect()
    };

    println!("Searching for: {}\n", query);

    let mut found_any = false;

    for (server_url, user, repo) in repos_to_search {
        let registry_url = construct_raw_url(&server_url, &user, &repo, "registry.json");

        match ureq::get(&registry_url).call() {
            Ok(response) => {
                if let Ok(body) = response.into_string() {
                    if let Ok(registry) = serde_json::from_str::<RegistryJson>(&body) {
                        let matches: Vec<_> = registry.modules.iter()
                            .filter(|m| {
                                m.id.to_lowercase().contains(&query)
                                    || m.name.to_lowercase().contains(&query)
                                    || m.description.as_ref().map(|d| d.to_lowercase().contains(&query)).unwrap_or(false)
                                    || m.tags.as_ref().map(|t| t.iter().any(|tag| tag.to_lowercase().contains(&query))).unwrap_or(false)
                            })
                            .collect();

                        if !matches.is_empty() {
                            found_any = true;
                            println!("[{}]", format!("{}/{}", user, repo));
                            for module in matches {
                                println!("  {:20} ({})", module.name, module.id);
                                if let Some(desc) = &module.description {
                                    println!("  {}", desc);
                                }
                            }
                            println!();
                        }
                    }
                }
            }
            Err(e) => {
                println!("Warning: Could not fetch {}: {}", repo, e);
            }
        }
    }

    if !found_any {
        println!("No plugins found matching: {}", query);
    }

    0
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Repo {
    pub user: String,
    pub repo: String,
    #[serde(default)]
    pub server_url: String,
    #[serde(default)]
    pub is_default: bool,
}

/// Parses a repo input (URL or owner/repo) and returns (server_url, owner, repo).
fn parse_repo_input(input: &str) -> Result<(String, String, String), String> {
    if input.is_empty() {
        return Err("Repo input cannot be empty".to_string());
    }

    if input.starts_with("https://") || input.starts_with("http://") {
        return parse_repo_url(input);
    }

    let parts: Vec<&str> = input.split('/').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid repo format: '{}'. Use owner/repo or full URL", input));
    }

    let owner = parts[0].to_string();
    let repo = parts[1].to_string();

    if owner.is_empty() || repo.is_empty() {
        return Err("Owner and repo cannot be empty".to_string());
    }

    Ok(("https://github.com".to_string(), owner, repo))
}

fn parse_repo_url(url: &str) -> Result<(String, String, String), String> {
    let url = url.trim_end_matches('/');

    let without_protocol = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");

    let parts: Vec<&str> = without_protocol.split('/').collect();
    if parts.len() < 2 {
        return Err(format!("Invalid URL format: {}", url));
    }

    let host = parts[0].to_string();
    let owner = parts[1].to_string();
    let repo = parts.get(2).map(|s| s.to_string()).ok_or_else(|| {
        format!("URL must contain owner and repo: {}", url)
    })?;

    let server_url = if host == "github.com" {
        "https://github.com".to_string()
    } else {
        format!("https://{}", host)
    };

    Ok((server_url, owner, repo))
}

/// Constructs the raw content URL for a given repo based on server type.
fn construct_raw_url(server_url: &str, owner: &str, repo: &str, path: &str) -> String {
    if server_url == "https://github.com" {
        format!(
            "https://raw.githubusercontent.com/{}/{}/main/{}",
            owner, repo, path
        )
    } else if server_url.contains("gitlab") {
        format!(
            "{}/{}/{}/-/raw/main/{}",
            server_url, owner, repo, path
        )
    } else {
        format!(
            "{}/{}/{}/raw/main/{}",
            server_url, owner, repo, path
        )
    }
}

fn load_repos_config(repos_file: &Path) -> Vec<Repo> {
    #[derive(serde::Serialize, serde::Deserialize)]
    struct RepoConfig {
        repos: Vec<Repo>,
    }

    if let Ok(content) = fs::read_to_string(repos_file) {
        if let Ok(config) = serde_json::from_str::<RepoConfig>(&content) {
            return config.repos;
        }
    }
    Vec::new()
}