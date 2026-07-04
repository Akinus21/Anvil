/// Display general help for Anvil
pub fn show_general_help() {
    println!("Anvil - Modular CLI tool runner\n");
    println!("Commands:");
    println!("  anvil --doctor              Diagnose and auto-fix issues");
    println!("  anvil --build-command      Build a new command (deprecated)");
    println!("  anvil completion           Generate shell completions");
    println!("  anvil add-repo             Add a GitHub repo to track");
    println!("  anvil list-repos           List configured repos");
    println!("  anvil search-mods          Search modules in repos");
    println!("  anvil autoupdate           Manage automatic updates");
    println!("  anvil upgrade [plugins]    Upgrade plugins or anvil itself");
    println!("  anvil plugin <action>      Plugin management (list, add, remove, search)");
    println!("  anvil <plugin-name> [args...]  Run a plugin directly");
}

/// Execute the help command
pub fn execute(_args: &[String]) -> i32 {
    show_general_help();
    0
}
