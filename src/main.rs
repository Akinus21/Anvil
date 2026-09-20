use clap::{Command, Arg, ArgAction};
use std::path::PathBuf;

mod commands;
mod plugins;

use commands::{autoupdate, build_command, doctor, repos, upgrade};
use plugins::PluginManager;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Builds the clap Command with custom help template that includes plugin help.
fn build_cli() -> Command {
    // Collect plugin help before building the command
    let plugin_help_map = PluginManager::get_plugin_help();
    let mut plugin_help_text = String::new();
    if !plugin_help_map.is_empty() {
        plugin_help_text.push_str("\nPLUGIN HELP:\n");
        for (name, help_text) in &plugin_help_map {
            plugin_help_text.push_str(&format!("  {}: {}\n", name, help_text));
        }
    }

    let help_template = format!(
        r#"Anvil - Modular CLI tool runner

USAGE:
    anvil [OPTIONS]
    anvil <plugin-name> [args]    Run a plugin directly
    anvil plugin <action>          Plugin management (list, add, remove, search)

OPTIONS:
    -d, --debug                   Print debug info
    --doctor                      Diagnose and fix issues
    --build-command               Build a new command interactively
    -h, --help                    Print help
    -v, --version                 Print version

PLUGIN COMMANDS:
    anvil plugin list              List installed plugins
    anvil plugin add <source>      Add a plugin from registry or URL
    anvil plugin install <name>    Install a plugin by name from configured repos
    anvil plugin remove <name>     Remove a plugin by name
    anvil plugin enable <name>     Enable a disabled plugin
    anvil plugin disable <name>    Disable a plugin
    anvil plugin search <query>    Search for plugins
    anvil plugin update [name]     Update installed plugin(s) from their source repo

REPO COMMANDS:
    anvil add-repo <user/repo>     Add a community repo
    anvil list-repos               List configured repos
{plugin_help_text}
EXAMPLES:
    anvil my-plugin arg1 arg2     Run a plugin with arguments
    anvil procfind python         Run procfind plugin with arg "python"
    anvil plugin list              Show all installed plugins
    anvil add-repo user/repo      Add a plugin repository
    anvil --doctor                Diagnose configuration issues

For more information, see: anvil --help"#
    );

    Command::new("anvil")
        .version(VERSION)
        .about("Modular CLI tool runner")
        .help_template(help_template)
        .arg(
            Arg::new("debug")
                .short('d')
                .long("debug")
                .action(ArgAction::SetTrue)
                .help("Print debug info")
        )
        .arg(
            Arg::new("doctor")
                .long("doctor")
                .action(ArgAction::SetTrue)
                .help("Diagnose and fix issues")
        )
        .arg(
            Arg::new("build-command")
                .long("build-command")
                .action(ArgAction::SetTrue)
                .help("Build a new command interactively")
        )
        // Positional arg for subcommands OR plugin passthrough
        // When plugin flag is set: this is plugin-action (list, add, remove, search)
        // Otherwise: this is plugin-name to run directly
        .arg(
            Arg::new("positional")
                .help("Plugin action, repo source, or plugin name")
                .required(false)
        )
        // Additional args for plugin actions or plugin passthrough
        .arg(
            Arg::new("positional-args")
                .help("Additional arguments")
                .num_args(..)
                .allow_hyphen_values(true)
        )
        .arg(
            Arg::new("completions")
                .long("completions")
                .help("Print completion candidates for a plugin action")
                .num_args(2)
        )
}

