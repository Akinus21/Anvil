//! Rhai script engine setup and API registration.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use rhai::{Array, Dynamic, Engine, EvalAltResult, Map, Scope};
use super::state;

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

/// Marker returned by register_completion to signal the engine should stop early.
pub const COMPLETION_MARKER: &str = "__COMPLETION_MARKER__";

/// API function: registers shell completion candidates for a plugin action.
/// Called by plugins during a --completions dry-run to advertise what
/// completions they support for a given action/position.
///
/// Returns a magic string that the engine recognises and short-circuits on,
/// so the plugin's real logic never runs during completion enumeration.
fn register_completion(plugin_name: &str, action: &str, candidates: Array) -> Result<String, Box<EvalAltResult>> {
    let mut candidates_vec: Vec<String> = Vec::new();
    for d in candidates {
        candidates_vec.push(d.into_string().unwrap());
    }
    state::register_completion(plugin_name, action, candidates_vec)?;
    Ok(COMPLETION_MARKER.to_string())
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

// ============================================================================
// Structured data: TOML / YAML parsing and serialization
// ============================================================================
//
// These convert into/out of Rhai's native Dynamic/Map/Array types so scripts
// can just index into the result like any other Rhai map — no bespoke
// wrapper type, no per-plugin hand-rolled line parsers.

/// Converts a toml::Value into a Rhai Dynamic.
fn toml_to_dynamic(value: toml::Value) -> Dynamic {
    match value {
        toml::Value::String(s) => Dynamic::from(s),
        toml::Value::Integer(i) => Dynamic::from(i),
        toml::Value::Float(f) => Dynamic::from(f),
        toml::Value::Boolean(b) => Dynamic::from(b),
        toml::Value::Datetime(dt) => Dynamic::from(dt.to_string()),
        toml::Value::Array(arr) => {
            let rhai_arr: Array = arr.into_iter().map(toml_to_dynamic).collect();
            Dynamic::from(rhai_arr)
        }
        toml::Value::Table(table) => {
            let mut map = Map::new();
            for (k, v) in table {
                map.insert(k.into(), toml_to_dynamic(v));
            }
            Dynamic::from(map)
        }
    }
}

/// Converts a Rhai Dynamic into a toml::Value (best-effort).
fn dynamic_to_toml(value: &Dynamic) -> Result<toml::Value, Box<EvalAltResult>> {
    if value.is::<i64>() {
        Ok(toml::Value::Integer(value.as_int().unwrap()))
    } else if value.is::<f64>() {
        Ok(toml::Value::Float(value.as_float().unwrap()))
    } else if value.is::<bool>() {
        Ok(toml::Value::Boolean(value.as_bool().unwrap()))
    } else if value.is::<String>() {
        Ok(toml::Value::String(value.clone().into_string().unwrap()))
    } else if value.is::<Array>() {
        let arr = value.clone().cast::<Array>();
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            out.push(dynamic_to_toml(&item)?);
        }
        Ok(toml::Value::Array(out))
    } else if value.is::<Map>() {
        let map = value.clone().cast::<Map>();
        let mut table = toml::map::Map::new();
        for (k, v) in map {
            table.insert(k.into(), dynamic_to_toml(&v)?);
        }
        Ok(toml::Value::Table(table))
    } else {
        Err(format!("Cannot convert Rhai type '{}' to TOML", value.type_name()).into())
    }
}

