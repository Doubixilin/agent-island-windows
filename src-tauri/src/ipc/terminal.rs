use std::path::PathBuf;
use std::process::Command;

pub fn open_terminal(cwd: Option<String>) -> Result<(), String> {
    let cwd = resolve_terminal_cwd(cwd)?;
    spawn_terminal(&cwd)
}

pub fn resolve_terminal_cwd(cwd: Option<String>) -> Result<PathBuf, String> {
    let path = match cwd {
        Some(value) if !value.trim().is_empty() => PathBuf::from(value),
        _ => std::env::current_dir().map_err(|err| format!("read current directory: {err}"))?,
    };

    if !path.exists() {
        return Err(format!(
            "terminal directory does not exist: {}",
            path.display()
        ));
    }
    if !path.is_dir() {
        return Err(format!(
            "terminal target is not a directory: {}",
            path.display()
        ));
    }

    Ok(path)
}

#[cfg(windows)]
fn spawn_terminal(cwd: &PathBuf) -> Result<(), String> {
    Command::new("wt.exe")
        .args(["-d", &cwd.to_string_lossy()])
        .spawn()
        .map(|_| ())
        .or_else(|_| {
            Command::new("powershell.exe")
                .args(["-NoExit", "-Command", "Set-Location -LiteralPath $args[0]"])
                .arg(cwd)
                .spawn()
                .map(|_| ())
        })
        .map_err(|err| format!("open terminal: {err}"))
}

#[cfg(not(windows))]
fn spawn_terminal(cwd: &PathBuf) -> Result<(), String> {
    Command::new("sh")
        .arg("-lc")
        .arg("command -v x-terminal-emulator >/dev/null && x-terminal-emulator || ${SHELL:-sh}")
        .current_dir(cwd)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("open terminal: {err}"))
}

#[cfg(test)]
mod tests {
    use super::resolve_terminal_cwd;

    #[test]
    fn rejects_missing_terminal_directory() {
        let missing = std::env::temp_dir().join("agent-island-missing-terminal-dir");
        if missing.exists() {
            std::fs::remove_dir_all(&missing).unwrap();
        }

        let err = resolve_terminal_cwd(Some(missing.to_string_lossy().into_owned()))
            .expect_err("missing directory should be rejected");

        assert!(err.contains("does not exist"));
    }
}
