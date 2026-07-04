/// Execute the completions command - generates shell completion scripts
pub fn execute(shell: &str) -> Result<String, String> {
    match shell {
        "bash" => Ok(generate_bash_completion()),
        "zsh" => Ok(generate_zsh_completion()),
        "fish" => Ok(generate_fish_completion()),
        "powershell" => Ok(generate_powershell_completion()),
        "elvish" => Ok(generate_elvish_completion()),
        _ => Err(format!(
            "Unsupported shell: {}. Supported: bash, zsh, fish, powershell, elvish",
            shell
        )),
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
    let commands_list = [
        "add-repo", "list-repos", "search-mods", "autoupdate", "upgrade", "plugin",
    ];
    let commands = commands_list
        .iter()
        .map(|s| format!("'{}'", s))
        .collect::<Vec<_>>()
        .join(" ");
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
            _describe 'upgrade target' upgrade_opts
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
    let script = r#"# anvil fish completion

# Command completions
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
"#;
    script.to_string()
}

fn generate_powershell_completion() -> String {
    let script = r#"# anvil powershell completion

$validCommands = @('add-repo', 'list-repos', 'search-mods', 'autoupdate', 'upgrade', 'plugin')

Register-ArgumentCompleter -CommandName anvil -ParameterName Command -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $wordToComplete | ForEach-Object { $_ } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}
"#;
    script.to_string()
}

fn generate_elvish_completion() -> String {
    let script = r#"# anvil elvish completion

use runtime

set:& anvil-commands = [
    add-repo list-repos search-mods autoupdate upgrade plugin
]

fn get-anvil-commands {
    echo $anvil-commands
}

set:& comp-posthooks = [
]
"#;
    script.to_string()
}