/// Converts a serde_yaml::Value into a Rhai Dynamic.
fn yaml_to_dynamic(value: serde_yaml::Value) -> Dynamic {
    match value {
        serde_yaml::Value::Null => Dynamic::UNIT,
        serde_yaml::Value::Bool(b) => Dynamic::from(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Dynamic::from(i)
            } else if let Some(f) = n.as_f64() {
                Dynamic::from(f)
            } else {
                Dynamic::from(n.to_string())
            }
        }
        serde_yaml::Value::String(s) => Dynamic::from(s),
        serde_yaml::Value::Sequence(seq) => {
            let rhai_arr: Array = seq.into_iter().map(yaml_to_dynamic).collect();
            Dynamic::from(rhai_arr)
        }
        serde_yaml::Value::Mapping(mapping) => {
            let mut map = Map::new();
            for (k, v) in mapping {
                let key = match k {
                    serde_yaml::Value::String(s) => s,
                    other => serde_yaml::to_string(&other).unwrap_or_default().trim().to_string(),
                };
                map.insert(key.into(), yaml_to_dynamic(v));
            }
            Dynamic::from(map)
        }
        serde_yaml::Value::Tagged(tagged) => yaml_to_dynamic(tagged.value),
    }
}

/// Converts a Rhai Dynamic into a serde_yaml::Value (best-effort).
fn dynamic_to_yaml(value: &Dynamic) -> Result<serde_yaml::Value, Box<EvalAltResult>> {
    if value.is::<i64>() {
        Ok(serde_yaml::Value::Number(value.as_int().unwrap().into()))
    } else if value.is::<f64>() {
        Ok(serde_yaml::Value::Number(
            serde_yaml::Number::from(value.as_float().unwrap()),
        ))
    } else if value.is::<bool>() {
        Ok(serde_yaml::Value::Bool(value.as_bool().unwrap()))
    } else if value.is::<String>() {
        Ok(serde_yaml::Value::String(value.clone().into_string().unwrap()))
    } else if value.is::<Array>() {
        let arr = value.clone().cast::<Array>();
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            out.push(dynamic_to_yaml(&item)?);
        }
        Ok(serde_yaml::Value::Sequence(out))
    } else if value.is::<Map>() {
        let map = value.clone().cast::<Map>();
        let mut mapping = serde_yaml::Mapping::new();
        for (k, v) in map {
            mapping.insert(serde_yaml::Value::String(k.into()), dynamic_to_yaml(&v)?);
        }
        Ok(serde_yaml::Value::Mapping(mapping))
    } else if value.is::<()>() {
        Ok(serde_yaml::Value::Null)
    } else {
        Err(format!("Cannot convert Rhai type '{}' to YAML", value.type_name()).into())
    }
}

/// API function: parses a TOML string into a Rhai map/array structure.
fn parse_toml(text: &str) -> Result<Dynamic, Box<EvalAltResult>> {
    let value: toml::Value = toml::from_str(text)
        .map_err(|e| format!("Failed to parse TOML: {}", e))?;
    Ok(toml_to_dynamic(value))
}

/// API function: serializes a Rhai map/array structure to a TOML string.
fn to_toml(value: Dynamic) -> Result<String, Box<EvalAltResult>> {
    let toml_value = dynamic_to_toml(&value)?;
    toml::to_string_pretty(&toml_value)
        .map_err(|e| format!("Failed to serialize TOML: {}", e).into())
}

/// API function: parses a YAML string into a Rhai map/array structure.
fn parse_yaml(text: &str) -> Result<Dynamic, Box<EvalAltResult>> {
    let value: serde_yaml::Value = serde_yaml::from_str(text)
        .map_err(|e| format!("Failed to parse YAML: {}", e))?;
    Ok(yaml_to_dynamic(value))
}

/// API function: serializes a Rhai map/array structure to a YAML string.
fn to_yaml(value: Dynamic) -> Result<String, Box<EvalAltResult>> {
    let yaml_value = dynamic_to_yaml(&value)?;
    serde_yaml::to_string(&yaml_value)
        .map_err(|e| format!("Failed to serialize YAML: {}", e).into())
}

/// API function: parses a JSON string into a Rhai map/array structure.
/// (Rhai has no built-in JSON parser without the `serde_json` feature wired
/// in explicitly, so this is exposed alongside TOML/YAML for consistency.)
fn parse_json(text: &str) -> Result<Dynamic, Box<EvalAltResult>> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("Failed to parse JSON: {}", e))?;
    Ok(json_to_dynamic(value))
}

