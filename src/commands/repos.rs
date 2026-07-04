use std::path::Path;
use std::fs;

const DEFAULT_COMMUNITY_REPO: &str = "Akinus21/Anvil-modules";

#[derive(serde::Serialize, serde::Deserialize)]
struct RepoConfig {
    repos: Vec<Repo>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Repo {
    user: String,
    repo: String,
    #[serde(default)]
    server_url: String,
    #[serde(default)]
    is_default: bool,
}

/// Parses a repo input (URL or owner/repo) and returns (server_url, owner, repo).
/// Detects server type from hostname patterns.
fn parse_repo_input(input: &str) -> Result<(String, String, String), String> {
    // Early exit for empty input
    if input.is_empty() {
        return Err("Repo input cannot be empty".to_string());
    }

    // Handle full HTTPS URL
    if input.starts_with("https://") || input.starts_with("http://") {
        return parse_repo_url(input);
    }

    // Handle owner/repo format (GitHub default)
    let parts: Vec<&str> = input.split('/').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid repo format: '{}'. Use owner/repo or full URL", input));
    }

    let owner = parts[0].to_string();
    let repo = parts[1].to_string();

    // Validate basic format
    if owner.is_empty() || repo.is_empty() {
        return Err("Owner and repo cannot be empty".to_string());
    }

    // GitHub is the default
    Ok(("https://github.com".to_string(), owner, repo))
}

/// Parses a full repository URL and extracts server_url, owner, and repo.
fn parse_repo_url(url: &str) -> Result<(String, String, String), String> {
    // Parse the URL to extract hostname and path
    let url = url.trim_end_matches('/');

    // Extract hostname from URL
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

    // Determine server URL based on host
    let server_url = if host == "github.com" {
        "https://github.com".to_string()
    } else {
        // Forgejo, Gitea, GitLab, or other self-hosted
        format!("https://{}", host)
    };

    Ok((server_url, owner, repo))
}

/// Constructs the raw content URL for a given repo based on server type.
fn construct_raw_url(server_url: &str, owner: &str, repo: &str, path: &str) -> String {
    if server_url == "https://github.com" {
        // GitHub uses raw.githubusercontent.com
        format!(
            "https://raw.githubusercontent.com/{}/{}/main/{}",
            owner, repo, path
        )
    } else if server_url.contains("gitlab") {
        // GitLab uses /-/raw/ for raw files
        format!(
            "{}/{}/{}/-/raw/main/{}",
            server_url, owner, repo, path
        )
    } else {
        // Forgejo, Gitea, and others use /raw/ endpoint
        format!(
            "{}/{}/{}/raw/main/{}",
            server_url, owner, repo, path
        )
    }
}

#[allow(dead_code)]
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

pub fn execute(config_dir: &Path, args: Vec<String>) -> i32 {
    let subcommand = args.first().map(|s| s.as_str()).unwrap_or("list-repos");
    let repos_file = config_dir.join("repos.json");
    let remaining_args = args[1..].to_vec();

    match subcommand {
        "add-repo" => add_repo(&repos_file, &remaining_args),
        "list-repos" => list_repos(&repos_file),
        "search-mods" | "search-mod" | "mod-search" => search_modules(&repos_file, &remaining_args),
        _ => {
            println!("Unknown subcommand: {}", subcommand);
            println!("Usage:");
            println!("  anvil add-repo <user/repo>   Add a repo to track");
            println!("  anvil list-repos             List configured repos");
            println!("  anvil search-mods <term>     Search modules");
            1
        }
    }
}

