use clap::Parser;
use std::path::PathBuf;

mod commands;
mod modules;
mod plugins;
mod registry;

use commands::{build_command, doctor, update, run, list};
use plugins::PluginManager;

const VERSION: &str = env!("CARGO_PKG_VERSION");



#[derive(Parser, Debug)]
#[command(name = "anvil", about = "Modular CLI tool runner", version = VERSION)]
struct Args {
    #[arg(short, long, help = "Print debug info")]
    debug: bool,

    // Flag-style built-in commands
    #[arg(long, help = "Update the module registry")]
    update: bool,
    #[arg(long, help = "Diagnose and fix issues")]
    doctor: bool,
    #[arg(long, help = "Build a new command interactively")]
    build_command: bool,

    // Plugin management via --plugin flag
    #[arg(long, help = "Plugin management (list, add, remove, search)")]
    plugin: Option<String>,

    #[arg(long, help = "Run a module by name")]
    run_module: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    run_args: Vec<String>,

    // Direct plugin passthrough: positional args for plugin execution
    // This allows `anvil <plugin-name> [args]`
    #[arg(last = true)]
    plugin_name: Option<String>,
    #[arg(last = true, allow_hyphen_values = true)]
    plugin_args: Vec<String>,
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

fn print_help() {
    println!("Anvil - Modular CLI tool runner");
    println!();
    println!("Usage:");
    println!("  anvil <plugin-name> [args]    Run a plugin directly");
    println!("  anvil --plugin <action>        Plugin management (list, add, remove, search)");
    println!("  anvil run <module> [args]      Run a module");
    println!("  anvil --update                 Update the module registry");
    println!("  anvil --doctor                 Diagnose and fix issues");
    println!("  anvil --build-command          Build a new command interactively");
    println!();
    println!("Plugin management actions:");
    println!("  anvil --plugin list            List installed plugins");
    println!("  anvil --plugin add <source>    Add a plugin from registry or URL");
    println!("  anvil --plugin remove <name>   Remove a plugin by name");
    println!("  anvil --plugin search <query>  Search for plugins");
    println!();

    // Display help from registered plugins
    let plugin_help = PluginManager::get_plugin_help();
    if !plugin_help.is_empty() {
        println!("Plugin help:");
        for (name, help_text) in &plugin_help {
            println!("  {}: {}", name, help_text);
        }
        println!();
    }

    println!("For more information, run: anvil --help");
}

fn main() {
    let args = Args::parse();
    let config_dir = get_config_dir();
    let modules_dir = get_modules_dir();
    let registry_path = get_registry_path();

    // Initialize PluginManager early to auto-discover plugins before anything else.
    // This ensures any .rhai files dropped in the plugins folder are immediately available.
    let plugin_manager = PluginManager::new();

    if args.debug {
        eprintln!("Config dir: {:?}", config_dir);
        eprintln!("Modules dir: {:?}", modules_dir);
        eprintln!("Registry: {:?}", registry_path);
        eprintln!("Log file: {:?}", get_log_path());
        eprintln!("Plugins dir: {:?}", plugin_manager.plugins_dir());
    }

    let exit_code = match () {
        // Debug flag - already handled above
        _ if args.debug => 0,

        // Built-in commands
        _ if args.update => update::execute(&modules_dir, &registry_path),
        _ if args.doctor => doctor::execute(&config_dir, &modules_dir, false),
        _ if args.build_command => build_command::execute(&modules_dir, &registry_path),

        // Plugin management via --plugin flag
        _ if let Some(action) = &args.plugin => {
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
                    let source = match args.plugin_args.first() {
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
                    let name = match args.plugin_args.first() {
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
                    let query = args.plugin_args.first().map_or("", |s| s.as_str());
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
        _ if let Some(name) = &args.plugin_name => {
            if let Err(e) = plugin_manager.run_plugin(name, args.plugin_args.clone()) {
                eprintln!("Error: {}", e);
                1
            } else {
                0
            }
        }

        // Run module
        _ if let Some(name) = &args.run_module => {
            run::execute(&modules_dir, &registry_path, name, args.run_args.to_vec())
        }

        // None (no args) - show basic help
        _ => {
            print_help();
            0
        }
    };

    std::process::exit(exit_code);
}