/// API function: serializes a Rhai map/array structure to a JSON string.
fn to_json(value: Dynamic) -> Result<String, Box<EvalAltResult>> {
    let json_value = dynamic_to_json(&value)?;
    serde_json::to_string_pretty(&json_value)
        .map_err(|e| format!("Failed to serialize JSON: {}", e).into())
}

fn json_to_dynamic(value: serde_json::Value) -> Dynamic {
    match value {
        serde_json::Value::Null => Dynamic::UNIT,
        serde_json::Value::Bool(b) => Dynamic::from(b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Dynamic::from(i)
            } else if let Some(f) = n.as_f64() {
                Dynamic::from(f)
            } else {
                Dynamic::from(n.to_string())
            }
        }
        serde_json::Value::String(s) => Dynamic::from(s),
        serde_json::Value::Array(arr) => {
            let rhai_arr: Array = arr.into_iter().map(json_to_dynamic).collect();
            Dynamic::from(rhai_arr)
        }
        serde_json::Value::Object(obj) => {
            let mut map = Map::new();
            for (k, v) in obj {
                map.insert(k.into(), json_to_dynamic(v));
            }
            Dynamic::from(map)
        }
    }
}

fn dynamic_to_json(value: &Dynamic) -> Result<serde_json::Value, Box<EvalAltResult>> {
    if value.is::<i64>() {
        Ok(serde_json::Value::from(value.as_int().unwrap()))
    } else if value.is::<f64>() {
        Ok(serde_json::Value::from(value.as_float().unwrap()))
    } else if value.is::<bool>() {
        Ok(serde_json::Value::from(value.as_bool().unwrap()))
    } else if value.is::<String>() {
        Ok(serde_json::Value::from(value.clone().into_string().unwrap()))
    } else if value.is::<Array>() {
        let arr = value.clone().cast::<Array>();
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            out.push(dynamic_to_json(&item)?);
        }
        Ok(serde_json::Value::Array(out))
    } else if value.is::<Map>() {
        let map = value.clone().cast::<Map>();
        let mut obj = serde_json::Map::new();
        for (k, v) in map {
            obj.insert(k.into(), dynamic_to_json(&v)?);
        }
        Ok(serde_json::Value::Object(obj))
    } else if value.is::<()>() {
        Ok(serde_json::Value::Null)
    } else {
        Err(format!("Cannot convert Rhai type '{}' to JSON", value.type_name()).into())
    }
}

// ============================================================================
// "Anything bash can do" — broad host utility API
// ============================================================================

/// API function: executes a command and returns its exit code, without
/// failing the script on nonzero exit (unlike shell(), which errors).
/// Useful for scripts that want to branch on success/failure themselves,
/// e.g. `if shell_status("which foo") != 0 { ... }`.
fn shell_status(cmd: &str) -> Result<i64, Box<EvalAltResult>> {
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .status()
        .map_err(|e| format!("Failed to execute shell command: {}", e))?;
    Ok(status.code().unwrap_or(-1) as i64)
}

/// API function: runs a command with stdio inherited from Anvil itself, so
/// interactive/full-terminal programs (ssh, vim, less, an interactive
/// prompt) work normally instead of having their output captured.
/// Returns the exit code.
fn shell_interactive(cmd: &str) -> Result<i64, Box<EvalAltResult>> {
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .map_err(|e| format!("Failed to execute shell command: {}", e))?;
    Ok(status.code().unwrap_or(-1) as i64)
}

