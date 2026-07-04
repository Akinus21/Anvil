use std::path::Path;

pub fn execute(_config_dir: &Path) -> i32 {
    println!("Anvil - Build Command Module\n");
    println!("Note: Module system has been deprecated. Use plugins instead.");
    println!("Run 'anvil plugin --help' for plugin commands.");
    println!("Or create a .rhai script in ~/.local/share/anvil/plugins/");
    1
}