fn add_repo(repos_file: &Path, args: &[String]) -> i32 {
    if args.is_empty() {
        println!("Usage: anvil add-repo <user/repo> or <full-url>");
        println!("Examples:");
        println!("  anvil add-repo myname/my-plugins");
        println!("  anvil add-repo https://forge.akinus21.com/akinus/anvil-plugins");
        return 1;
    }

    let input = &args[0];

    // Parse the repo input (URL or owner/repo)
    let (server_url, user, repo) = match parse_repo_input(input) {
        Ok(result) => result,
        Err(e) => {
            println!("Error: {}", e);
            return 1;
        }
    };

    let mut config = load_repos_config(repos_file);

    // Check if repo is already tracked (match by server_url + user + repo)
    if config.repos.iter().any(|r| r.server_url == server_url && r.user == user && r.repo == repo) {
        println!("Repo {}/{} from {} is already tracked", user, repo, server_url);
        return 1;
    }

    // Test connectivity using the registry.json endpoint
    let test_url = construct_raw_url(&server_url, &user, &repo, "registry.json");

    println!("Checking repo at {}...", server_url);
    if let Err(e) = ureq::get(&test_url).call() {
        println!("Error: Could not fetch {}/{} from {} - {}", user, repo, server_url, e);
        return 1;
    }

    config.repos.push(Repo {
        user,
        repo,
        server_url,
        is_default: false,
    });

    if let Err(e) = fs::write(repos_file, serde_json::to_string_pretty(&config).unwrap()) {
        println!("Error saving repos config: {}", e);
        return 1;
    }

    println!("Added repo successfully");
    0
}

fn list_repos(repos_file: &Path) -> i32 {
    let config = load_repos_config(repos_file);

    if config.repos.is_empty() {
        println!("No repos configured. Using default community repo:");
        println!("  {} (default)", DEFAULT_COMMUNITY_REPO);
        return 0;
    }

    println!("Configured repos:");
    for repo in &config.repos {
        let mark = if repo.is_default { " [default]" } else { "" };
        if repo.server_url == "https://github.com" {
            println!("  {}/{}{}", repo.user, repo.repo, mark);
        } else {
            println!("  {}/{}{} ({})", repo.user, repo.repo, mark, repo.server_url);
        }
    }
    0
}

fn search_modules(repos_file: &Path, args: &[String]) -> i32 {
    if args.is_empty() {
        println!("Usage: anvil search-mods <term>");
        return 1;
    }

    let query = args.join(" ").to_lowercase();
    let config = load_repos_config(repos_file);
    let mut all_modules: Vec<(String, RegistryModule)> = Vec::new();

    let repos_to_search: Vec<Repo> = if config.repos.is_empty() {
        vec![Repo {
            user: DEFAULT_COMMUNITY_REPO.split('/').next().unwrap().to_string(),
            repo: DEFAULT_COMMUNITY_REPO.split('/').nth(1).unwrap().to_string(),
            server_url: "https://github.com".to_string(),
            is_default: true,
        }]
    } else {
        config.repos
    };

    println!("Searching for: {}", query);
    for repo in repos_to_search {
        let url = construct_raw_url(&repo.server_url, &repo.user, &repo.repo, "registry.json");

        match ureq::get(&url).call() {
            Ok(response) => {
                if let Ok(body) = response.into_string() {
                    if let Ok(registry) = serde_json::from_str::<RegistryJson>(&body) {
                        for module in registry.modules {
                            if module.id.to_lowercase().contains(&query)
                                || module.name.to_lowercase().contains(&query)
                                || module.description.as_ref().map(|d| d.to_lowercase().contains(&query)).unwrap_or(false)
                                || module.tags.as_ref().map(|t| t.iter().any(|tag| tag.to_lowercase().contains(&query))).unwrap_or(false)
                            {
                                all_modules.push((format!("{}/{}", repo.user, repo.repo), module));
                            }
                        }
                    }
                }
            }
            Err(e) => {
                println!("Warning: Could not fetch {}: {}", repo.repo, e);
            }
        }
    }

    if all_modules.is_empty() {
        println!("No modules found matching: {}", query);
    } else {
        println!("\nFound {} module(s):", all_modules.len());
        for (repo_name, module) in all_modules {
            println!("\n  [{}]", repo_name);
            println!("  {:20} ({})", module.name, module.id);
            if let Some(desc) = &module.description {
                println!("  {}", desc);
            }
            if let Some(tags) = &module.tags {
                if !tags.is_empty() {
                    println!("  Tags: {}", tags.join(", "));
                }
            }
        }
    }
    0
}

fn load_repos_config(repos_file: &Path) -> RepoConfig {
    if let Ok(content) = fs::read_to_string(repos_file) {
        if let Ok(config) = serde_json::from_str(&content) {
            return config;
        }
    }
    RepoConfig { repos: Vec::new() }
}
