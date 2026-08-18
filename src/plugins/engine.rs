//! Rhai script engine setup and API registration.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use rhai::{Array, Dynamic, Engine, EvalAltResult, Scope};

/// Sandbox root directory for plugin file operations.
static SANDBOX_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Global registry of plugin help texts.
static PLUGIN_HELP: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();

/// Returns the global plugin help registry.
fn get_plugin_help() -> &'static RwLock<HashMap<String, String>> {
    PLUGIN_HELP.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Returns all registered plugin help texts.
pub fn get_all_plugin_help() -> HashMap<String, String> {
    get_plugin_help().read().unwrap().clone()
}

/// Initializes the sandbox root directory.
fn get_sandbox_root() -> &'static PathBuf {
    SANDBOX_ROOT.get_or_init(|| dirs::config_dir()
        .map(|p| p.join("anvil").join("plugins"))
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()))
            .join(".anvil").join("plugins")))
}

/// API function: logs a message at the given level
fn log(level: &str, msg: &str) {
    eprintln!("[plugin:{}] {}", level, msg);
}

/// API function: reads a file from within the sandbox
fn read_file(path: &str) -> Result<String, Box<EvalAltResult>> {
    let full_path = get_sandbox_root().join(path);
    // SECURITY: Ensure full_path is within SANDBOX_ROOT
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", path).into());
    }
    std::fs::read_to_string(&full_path)
        .map_err(|e| format!("Failed to read {}: {}", path, e).into())
}

/// API function: writes content to a file within the sandbox
fn write_file(path: &str, content: &str) -> Result<bool, Box<EvalAltResult>> {
    let full_path = get_sandbox_root().join(path);
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", path).into());
    }
    // Ensure parent directory exists
    if let Some(parent) = full_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory: {}", e))?;
    }
    std::fs::write(&full_path, content)
        .map(|_| true)
        .map_err(|e| format!("Failed to write {}: {}", path, e).into())
}

/// API function: checks if a file exists within the sandbox
fn file_exists(path: &str) -> bool {
    let full_path = get_sandbox_root().join(path);
    full_path.exists()
}

/// API function: lists files in a directory within the sandbox
fn list_files(dir: &str) -> Result<Vec<String>, Box<EvalAltResult>> {
    let full_path = get_sandbox_root().join(dir);
    if !full_path.starts_with(get_sandbox_root()) {
        return Err(format!("Sandbox violation: {} is outside allowed directory", dir).into());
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
fn get_config(key: &str) -> Result<String, Box<EvalAltResult>> {
    // Bridge to anvil's config system — for now return Err("not implemented")
    Err(format!("get_config('{}') not yet implemented", key).into())
}

/// API function: stores a configuration value
fn set_config(key: &str, value: &str) -> Result<bool, Box<EvalAltResult>> {
    Err(format!("set_config('{}', '{}') not yet implemented", key, value).into())
}

/// API function: executes a shell command
fn run_command(_cmd: &str, _args: Array) -> Result<bool, Box<EvalAltResult>> {
    Err("run_command not yet implemented — use exec_module instead".into())
}

/// API function: executes another plugin by name
fn exec_module(module_name: &str, flag: &str) -> Result<bool, Box<EvalAltResult>> {
    Err(format!("exec_module('{}', '{}') not yet implemented", module_name, flag).into())
}

/// API function: registers help text for a plugin (name, help_text)
fn register_help_for(plugin_name: &str, help_text: &str) {
    let help_map = get_plugin_help();
    help_map.write().unwrap().insert(plugin_name.to_string(), help_text.to_string());
}

/// API function: executes a shell command string and returns stdout
///
/// Returns Result<String, Box<EvalAltResult>> — NOT Result<String, String>.
/// Rhai only auto-unwraps Ok/auto-throws Err for the former; a plain
/// Result<T, String> gets treated as an opaque, unusable custom type
/// (scripts see e.g. "Function not found: split (Result<String,String>, &str)"
/// instead of a plain string with .split() available).
fn shell(cmd: &str) -> Result<String, Box<EvalAltResult>> {
    let output = std::process::Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .output()
        .map_err(|e| format!("Failed to execute shell command: {}", e))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        // Include BOTH streams: scripts often echo their most useful
        // diagnostics to stdout (e.g. "explain what went wrong, then
        // exit 1"), not stderr. Reporting stderr alone can produce a
        // misleadingly empty "Command failed: " with the actual
        // explanation silently dropped.
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut msg = String::new();
        if !stdout.trim().is_empty() {
            msg.push_str(stdout.trim());
        }
        if !stderr.trim().is_empty() {
            if !msg.is_empty() {
                msg.push_str("\n");
            }
            msg.push_str(stderr.trim());
        }
        if msg.is_empty() {
            msg.push_str(&format!(
                "(no output; exit code {})",
                output.status.code().map(|c| c.to_string()).unwrap_or_else(|| "unknown".to_string())
            ));
        }
        Err(format!("Command failed: {}", msg).into())
    }
}

/// API function: reads a file at an absolute path, unsandboxed.
///
/// NOT the same as read_file()/write_file() above, which are
/// sandboxed to the config-dir-based plugin sandbox root — a
/// different location than where plugins actually live on disk.
/// This is meant for reading files that sit alongside a plugin's
/// own script, e.g. `plugin_dir + "/config.toml"`.
fn read_path(path: &str) -> Result<String, Box<EvalAltResult>> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {}", path, e).into())
}
pub struct ScriptEngine {
    engine: Engine,
}

impl ScriptEngine {
    /// Creates a new script engine with all Anvil APIs registered.
    pub fn new() -> Self {
        let engine = Engine::new();
        let mut script_engine = Self { engine };
        script_engine.register_api();
        script_engine
    }

    /// Registers all Anvil API functions into the engine.
    pub fn register_api(&mut self) {
        // Initialize sandbox root
        let _ = get_sandbox_root();

        // print(value) — Rhai already has a BUILT-IN print() function
        // routed through on_print(). Registering our own "print" via
        // register_fn() on top of it causes ambiguous overload
        // resolution and produces confusing phantom errors on
        // unrelated later statements. Customize the built-in instead.
        self.engine
            .on_print(|msg| println!("[plugin] {}", msg));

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

        // register_help(name, help_text) — registers help text for a plugin
        self.engine
            .register_fn("register_help", register_help_for);

        // shell(cmd) — executes a shell command string and returns stdout
        self.engine
            .register_fn("shell", shell);

        // read_path(path) — reads a file at an absolute path, unsandboxed
        // (for reading files alongside a plugin, e.g. its config.toml)
        self.engine
            .register_fn("read_path", read_path);
    }

    /// Returns a reference to the underlying Rhai engine.
    pub fn engine(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// Runs a script with the given arguments available as `args`, and
    /// the plugin's own directory available as `plugin_dir` (so a
    /// script can find files that sit next to it, e.g. config.toml).
    pub fn run_with_args(&mut self, script: &str, args: Vec<String>, plugin_dir: &str) -> Result<Dynamic, String> {
        let mut scope = Scope::new();
        let args_array: Vec<Dynamic> = args.into_iter().map(Dynamic::from).collect();
        scope.push("args", args_array);
        scope.push("plugin_dir", plugin_dir.to_string());
        self.engine.eval_with_scope::<Dynamic>(&mut scope, script)
            .map_err(|e| e.to_string())
    }
}

impl Default for ScriptEngine {
    fn default() -> Self {
        Self::new()
    }
}