/// API function: returns an environment variable's value, or "" if unset.
fn env_get(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

/// API function: checks whether an environment variable is set.
fn env_has(key: &str) -> bool {
    std::env::var(key).is_ok()
}

/// API function: sets an environment variable for the current process
/// (and anything shell()/shell_interactive() subsequently spawns).
fn env_set(key: &str, value: &str) {
    std::env::set_var(key, value);
}

/// API function: returns all environment variables as a Rhai map.
fn env_vars() -> Map {
    let mut map = Map::new();
    for (k, v) in std::env::vars() {
        map.insert(k.into(), Dynamic::from(v));
    }
    map
}

/// API function: returns the current user's home directory, or "" if
/// it can't be determined.
fn home_dir() -> String {
    dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// API function: returns the current working directory.
fn cwd() -> Result<String, Box<EvalAltResult>> {
    std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| format!("Failed to get current directory: {}", e).into())
}

/// API function: joins path segments using the OS-correct separator.
fn path_join(base: &str, part: &str) -> String {
    PathBuf::from(base).join(part).to_string_lossy().to_string()
}

/// API function: finds a binary on PATH, like the `which` command.
/// Returns "" if not found.
fn which(bin: &str) -> String {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
    }
    String::new()
}

/// API function: checks if a path exists (file or directory), unsandboxed.
/// Distinct from file_exists(), which is sandbox-rooted.
fn path_exists(path: &str) -> bool {
    PathBuf::from(path).exists()
}

/// API function: checks if a path is a directory, unsandboxed.
fn is_dir(path: &str) -> bool {
    PathBuf::from(path).is_dir()
}

/// API function: checks if a path is a regular file, unsandboxed.
fn is_file(path: &str) -> bool {
    PathBuf::from(path).is_file()
}

/// API function: creates a directory (and any missing parents), unsandboxed.
fn mkdir(path: &str) -> Result<bool, Box<EvalAltResult>> {
    std::fs::create_dir_all(path)
        .map(|_| true)
        .map_err(|e| format!("Failed to create directory {}: {}", path, e).into())
}

/// API function: removes a file, unsandboxed.
fn remove_file(path: &str) -> Result<bool, Box<EvalAltResult>> {
    std::fs::remove_file(path)
        .map(|_| true)
        .map_err(|e| format!("Failed to remove file {}: {}", path, e).into())
}

/// API function: removes a directory and everything in it, unsandboxed.
fn remove_dir(path: &str) -> Result<bool, Box<EvalAltResult>> {
    std::fs::remove_dir_all(path)
        .map(|_| true)
        .map_err(|e| format!("Failed to remove directory {}: {}", path, e).into())
}

/// API function: copies a file, unsandboxed. Returns bytes copied.
fn copy_file(from: &str, to: &str) -> Result<i64, Box<EvalAltResult>> {
    std::fs::copy(from, to)
        .map(|n| n as i64)
        .map_err(|e| format!("Failed to copy {} to {}: {}", from, to, e).into())
}

/// API function: moves/renames a file or directory, unsandboxed.
fn move_path(from: &str, to: &str) -> Result<bool, Box<EvalAltResult>> {
    std::fs::rename(from, to)
        .map(|_| true)
        .map_err(|e| format!("Failed to move {} to {}: {}", from, to, e).into())
}

/// API function: lists entries in a directory, unsandboxed. Distinct from
/// list_files(), which is sandbox-rooted.
fn read_dir_path(path: &str) -> Result<Vec<String>, Box<EvalAltResult>> {
    let mut entries = Vec::new();
    let dir_entries = std::fs::read_dir(path)
        .map_err(|e| format!("Failed to read directory {}: {}", path, e))?;
    for entry in dir_entries {
        if let Ok(entry) = entry {
            if let Some(name) = entry.path().file_name().and_then(|n| n.to_str()) {
                entries.push(name.to_string());
            }
        }
    }
    Ok(entries)
}

/// API function: returns a file's size in bytes, unsandboxed.
fn file_size(path: &str) -> Result<i64, Box<EvalAltResult>> {
    std::fs::metadata(path)
        .map(|m| m.len() as i64)
        .map_err(|e| format!("Failed to stat {}: {}", path, e).into())
}

