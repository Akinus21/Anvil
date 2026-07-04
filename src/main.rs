use clap::{Command, Arg};
use std::path::PathBuf;

mod commands;
mod modules;
mod plugins;
mod registry;

use commands::{build_command, doctor, update, run};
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
    anvil --plugin <action>       Plugin management (list, add, remove, search)
    anvil run <module> [args]     Run a module

OPTIONS:
    -d, --debug                   Print debug info
    --update                      Update the module registry
    --doctor                      Diagnose and fix issues
    --build-command               Build a new command interactively
    --plugin <action>             Plugin management (list, add, remove, search)
    --run-module <name>           Run a module by name
    --run-args <args>             Arguments passed to the module
    -h, --help                    Print help
    -v, --version                 Print version

PLUGIN MANAGEMENT:
    anvil --plugin list           List installed plugins
    anvil --plugin add <source>   Add a plugin from registry or URL
    anvil --plugin remove <name>  Remove a plugin by name
    anvil --plugin search <query> Search for plugins
{plugin_help_text}
EXAMPLES:
    anvil my-plugin arg1 arg2     Run a plugin with arguments
    anvil run mymodule -- arg1    Run a module with arguments
    anvil --plugin list           Show all installed plugins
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
                .help("Print debug info")
        )
        .arg(
            Arg::new("update")
                .long("update")
                .help("Update the module registry")
        )
        .arg(
            Arg::new("doctor")
                .long("doctor")
                .help("Diagnose and fix issues")
        )
        .arg(
            Arg::new("build-command")
                .long("build-command")
                .help("Build a new command interactively")
        )
        .arg(
            Arg::new("plugin")
                .long("plugin")
                .help("Plugin management (list, add, remove, search)")
                .value_name("action")
                .num_args(1)
        )
        .arg(
            Arg::new("run-module")
                .long("run-module")
                .help("Run a module by name")
                .value_name("name")
                .num_args(1)
        )
        .arg(
            Arg::new("run-args")
                .long("run-args")
                .help("Arguments passed to the module")
                .value_name("args")
                .num_args(..)
                .allow_hyphen_values(true)
        )
        .arg(
            Arg::new("plugin-name")
                .help("Plugin name")
                .last(true)
                .num_args(0..=1)
        )
        .arg(
            Arg::new("plugin-args")
                .help("Arguments for the plugin")
                .last(true)
                .num_args(..)
                .allow_hyphen_values(true)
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

fn get_modules_dir() -> PathBuf {
    get_config_dir().join("modules")
}

fn get_registry_path() -> PathBuf {
    get_config_dir().join("registry.json")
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
    let modules_dir = get_modules_dir();
    let registry_path = get_registry_path();

    // Initialize PluginManager early to auto-discover plugins before anything else.
    // This ensures any .rhai files dropped in the plugins folder are immediately available.
    let plugin_manager = PluginManager::new();

    let debug = matches.get_flag("debug");
    if debug {
        eprintln!("Config dir: {:?}", config_dir);
        eprintln!("Modules dir: {:?}", modules_dir);
        eprintln!("Registry: {:?}", registry_path);
        eprintln!("Log file: {:?}", get_log_path());
        eprintln!("Plugins dir: {:?}", plugin_manager.plugins_dir());
    }

    let update = matches.get_flag("update");
    let doctor = matches.get_flag("doctor");
    let build_command = matches.get_flag("build-command");
    let plugin = matches.get_one::<String>("plugin").cloned();
    let run_module = matches.get_one::<String>("run-module").cloned();
    let run_args = matches.get_many::<String>("run-args")
        .map(|v| v.map(|s| s.to_string()).collect())
        .unwrap_or_default();
    let plugin_name = matches.get_one::<String>("plugin-name").cloned();
    let plugin_args: Vec<_> = matches.get_many::<String>("plugin-args")
        .map(|v| v.map(|s| s.to_string()).collect())
        .unwrap_or_default();

    let exit_code = match () {
        // Debug flag - already handled above
        _ if debug => 0,

        // Built-in commands
        _ if update => update::execute(&modules_dir, &registry_path),
        _ if doctor => doctor::execute(&config_dir, &modules_dir, false),
        _ if build_command => build_command::execute(&modules_dir, &registry_path),

        // Plugin management via --plugin flag
        _ if let Some(action) = &plugin => {
            match action.as_str() {
                "list" => {
                    for p in plugin_manager.discover_plugins().iter() {
                        let status = if p.enabled { "enabled" } else { "disabled" };
                        println!("  - {} [{}] ({})", p.name, status, p.path.display());
                    }
                    0
                }
                "add" => {
                    // Add requires a source argument - expect it in plugin_args
                    let source = match plugin_args.first() {
                        Some(s) => s,
                        None => {
                            eprintln!("Missing plugin source. Usage: anvil --plugin add <source>");
                            std::process::exit(1);
                        }
                    };
                    if let Err(e) = crate::plugins::commands::plugin_add(source) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "remove" | "rm" => {
                    let name = match plugin_args.first() {
                        Some(n) => n,
                        None => {
                            eprintln!("Missing plugin name. Usage: anvil --plugin remove <name>");
                            std::process::exit(1);
                        }
                    };
                    if let Err(e) = crate::plugins::commands::plugin_remove(name) {
                        eprintln!("Error: {}", e);
                        1
                    } else {
                        0
                    }
                }
                "search" => {
                    let query = plugin_args.first().map_or("", |s| s.as_str());
                    crate::plugins::commands::plugin_search(query);
                    0
                }
                _ => {
                    eprintln!("Unknown plugin action: {}", action);
                    eprintln!("Valid actions: list, add, remove, search");
                    1
                }
            }
        }

        // Direct plugin passthrough: anvil <plugin-name> [args]
        // This MUST happen before the run subcommand check
        _ if let Some(name) = &plugin_name => {
            if let Err(e) = plugin_manager.run_plugin(name, plugin_args.clone()) {
                eprintln!("Error: {}", e);
                1
            } else {
                0
            }
        }

        // Run module
        _ if let Some(name) = &run_module => {
            run::execute(&modules_dir, &registry_path, name, run_args)
        }

        // None (no args) - show help
        _ => {
            // Build CLI to trigger help display via clap
            build_cli().print_help().unwrap();
            println!();
            0
        }
    };

    std::process::exit(exit_code);
}
