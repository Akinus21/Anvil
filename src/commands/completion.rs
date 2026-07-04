use std::path::Path;
use std::fs;

pub fn execute(config_dir: &Path, args: Vec<String>) -> i32 {
    let shell = args.first().map(|s| s.as_str()).unwrap_or("bash");
    let install = args.iter().any(|a| a == "--install");

    match shell {
        "bash" => {
            let script = generate_bash_completion();
            if install {
                install_completion(config_dir, "bash", &script)
            } else {
                println!("{}", script);
                0
            }
        }
        "zsh" => {
            let script = generate_zsh_completion();
            if install {
                install_completion(config_dir, "zsh", &script)
            } else {
                println!("{}", script);
                0
            }
        }
        "fish" => {
            let script = generate_fish_completion();
            if install {
                install_completion(config_dir, "fish", &script)
            } else {
                println!("{}", script);
                0
            }
        }
        _ => {
            println!("Supported shells: bash, zsh, fish");
            println!("Usage: anvil completion <shell> [--install]");
            1
        }
    }
}

fn generate_bash_completion() -> String {
    let commands = "add-repo list-repos search-mods autoupdate upgrade plugin";
    format!(r#"# anvil bash completion

_anvil() {{
    local cur prev opts
    COMPREPLY=()
    cur="{{{{COMP_WORDS[COMP_CWORD]}}}}"
    prev="{{{{COMP_WORDS[COMP_CWORD-1]}}}}"
    opts="{commands}"

    case "${{prev}}" in
        upgrade)
            COMPREPLY=($(compgen -W "plugins anvil" -- "${{cur}}"))
            ;;
        plugin)
            COMPREPLY=($(compgen -W "list add remove search" -- "${{cur}}"))
            ;;
        *)
            COMPREPLY=($(compgen -W "${{opts}}" -- "${{cur}}"))
            ;;
    esac
}}
complete -F _anvil anvil
"#)
}

fn generate_zsh_completion() -> String {
    let commands_list = ["add-repo", "list-repos", "search-mods", "autoupdate", "upgrade", "plugin"];
    let commands = commands_list.iter().map(|s| format!("'{}'", s)).collect::<Vec<_>>().join(" ");
    let upgrade_targets = "'plugins' 'anvil'";
    format!(r#"# anvil zsh completion

_anvil() {{
    local -a commands upgrade_opts
    commands=({commands})
    upgrade_opts=({upgrade_targets})

    if (( CURRENT == 2 )); then
        _describe 'command' commands
        return
    fi

    case "${{words[2]}}" in
        upgrade)
            _describe 'target' upgrade_opts
            ;;
        plugin)
            _describe 'plugin action' 'list' 'add' 'remove' 'search'
            ;;
    esac
}}

_anvil "$@"
"#)
}

fn generate_fish_completion() -> String {
    r#"# anvil fish completion

complete -c anvil -f -a 'add-repo' -d 'Add a repo'
complete -c anvil -f -a 'list-repos' -d 'List repos'
complete -c anvil -f -a 'search-mods' -d 'Search modules'
complete -c anvil -f -a 'autoupdate' -d 'Manage autoupdate'
complete -c anvil -f -a 'upgrade' -d 'Upgrade plugins/anvil'
complete -c anvil -f -a 'plugin' -d 'Plugin management'

# Upgrade target completions
complete -c anvil -n '__fish_seen_subcommand_from upgrade' -a 'plugins' -d 'Upgrade plugins'
complete -c anvil -n '__fish_seen_subcommand_from upgrade' -a 'anvil' -d 'Upgrade anvil'

# Plugin action completions
complete -c anvil -n '__fish_seen_subcommand_from plugin' -a 'list' -d 'List plugins'
complete -c anvil -n '__fish_seen_subcommand_from plugin' -a 'add' -d 'Add plugin'
complete -c anvil -n '__fish_seen_subcommand_from plugin' -a 'remove' -d 'Remove plugin'
complete -c anvil -n '__fish_seen_subcommand_from plugin' -a 'search' -d 'Search plugins'
"#.to_string()
}

fn install_completion(config_dir: &Path, shell: &str, script: &str) -> i32 {
    let completions_dir = config_dir.join("completions");
    if let Err(e) = fs::create_dir_all(&completions_dir) {
        println!("Error creating completions directory: {}", e);
        return 1;
    }

    let file_path = match shell {
        "bash" => completions_dir.join("anvil"),
        "zsh" => completions_dir.join("_anvil"),
        "fish" => completions_dir.join("anvil.fish"),
        _ => return 1,
    };

    if let Err(e) = fs::write(&file_path, script) {
        println!("Error writing completion file: {}", e);
        return 1;
    }

    let home = dirs::home_dir().unwrap_or_default();
    match shell {
        "bash" => {
            let rc_file = home.join(".bashrc");
            let completion_line = "source \"$ANVIL_HOME/completions/anvil\"\n";
            add_to_shell_config(&rc_file, "[ -f ~/.anvil/completions/anvil ] && source ~/.anvil/completions/anvil", completion_line);
        }
        "zsh" => {
            let rc_file = home.join(".zshrc");
            let completion_line = "fpath+=\"$ANVIL_HOME/completions\"\n";
            add_to_shell_config(&rc_file, "[ -f ~/.anvil/completions/_anvil ] && fpath+=~/.anvil/completions", &completion_line);
        }
        "fish" => {
            let config_dir_fish = home.join(".config/fish");
            if let Err(e) = fs::create_dir_all(&config_dir_fish) {
                println!("Error creating fish config directory: {}", e);
                return 1;
            }
            let completion_link = config_dir_fish.join("completions/anvil.fish");
            if let Some(parent) = completion_link.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::remove_file(&completion_link);
            if let Err(e) = std::os::unix::fs::symlink(&file_path, &completion_link) {
                println!("Note: Could not create symlink: {}", e);
            }
        }
        _ => return 1,
    }

    println!("Installed {} completion to {}", shell, file_path.display());
    0
}

fn add_to_shell_config(rc_file: &Path, check_pattern: &str, completion_line: &str) {
    if let Ok(content) = fs::read_to_string(rc_file) {
        if !content.contains(check_pattern) {
            let new_content = content.trim_end().to_string() + "\n" + completion_line;
            if let Err(e) = fs::write(rc_file, new_content) {
                println!("Error updating shell config: {}", e);
            }
        }
    }
}