fn get_config_dir() -> PathBuf {
    if let Ok(sudo_user) = std::env::var("SUDO_USER") {
        if let Ok(home) = std::env::var("HOME") {
            if home.contains(&sudo_user) || home == format!("/var/home/{}", sudo_user) || home == format!("/home/{}", sudo_user) {
                return PathBuf::from(&home).join(".anvil");
            }
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".anvil")
}

fn get_log_path() -> PathBuf {
    get_config_dir().join("anvil.log")
}

fn main() {
    // Ensure required directories exist before any other operations.
    if let Err(e) = PluginManager::ensure_directories() {
        eprintln!("Warning: {}", e);
    }

    let matches = build_cli().get_matches();
    let config_dir = get_config_dir();

    // Initialize PluginManager early to auto-discover plugins before anything else.
    // This ensures any .rhai files dropped in the plugins folder are immediately available.
    let plugin_manager = PluginManager::new();

    let debug = matches.get_flag("debug");
    if debug {
        eprintln!("Config dir: {:?}", config_dir);
        eprintln!("Log file: {:?}", get_log_path());
        eprintln!("Plugins dir: {:?}", plugin_manager.plugins_dir());
    }

    let doctor = matches.get_flag("doctor");
    let build_command = matches.get_flag("build-command");
    let positional = matches.get_one::<String>("positional").cloned();
    let positional_args: Vec<_> = matches
        .get_many::<String>("positional-args")
        .map(|v| v.map(|s| s.to_string()).collect())
        .unwrap_or_default();

    let completions: Option<(String, String)> =
        matches.get_many::<String>("completions").map(|v| {
            let mut parts = v.map(|s| s.to_string());
            let plugin = parts.next().unwrap();
            let action = parts.next().unwrap();
            (plugin, action)
        });

    let exit_code = match () {
        // Debug flag - already handled above
        _ if debug => 0,

        // Built-in commands
        _ if doctor => doctor::execute(&config_dir, false),
        _ if build_command => build_command::execute(&config_dir),

        // --completions <plugin> <action>: print completion candidates for a plugin action
        _ if completions.is_some() => {
            let (plugin, action) = completions.unwrap();
            match plugin_manager.run_completions(&plugin, &action) {
                Ok(candidates) => {
                    for c in candidates {
                        println!("{}", c);
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    1
                }
            }
        }

        // Repo subcommand: anvil add-repo <user/repo>
        _ if positional.as_deref() == Some("add-repo") => {
            let source = positional_args.first().cloned();
            match source {
                Some(s) => repos::execute(&config_dir, vec!["add-repo".to_string(), s]),
                None => {
                    eprintln!("Missing repo source. Usage: anvil add-repo <user/repo>");
                    std::process::exit(1);
                }
            }
        }

        // List repos: anvil list-repos
        _ if positional.as_deref() == Some("list-repos") => {
            repos::execute(&config_dir, vec!["list-repos".to_string()])
        }

        // Upgrade command: anvil upgrade [plugins|anvil]
        _ if positional.as_deref() == Some("upgrade") => {
            upgrade::execute(&config_dir, positional_args)
        }

        // Autoupdate command: anvil autoupdate <subcommand>
        _ if positional.as_deref() == Some("autoupdate") => {
            autoupdate::execute(&config_dir, positional_args)
        }

        // Plugin subcommand: anvil plugin <action> [args]
        _ if positional.as_deref() == Some("plugin") => {
            let action = positional_args.first().map(|s| s.as_str()).unwrap_or("list");
            match action {
                "list" => {
                    for p in plugin_manager.discover_plugins().iter() {
                        let status = if p.enabled { "enabled" } else { "disabled" };
                        println!("  - {} [{}] ({})", p.name, status, p.path.display());
                    }
                    0
                }
                "add" => {
                    let source = positional_args.get(1).map(|s| s.as_str()).unwrap_or("");
                    if source.is_empty() {
                        eprintln!("Missing plugin source. Usage: anvil plugin add <source>");
                        std::process::exit(1);
                    }
                    if let Err(e) = crate::plugins::commands::plugin_add(source) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "remove" | "rm" => {
                    let name = positional_args.get(1).map(|s| s.as_str()).unwrap_or("");
                    if name.is_empty() {
                        eprintln!("Missing plugin name. Usage: anvil plugin remove <name>");
                        std::process::exit(1);
                    }
                    if let Err(e) = crate::plugins::commands::plugin_remove(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "search" => {
                    let query = positional_args.get(1).map_or("", |s| s.as_str());
                    crate::plugins::commands::plugin_search(query);
                    0
                }
                "install" => {
                    let name = positional_args.get(1).map(|s| s.as_str()).unwrap_or("");
                    if name.is_empty() {
                        eprintln!("Missing plugin name. Usage: anvil plugin install <name>");
                        std::process::exit(1);
                    }
                    if let Err(e) = crate::plugins::commands::plugin_install(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "enable" => {
                    let name = positional_args.get(1).map(|s| s.as_str()).unwrap_or("");
                    if name.is_empty() {
                        eprintln!("Missing plugin name. Usage: anvil plugin enable <name>");
                        std::process::exit(1);
                    }
                    if let Err(e) = crate::plugins::commands::plugin_enable(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "disable" => {
                    let name = positional_args.get(1).map(|s| s.as_str()).unwrap_or("");
                    if name.is_empty() {
                        eprintln!("Missing plugin name. Usage: anvil plugin disable <name>");
                        std::process::exit(1);
                    }
                    if let Err(e) = crate::plugins::commands::plugin_disable(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "update" => {
                    // Optional: `anvil plugin update <name>` updates just
                    // that plugin. With no name, updates every installed
                    // plugin that has a recorded install source.
                    let name = positional_args.get(1).map(|s| s.as_str());
                    if let Err(e) = crate::plugins::commands::plugin_update(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                _ => {
                    eprintln!("Unknown plugin action: {}", action);
                    eprintln!("Valid actions: list, add, install, remove, search, enable, disable, update");
                    1
                }
            }
        }

        // Direct plugin passthrough: anvil <plugin-name> [args]
        // This must be last since any unknown command could be a plugin
        _ => {
            if let Some(name) = &positional {
                if let Err(e) = plugin_manager.run_plugin(name, positional_args.clone()) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            } else {
                // Build CLI to trigger help display via clap
                build_cli().print_help().unwrap();
                println!();
                0
            }
        }
    };

    std::process::exit(exit_code);
}
