use clap::Parser;
use std::path::PathBuf;

mod commands;
mod modules;
mod plugins;
mod registry;

use commands::{build_command, list, update, doctor, run, plugin};
use plugins::PluginManager;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(clap::Subcommand, Debug)]
enum RunSubcommand {
    Module {
        name: String,
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Parser, Debug)]
#[command(name = "anvil", about = "Modular CLI tool runner", version = VERSION)]
struct Args {
    #[arg(short, long, help = "Print debug info")]
    debug: bool,

    // Flag-style built-in commands
    #[arg(long, help = "List installed modules")]
    list: bool,
    #[arg(long, help = "List installed plugins")]
    plugins: bool,
    #[arg(long, help = "Add a plugin from source")]
    add_plugin: Option<String>,
    #[arg(long, help = "Remove a plugin by name")]
    rm_plugin: Option<String>,
    #[arg(long, help = "Update the module registry")]
    update: bool,
    #[arg(long, help = "Diagnose and fix issues")]
    doctor: bool,
    #[arg(long, help = "Build a new command interactively")]
    build_command: bool,

    // Plugin subcommand
    #[command(subcommand)]
    plugin: Option<PluginSubcommand>,

    // run subcommand for module execution
    #[command(subcommand)]
    run: Option<RunSubcommand>,

    // Plugin passthrough: positional args for plugin execution
    #[arg(last = true)]
    plugin_name: Option<String>,
    #[arg(last = true)]
    plugin_args: Vec<String>,
}

#[derive(clap::Subcommand, Debug)]
enum PluginSubcommand {
    /// Add a plugin from a registry or URL
    Add {
        #[arg(help = "Plugin source (e.g., registry:plugin-name or https://example.com/plugin.rhai)")]
        source: String,
    },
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

    // Helper closure for plugin passthrough
    let plugin_passthrough = |name: &str| {
        if let Err(e) = plugin_manager.run_plugin(name) {
            eprintln!("Error: {}", e);
            1
        } else {
            0
        }
    };

    let exit_code = match () {
        // Debug flag - already handled above
        _ if args.debug => 0,

        // Flag-style built-in commands
        _ if args.list => list::execute(&modules_dir),
        _ if args.plugins => {
            for p in plugin_manager.discover_plugins().iter() {
                let status = if p.enabled { "enabled" } else { "disabled" };
                println!("  - {} [{}] ({})", p.name, status, p.path.display());
            }
            0
        }
        _ if let Some(source) = &args.add_plugin => {
            if let Err(e) = crate::plugins::commands::plugin_add(source) {
                eprintln!("Error: {}", e);
                1
            } else {
                0
            }
        }
        _ if let Some(name) = &args.rm_plugin => {
            if let Err(e) = crate::plugins::commands::plugin_remove(name) {
                eprintln!("Error: {}", e);
                1
            } else {
                0
            }
        }
        _ if args.update => update::execute(&modules_dir, &registry_path),
        _ if args.doctor => doctor::execute(&config_dir, &modules_dir, false),
        _ if args.build_command => build_command::execute(&modules_dir, &registry_path),

        // Plugin subcommand
        _ if let Some(PluginSubcommand::Add { source }) = &args.plugin => {
            plugin::execute(&config_dir, vec!["add".to_string(), source.clone()])
        }

        // Plugin passthrough (must check before run subcommand)
        _ if let Some(name) = &args.plugin_name => {
            plugin_passthrough(name)
        }

        // Run subcommand for module execution
        _ if let Some(RunSubcommand::Module { name, args }) = &args.run => {
            run::execute(&modules_dir, &registry_path, name, args.to_vec())
        }

        // None (no args) - show basic help
        _ => {
            println!("Anvil - Modular CLI tool runner");
            0
        }
    };

    std::process::exit(exit_code);
}