/// API function: returns a file's last-modified time as a Unix timestamp
/// (seconds since epoch), unsandboxed.
fn file_modified(path: &str) -> Result<i64, Box<EvalAltResult>> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Failed to stat {}: {}", path, e))?;
    let modified = meta.modified()
        .map_err(|e| format!("Failed to get mtime for {}: {}", path, e))?;
    let secs = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("Invalid mtime for {}: {}", path, e))?
        .as_secs();
    Ok(secs as i64)
}

/// API function: writes content to an absolute path, unsandboxed
/// (creating parent directories as needed). Pairs with read_path().
fn write_path(path: &str, content: &str) -> Result<bool, Box<EvalAltResult>> {
    let p = PathBuf::from(path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory: {}", e))?;
    }
    std::fs::write(&p, content)
        .map(|_| true)
        .map_err(|e| format!("Failed to write {}: {}", path, e).into())
}

/// API function: appends content to an absolute path, unsandboxed,
/// creating the file if it doesn't exist.
fn append_path(path: &str, content: &str) -> Result<bool, Box<EvalAltResult>> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("Failed to open {} for append: {}", path, e))?;
    file.write_all(content.as_bytes())
        .map(|_| true)
        .map_err(|e| format!("Failed to append to {}: {}", path, e).into())
}

/// API function: sleeps for the given number of milliseconds.
fn sleep_ms(ms: i64) {
    if ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    }
}

/// API function: returns the current Unix timestamp in seconds.
fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// API function: exits the process with the given exit code. Use sparingly —
/// this terminates Anvil itself, not just the current plugin invocation.
fn exit_process(code: i64) {
    std::process::exit(code as i32);
}

/// API function: returns a random UUID v4 string. Handy for tmp filenames,
/// correlation IDs, etc.
fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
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

        // register_completion(plugin, action, candidates) — registers shell completion candidates
        self.engine
            .register_fn("register_completion", register_completion);

        // shell(cmd) — executes a shell command string and returns stdout
        self.engine
            .register_fn("shell", shell);

        // read_path(path) — reads a file at an absolute path, unsandboxed
        // (for reading files alongside a plugin, e.g. its config.toml)
        self.engine
            .register_fn("read_path", read_path);

        // --- Structured data: TOML / YAML / JSON ---
        self.engine
            .register_fn("parse_toml", parse_toml)
            .register_fn("to_toml", to_toml)
            .register_fn("parse_yaml", parse_yaml)
            .register_fn("to_yaml", to_yaml)
            .register_fn("parse_json", parse_json)
            .register_fn("to_json", to_json);

        // --- Process execution ---
        self.engine
            .register_fn("shell_status", shell_status)
            .register_fn("shell_interactive", shell_interactive);

        // --- Environment ---
        self.engine
            .register_fn("env_get", env_get)
            .register_fn("env_has", env_has)
            .register_fn("env_set", env_set)
            .register_fn("env_vars", env_vars);

        // --- Paths / filesystem (unsandboxed — mirrors what a shell script
        // could already do; the sandboxed read_file/write_file/etc. above
        // remain the "safe by default" option for plugins that want it) ---
        self.engine
            .register_fn("home_dir", home_dir)
            .register_fn("cwd", cwd)
            .register_fn("path_join", path_join)
            .register_fn("which", which)
            .register_fn("path_exists", path_exists)
            .register_fn("is_dir", is_dir)
            .register_fn("is_file", is_file)
            .register_fn("mkdir", mkdir)
            .register_fn("remove_file", remove_file)
            .register_fn("remove_dir", remove_dir)
            .register_fn("copy_file", copy_file)
            .register_fn("move_path", move_path)
            .register_fn("read_dir_path", read_dir_path)
            .register_fn("file_size", file_size)
            .register_fn("file_modified", file_modified)
            .register_fn("write_path", write_path)
            .register_fn("append_path", append_path);

        // --- Misc utilities ---
        self.engine
            .register_fn("sleep_ms", sleep_ms)
            .register_fn("now_unix", now_unix)
            .register_fn("exit_process", exit_process)
            .register_fn("uuid_v4", uuid_v4);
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
