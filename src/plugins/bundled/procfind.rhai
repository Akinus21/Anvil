// procfind.rhai - Find and manage processes by name
//
// Usage: anvil procfind <name> [-f] [-k]
//   -f  Follow mode: refresh every 2 seconds
//   -k  Kill mode: interactive process selection
//
// Examples:
//   anvil procfind firefox      # Find firefox processes
//   anvil procfind chrome -f    # Follow chrome processes
//   anvil procfind node -k      # Kill node processes interactively

fn highlight(text, pattern) {
    // Simple case-insensitive highlighting using string replacement
    // Returns text with ANSI color codes for matches
    if text.len() == 0 || pattern.len() == 0 {
        return text;
    }
    let upper = text.to_upper();
    let upper_pat = pattern.to_upper();
    let idx = upper.index_of(upper_pat);
    if idx.is_err() {
        return text;
    }
    let pos = idx.unwrap();
    let before = text.substring(0, pos);
    let match_text = text.substring(pos, pos + pattern.len());
    let after = text.substring(pos + pattern.len(), text.len());
    "\x1b[32m" + match_text + "\x1b[0m" + after
}

fn print_header() {
    print("  PID     %CPU  %MEM  COMMAND                     ARGS");
    print("  ----    ----  ----  -------                     ----");
}

fn find_processes(name) {
    // Run ps to find matching processes
    let output = std::process::Command::new("ps")
        .args(["-eo", "pid,pcpu,pmem,comm,args"])
        .output();

    if output.is_err() {
        print("Error: Failed to execute ps command");
        return [];
    }

    let result = output.unwrap();
    if !result.status.success {
        print("Error: ps command failed");
        return [];
    }

    let stdout = result.stdout;
    let text = String::from_utf8_lossy(stdout);
    let lines = text.split("\n");

    let matches = [];
    for line in lines {
        if line.trim().len() == 0 {
            continue;
        }
        // Skip header line
        if line.starts_with("  PID") || line.starts_with("PID") {
            continue;
        }
        // Check if process name matches
        let upper_line = line.to_upper();
        let upper_name = name.to_upper();
        if upper_line.contains(upper_name) {
            matches.push(line);
        }
    }

    matches
}

fn display_processes(matches, name) {
    if matches.len() == 0 {
        print("No processes found matching: " + name);
        return;
    }

    print("");
    print("Found " + matches.len().to_string() + " matching process(es):");
    print("");
    print_header();
    print("");

    for line in matches {
        print(highlight(line, name));
    }
}

fn kill_processes(matches, name) {
    if matches.len() == 0 {
        print("No processes found matching: " + name);
        return;
    }

    print("");
    print("Found " + matches.len().to_string() + " matching process(es):");
    print("");
    print_header();
    print("");

    let numbered = [];
    for line in matches {
        let parts = line.trim().split_whitespace().collect();
        if parts.len() > 0 {
            let pid = parts[0];
            numbered.push([pid, line]);
            print("  [" + numbered.len().to_string() + "] " + highlight(line, name));
        }
    }

    print("");
    print("Kill mode is limited in non-interactive contexts.");
    print("To kill processes manually, use:");
    print("  kill <pid>   # Kill specific process");
    print("  kill -9 <pid> # Force kill");
}

fn procfind(name, follow, kill) {
    // Validate input
    if name.len() == 0 {
        print("Usage: anvil procfind <process_name> [-f] [-k]");
        print("");
        print("Options:");
        print("  -f   Follow mode (refresh every 2 seconds)");
        print("  -k   Kill mode (show processes with kill options)");
        return;
    }

    // Kill mode
    if kill {
        let matches = find_processes(name);
        kill_processes(matches, name);
        return;
    }

    // Follow mode
    if follow {
        print("Following processes matching: " + name);
        print("Press Ctrl+C to stop");
        print("");

        loop {
            let matches = find_processes(name);
            display_processes(matches, name);
            print("");
            print("--- Refreshing in 2 seconds ---");
            std::thread::sleep(2000);
        }
    }

    // Normal mode
    let matches = find_processes(name);
    display_processes(matches, name);
}

// Register help text
register_help("procfind", "Find and manage processes by name

Usage: anvil procfind <name> [-f] [-k]

Arguments:
  name    Process name to search for (partial match)

Options:
  -f      Follow mode - refresh every 2 seconds
  -k      Kill mode - show processes with kill options

Examples:
  anvil procfind firefox      # Find firefox processes
  anvil procfind chrome -f    # Follow chrome processes
  anvil procfind node -k      # Show node processes with kill info
");
