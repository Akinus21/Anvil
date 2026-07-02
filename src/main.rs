use clap::Parser;
use std::path::PathBuf;

mod commands;
mod modules;
mod plugins;
mod registry;

use commands::{add, build_command, completions, edit, edit_aliases, list, rm, update, doctor, run, completion, repos, autoupdate, upgrade, help_cmd};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(clap::Subcommand, Debug)]
enum PluginSubcommand {
    List,
    Add { source: String },
    Remove { name: String },
    Enable { name: String },
    Disable { name: String },
    Run { name: String },
    Search { query: String },
}

#[derive(Parser, Debug)]
#[command(name = "anvil", about = "Modular CLI tool runner", version = VERSION)]
struct Args {
    #[arg(short, long, help = "Print debug info")]
    debug: bool,
    #[command(subcommand)]
    subcommand: Option<Subcommand>,
}

#[derive(clap::Subcommand, Debug)]
enum Subcommand {
    Add {
        #[arg(hide = true)]
        command: Option<String>,
        #[arg(hide = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Edit {
        #[arg(hide = true)]
        command: Option<String>,
        #[arg(hide = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    EditAliases,
    Completions {
        #[arg(hide = true)]
        command: Option<String>,
        #[arg(hide = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Completion {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    BuildCommand,
    #[command(hide = true)]
    _Compdata,
    Rm { name: String },
    Update,
    List,
    Doctor {
        #[arg(long)]
        no_fix: bool,
        #[arg(long)]
        dry_run: bool,
    },
    Help {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Plugin {
        #[command(flatten)]
        subcommand: PluginSubcommand,
    },
    Autoupdate {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Upgrade {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Repos {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    AddRepo {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    ListRepos,
    SearchMods {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    InstallMods {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    AddMod {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    UpdateMod {
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
    Run {
        module_name: String,
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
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

    if args.debug {
        eprintln!("Config dir: {:?}", config_dir);
        eprintln!("Modules dir: {:?}", modules_dir);
        eprintln!("Registry: {:?}", registry_path);
        eprintln!("Log file: {:?}", get_log_path());
    }

    let exit_code = match args.subcommand {
        Some(Subcommand::Add { command, args }) => {
            add::execute(&config_dir, &modules_dir, &registry_path, &args)
        }
        Some(Subcommand::Edit { command, args }) => {
            edit::execute(&modules_dir, &registry_path, args.first().cloned())
        }
        Some(Subcommand::EditAliases) => edit_aliases::execute(&config_dir),
        Some(Subcommand::Completions { command, args }) => {
            let shell = args.first().map(|s| s.as_str()).unwrap_or("bash");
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
        Some(Subcommand::_Compdata) => {
            // Internal command for completion scripts
            println!("{}", completions::execute_compdata(&modules_dir, &registry_path));
            0
        }
        Some(Subcommand::Completion { args }) => completion::execute(&config_dir, args),
        Some(Subcommand::AddRepo { args }) | Some(Subcommand::Repos { args }) => {
            repos::execute(&config_dir, std::iter::once("add-repo".to_string()).chain(args).collect())
        }
        Some(Subcommand::ListRepos) => {
            repos::execute(&config_dir, vec!["list-repos".to_string()])
        }
        Some(Subcommand::SearchMods { args }) => {
            repos::execute(&config_dir, std::iter::once("search-mods".to_string()).chain(args).collect())
        }
        Some(Subcommand::InstallMods { args }) => {
            repos::execute(&config_dir, std::iter::once("install-mods".to_string()).chain(args).collect())
        }
        Some(Subcommand::AddMod { args }) => {
            repos::execute(&config_dir, std::iter::once("add-mod".to_string()).chain(args).collect())
        }
        Some(Subcommand::UpdateMod { args }) => {
            repos::execute(&config_dir, std::iter::once("update-mod".to_string()).chain(args).collect())
        }
        Some(Subcommand::Autoupdate { args }) => autoupdate::execute(&config_dir, args),
        Some(Subcommand::Upgrade { args }) => upgrade::execute(&config_dir, args),
        Some(Subcommand::BuildCommand) => build_command::execute(&modules_dir, &registry_path),
        Some(Subcommand::Rm { name }) => rm::execute(&modules_dir, &registry_path, Some(name)),
        Some(Subcommand::Update) => update::execute(&modules_dir, &registry_path),
        Some(Subcommand::List) => list::execute(&modules_dir),
        Some(Subcommand::Doctor { no_fix, dry_run }) => {
            doctor::execute(&config_dir, &modules_dir, no_fix || dry_run)
        }
        Some(Subcommand::Help { args }) => help_cmd::execute(&modules_dir, &registry_path, &args),
        Some(Subcommand::Plugin { subcommand }) => match subcommand {
            PluginSubcommand::List => {
                crate::plugins::commands::plugin_list();
                0
            }
            PluginSubcommand::Add { source } => {
                if let Err(e) = crate::plugins::commands::plugin_add(&source) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            }
            PluginSubcommand::Remove { name } => {
                if let Err(e) = crate::plugins::commands::plugin_remove(&name) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            }
            PluginSubcommand::Enable { name } => {
                if let Err(e) = crate::plugins::commands::plugin_enable(&name) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            }
            PluginSubcommand::Disable { name } => {
                if let Err(e) = crate::plugins::commands::plugin_disable(&name) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            }
            PluginSubcommand::Run { name } => {
                if let Err(e) = crate::plugins::commands::plugin_run(&name) {
                    eprintln!("Error: {}", e);
                    1
                } else {
                    0
                }
            }
            PluginSubcommand::Search { query } => {
                crate::plugins::commands::plugin_search(&query);
                0
            }
        },
        Some(Subcommand::Run { module_name, args }) => {
            run::execute(&modules_dir, &registry_path, &module_name, &args)
        }
        None => {
            println!("Anvil - Modular CLI tool runner\n");
            println!("Commands:");
            println!("  add      Add a script as a module");
            println!("  edit     Edit a module's manifest");
            println!("  list     List installed modules");
            println!("  rm       Remove a module");
            println!("  update   Rebuild the registry");
            println!("  doctor   Diagnose and auto-fix issues\n");
            println!("  plugin   Manage plugins (list, add, remove, enable, disable, run, search)\n");
            println!("Run 'anvil <module> [args]' to execute a module.");
            0
        }
    };

    std::process::exit(exit_code);
}