use clap::Parser;
use std::path::PathBuf;

mod commands;
mod modules;
mod plugins;
mod registry;

use commands::{add, build_command, completions, edit, edit_aliases, list, rm, update, doctor, run, completion, repos, autoupdate, upgrade, help_cmd};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser, Debug)]
#[command(name = "anvil", about = "Modular CLI tool runner", version = VERSION)]
struct Args {
    #[arg(short, long, help = "Print debug info")]
    debug: bool,
    #[arg(hide = true)]
    command: Option<String>,
    #[arg(hide = true, allow_hyphen_values = true)]
    args: Vec<String>,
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

    if args.debug {
        eprintln!("Config dir: {:?}", config_dir);
        eprintln!("Modules dir: {:?}", modules_dir);
        eprintln!("Registry: {:?}", registry_path);
        eprintln!("Log file: {:?}", get_log_path());
    }

    let exit_code = match args.command.as_deref() {
        Some("add") => add::execute(&config_dir, &modules_dir, &registry_path, &args.args),
        Some("edit") => edit::execute(&modules_dir, &registry_path, args.args.first().cloned()),
        Some("edit-aliases") | Some("edit_aliases") => edit_aliases::execute(&config_dir),
        Some("completions") => {
            let shell = args.args.first().map(|s| s.as_str()).unwrap_or("bash");
            match completions::execute(shell) {
                Ok(script) => {
                    println!("{}", script);
                    0
                }
                Err(e) => {
                    eprintln!("{}", e);
                    1
                }
            }
        }
        Some("_compdata") => {
            // Internal command for completion scripts
            println!("{}", completions::execute_compdata(&modules_dir, &registry_path));
            0
        }
        Some("completion") => completion::execute(&config_dir, args.args.clone()),
        Some("add-repo") => repos::execute(&config_dir, vec!["add-repo".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("list-repos") => repos::execute(&config_dir, vec!["list-repos".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("search-mods") => repos::execute(&config_dir, vec!["search-mods".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("install-mods") => repos::execute(&config_dir, vec!["install-mods".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("add-mod") => repos::execute(&config_dir, vec!["add-mod".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("update-mod") => repos::execute(&config_dir, vec!["update-mod".to_string()].into_iter().chain(args.args.clone()).collect()),
        Some("autoupdate") => autoupdate::execute(&config_dir, args.args.clone()),
        Some("upgrade") | Some("self-upgrade") | Some("upgrade-anvil") | Some("selfupgrade") => upgrade::execute(&config_dir, args.args.clone()),
        Some("build-command") => build_command::execute(&modules_dir, &registry_path),
        Some("rm") => rm::execute(&modules_dir, &registry_path, args.args.first().cloned()),
        Some("update") => update::execute(&modules_dir, &registry_path),
        Some("list") => list::execute(&modules_dir),
        Some("doctor") => {
            let no_fix = args.args.iter().any(|a| a == "--no-fix" || a == "--dry-run");
            doctor::execute(&config_dir, &modules_dir, no_fix)
        }
        Some("help") => help_cmd::execute(&modules_dir, &registry_path, &args.args),
        Some("plugin") => {
            let subcommand = args.args.first().map(|s| s.as_str()).unwrap_or("list");
            match subcommand {
                "list" => {
                    crate::plugins::commands::plugin_list();
                    0
                }
                "add" => {
                    let source = args.args.get(1).ok_or("Missing plugin source").map_err(|e| {
                        eprintln!("Error: {}", e);
                        e
                    })?;
                    match crate::plugins::commands::plugin_add(source) {
                        Ok(_) => 0,
                        Err(e) => {
                            eprintln!("Error: {}", e);
                            1
                        }
                    }
                }
                "remove" => {
                    let name = args.args.get(1).ok_or("Missing plugin name").map_err(|e| {
                        eprintln!("Error: {}", e);
                        e
                    })?;
                    match crate::plugins::commands::plugin_remove(name) {
                        Ok(_) => 0,
                        Err(e) => {
                            eprintln!("Error: {}", e);
                            1
                        }
                    }
                }
                "enable" => {
                    let name = args.args.get(1).ok_or("Missing plugin name").map_err(|e| {
                        eprintln!("Error: {}", e);
                        e
                    })?;
                    match crate::plugins::commands::plugin_enable(name) {
                        Ok(_) => 0,
                        Err(e) => {
                            eprintln!("Error: {}", e);
                            1
                        }
                    }
                }
                "disable" => {
                    let name = args.args.get(1).ok_or("Missing plugin name").map_err(|e| {
                        eprintln!("Error: {}", e);
                        e
                    })?;
                    match crate::plugins::commands::plugin_disable(name) {
                        Ok(_) => 0,
                        Err(e) => {
                            eprintln!("Error: {}", e);
                            1
                        }
                    }
                }
                "run" => {
                    let name = args.args.get(1).ok_or("Missing plugin name").map_err(|e| {
                        eprintln!("Error: {}", e);
                        e
                    })?;
                    match crate::plugins::commands::plugin_run(name) {
                        Ok(_) => 0,
                        Err(e) => {
                            eprintln!("Error: {}", e);
                            1
                        }
                    }
                }
                "search" => {
                    let query = args.args.get(1).unwrap_or("");
                    crate::plugins::commands::plugin_search(query);
                    0
                }
                _ => {
                    eprintln!("Unknown plugin subcommand: {}", subcommand);
                    eprintln!("Usage: anvil plugin [list|add|remove|enable|disable|run|search]");
                    1
                }
            }
        }
        Some(module_name) => run::execute(&modules_dir, &registry_path, module_name, args.args),
        None => {
            println!("Anvil - Modular CLI tool runner\n");
            println!("Commands:");
            println!("  add      Add a script as a module");
            println!("  edit     Edit a module's manifest");
            println!("  list     List installed modules");
            println!("  rm       Remove a module");
            println!("  update   Rebuild the registry");
            println!("  doctor   Diagnose and auto-fix issues");
            println!("  plugin   Manage plugins (list, add, remove, enable, disable, run, search)\n");
            println!("Run 'anvil <module> [args]' to execute a module.");
            0
        }
    };

    std::process::exit(exit_code);
}