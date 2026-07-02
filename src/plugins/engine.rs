//! Rhai script engine setup and API registration.

use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;

use rhai::{Array, Dynamic, Engine};

/// Sandbox root directory for plugin file operations.
static SANDBOX_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Module information accessible from Rhai scripts.
#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub name: String,
    pub alias: Option<String>,
    pub executable: Option<String>,
    pub flags: Vec<String>,
}

/// Initializes the sandbox root directory.
fn get_sandbox_root() -> &'static PathBuf {
    SANDBOX_ROOT.get_or_init(|| dirs::config_dir()
        .map(|p| p.join("anvil").join("plugins"))
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()))
            .join(".anvil").join("plugins")))
}

/// API function: prints a message prefixed with [plugin]
fn print(msg: &str) {
    println!("[plugin] {}", msg);
}

/// API function: logs a message at the given level
fn log(level: &str, msg: &str) {
    eprintln!("[plugin:{}] {}", level, msg);
}

/// API function: reads a file from within the sandbox
fn read_file(path: &str) -> Result<String, String> {
    let full_path = get_sandbox_root().join(path);
    // SECURITY: Ensure full_path is within SANDBOX_ROOT
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", path));
    }
    std::fs::read_to_string(&full_path)
        .map_err(|e| format!("Failed to read {}: {}", path, e))
}

/// API function: writes content to a file within the sandbox
fn write_file(path: &str, content: &str) -> Result<bool, String> {
    let full_path = get_sandbox_root().join(path);
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", path));
    }
    // Ensure parent directory exists
    if let Some(parent) = full_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory: {}", e))?;
    }
    std::fs::write(&full_path, content)
        .map(|_| true)
        .map_err(|e| format!("Failed to write {}: {}", path, e))
}

/// API function: checks if a file exists within the sandbox
fn file_exists(path: &str) -> bool {
    let full_path = get_sandbox_root().join(path);
    full_path.exists()
}

/// API function: lists files in a directory within the sandbox
fn list_files(dir: &str) -> Result<Vec<String>, String> {
    let full_path = get_sandbox_root().join(dir);
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", dir));
    }
    let mut entries = Vec::new();
    let dir_entries = std::fs::read_dir(&full_path)
        .map_err(|e| format!("Failed to read directory {}: {}", dir, e))?;
    for entry in dir_entries {
        if let Ok(entry) = entry {
            if let Some(name) = entry.path().file_name().and_then(|n| n.to_str()) {
                entries.push(name.to_string());
            }
        }
    }
    Ok(entries)
}

/// API function: retrieves a configuration value
fn get_config(key: &str) -> Result<String, String> {
    // Bridge to anvil's config system — for now return Err("not implemented")
    Err(format!("get_config('{}') not yet implemented", key))
}

/// API function: stores a configuration value
fn set_config(key: &str, value: &str) -> Result<bool, String> {
    Err(format!("set_config('{}', '{}') not yet implemented", key, value))
}

/// API function: executes a shell command
fn run_command(cmd: &str, _args: Array<String>) -> Result<bool, String> {
    Err("run_command not yet implemented — use exec_module instead".to_string())
}

/// API function: executes another plugin by name
fn exec_module(module_name: &str, flag: &str) -> Result<bool, String> {
    Err(format!("exec_module('{}', '{}') not yet implemented", module_name, flag))
}

/// Helper to extract a value from an XML tag.
fn extract_xml_tag(content: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);

    if let Some(start) = content.find(&open) {
        let after_open = &content[start + open.len()..];
        if let Some(end) = after_open.find(&close) {
            return Some(after_open[..end].to_string());
        }
    }
    None
}

/// API function: lists all available module names.
fn list_modules() -> Vec<String> {
    let modules_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.anvil"))
        .join("anvil")
        .join("modules");

    let mut modules = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&modules_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if let Some(name) = entry.path().file_name().and_then(|n| n.to_str()) {
                    modules.push(name.to_string());
                }
            }
        }
    }
    modules.sort();
    modules
}

/// API function: retrieves information about a specific module.
fn get_module(name: &str) -> Result<ModuleInfo, String> {
    let modules_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.anvil"))
        .join("anvil")
        .join("modules")
        .join(name);

    let manifest_path = modules_dir.join("manifest.xml");

    if !manifest_path.exists() {
        return Err(format!("Module '{}' not found", name));
    }

    let content = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed to read manifest: {}", e))?;

    let module_name = extract_xml_tag(&content, "name").unwrap_or_else(|| name.to_string());
    let alias = extract_xml_tag(&content, "alias");
    let executable = extract_xml_tag(&content, "executable");

    let mut flags = Vec::new();
    let mut search = content.as_str();
    while let Some(start) = search.find("<flag>") {
        let after_start = &search[start + 6..];
        if let Some(end) = after_start.find("</flag>") {
            let flag = &after_start[..end];
            flags.push(flag.to_string());
            search = &after_start[end..];
        } else {
            break;
        }
    }

    Ok(ModuleInfo {
        name: module_name,
        alias,
        executable,
        flags,
    })
}

/// Wrapper around the Rhai script engine with Anvil-specific APIs.
pub struct ScriptEngine {
    engine: Engine,
}

impl ScriptEngine {
    /// Creates a new script engine with all Anvil APIs registered.
    pub fn new() -> Self {
        let mut engine = Engine::new();
        let mut script_engine = Self { engine };
        script_engine.register_api();
        script_engine
    }

    /// Registers all Anvil API functions into the engine.
    pub fn register_api(&mut self) {
        // Initialize sandbox root
        let _ = get_sandbox_root();

        // print(value) — outputs a value to stdout prefixed with [plugin]
        self.engine
            .register_fn("print", print);

        // log(level, message) — logs a message at the given level
        self.engine
            .register_fn("log", log);

        // read_file(path) — reads a file from within the sandbox
        self.engine
            .register_fn("read_file", read_file);

        // write_file(path, contents) — writes contents to a file within the sandbox
        self.engine
            .register_fn("write_file", write_file);

        // file_exists(path) — checks if a file exists within the sandbox
        self.engine
            .register_fn("file_exists", file_exists);

        // list_files(dir) — lists files in a directory within the sandbox
        self.engine
            .register_fn("list_files", list_files);

        // get_config(key) — retrieves a configuration value
        self.engine
            .register_fn("get_config", get_config);

        // set_config(key, value) — stores a configuration value
        self.engine
            .register_fn("set_config", set_config);

        // run_command(cmd, args) — executes a shell command
        self.engine
            .register_fn("run_command", run_command);

        // exec_module(module_name, flag) — runs another plugin by name
        self.engine
            .register_fn("exec_module", exec_module);

        // list_modules() — lists all available module names
        self.engine
            .register_fn("list_modules", list_modules);

        // get_module(name) — retrieves information about a specific module
        self.engine
            .register_fn("get_module", get_module);
    }

    /// Returns a reference to the underlying Rhai engine.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}

impl Default for ScriptEngine {
    fn default() -> Self {
        Self::new()
    }
}
