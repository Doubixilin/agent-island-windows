use agent_island::hooks::install;
use serde_json::json;
use std::fs;
use tempfile::TempDir;

fn setup_claude_config(dir: &TempDir) -> std::path::PathBuf {
    let claude_dir = dir.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    let config = claude_dir.join("settings.json");
    fs::write(
        &config,
        serde_json::to_string_pretty(
            &json!({"hooks": [{"name": "user-hook", "command": "echo hi"}]}),
        )
        .unwrap(),
    )
    .unwrap();
    config
}

fn setup_codex_dir(dir: &TempDir) -> std::path::PathBuf {
    let codex_dir = dir.path().join(".codex");
    fs::create_dir_all(&codex_dir).unwrap();
    let hooks = codex_dir.join("hooks.json");
    fs::write(&hooks, "{}").unwrap();
    hooks
}

#[test]
fn install_uninstall_is_idempotent_roundtrip() {
    let dir = TempDir::new().unwrap();
    let config = setup_claude_config(&dir);

    // First install
    let count1 = install::install_json_array_hooks(
        &config,
        "hooks",
        &json!({"name": "agent-island-managed-claude", "command": "bridge --source claude"}),
    )
    .unwrap();
    assert_eq!(count1, 1);

    // Second install is idempotent
    let count2 = install::install_json_array_hooks(
        &config,
        "hooks",
        &json!({"name": "agent-island-managed-claude", "command": "bridge --source claude"}),
    )
    .unwrap();
    assert_eq!(count2, 1);

    // Verify
    assert!(install::verify_json_array_hooks(&config, "hooks"));

    // Uninstall
    let removed = install::uninstall_json_array_hooks(&config, "hooks").unwrap();
    assert_eq!(removed, 1);

    // Verify removed
    assert!(!install::verify_json_array_hooks(&config, "hooks"));

    // User hook preserved
    let raw = fs::read_to_string(&config).unwrap();
    assert!(raw.contains("user-hook"));
    assert!(!raw.contains("agent-island-managed-claude"));
}

#[test]
fn backup_is_created_on_install() {
    let dir = TempDir::new().unwrap();
    let config = setup_claude_config(&dir);

    let backup = install::create_backup(&config);
    assert!(backup.is_some());
    let backup_path = backup.unwrap();
    assert!(backup_path.exists());
    let name = backup_path.file_name().unwrap().to_str().unwrap();
    assert!(name.contains("agent-island.backup."));

    // Backup content matches original
    let original = fs::read_to_string(&config).unwrap();
    let backup_content = fs::read_to_string(&backup_path).unwrap();
    assert_eq!(original, backup_content);
}

#[test]
fn can_install_into_newly_created_codex_hooks_file() {
    let dir = TempDir::new().unwrap();
    let hooks_path = setup_codex_dir(&dir);

    let count = install::install_json_array_hooks(
        &hooks_path,
        "hooks",
        &json!({"name": "agent-island-managed-codex", "command": "bridge --source codex"}),
    )
    .unwrap();
    assert_eq!(count, 1);
    assert!(install::verify_json_array_hooks(&hooks_path, "hooks"));
}

#[test]
fn uninstall_on_missing_file_returns_zero() {
    let result =
        install::uninstall_json_array_hooks(&std::path::PathBuf::from("nonexistent.json"), "hooks");
    assert!(result.is_err());
}
