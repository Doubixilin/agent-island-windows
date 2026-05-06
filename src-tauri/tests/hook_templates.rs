use agent_island::hooks::templates::merge_managed_json_array;
use agent_island::hooks::templates::{
    bridge_hook_command, count_managed_lifecycle_hooks, lifecycle_hooks_current,
    merge_managed_lifecycle_hooks, remove_managed_lifecycle_hooks,
};
use serde_json::json;

#[test]
fn merge_managed_json_array_preserves_existing_entries() {
    let original = json!({
        "hooks": [
            {"name": "user-hook", "command": "echo user"}
        ]
    });
    let managed = json!({"name": "agent-island-managed-codex", "command": "bridge --source codex"});
    let merged = merge_managed_json_array(original, "hooks", managed);
    let hooks = merged.get("hooks").unwrap().as_array().unwrap();
    assert_eq!(hooks.len(), 2);
    assert!(hooks.iter().any(|h| h.get("name").unwrap() == "user-hook"));
    assert!(hooks
        .iter()
        .any(|h| h.get("name").unwrap() == "agent-island-managed-codex"));
}

#[test]
fn merge_managed_json_array_is_idempotent() {
    let original = json!({"hooks": []});
    let managed = json!({"name": "agent-island-managed-codex", "command": "bridge --source codex"});
    let once = merge_managed_json_array(original, "hooks", managed.clone());
    let twice = merge_managed_json_array(once, "hooks", managed);
    assert_eq!(twice.get("hooks").unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn merge_managed_lifecycle_hooks_uses_event_keyed_schema() {
    let original = json!({"hooks": {
        "SessionStart": [
            {"hooks": [{"type": "command", "command": "echo user"}]}
        ]
    }});
    let merged = merge_managed_lifecycle_hooks(original, "claude", &["SessionStart", "Stop"]);
    assert_eq!(count_managed_lifecycle_hooks(&merged, "claude"), 2);
    assert_eq!(
        merged["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        "echo user"
    );
    assert!(merged["hooks"]["SessionStart"][1]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .contains("--source claude --event SessionStart"));
}

#[test]
fn remove_managed_lifecycle_hooks_preserves_user_groups() {
    let mut config = json!({"hooks": {
        "SessionStart": [
            {"hooks": [{"type": "command", "command": "echo user"}]},
            {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd codex SessionStart"}]}
        ],
        "Stop": [
            {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd codex Stop"}]}
        ]
    }});
    let removed = remove_managed_lifecycle_hooks(&mut config, "codex");
    assert_eq!(removed, 2);
    assert_eq!(count_managed_lifecycle_hooks(&config, "codex"), 0);
    assert_eq!(
        config["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        "echo user"
    );
}

#[test]
fn lifecycle_hooks_current_rejects_stale_managed_commands() {
    let config = json!({"hooks": {
        "SessionStart": [
            {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand stale # agent-island-hook.cmd claude SessionStart"}]}
        ]
    }});

    assert!(!lifecycle_hooks_current(
        &config,
        "claude",
        &["SessionStart"]
    ));
}

#[test]
fn bridge_hook_command_uses_wrapper_without_powershell() {
    let command = bridge_hook_command("claude", "PermissionRequest");

    assert!(command.contains("agent-island-bridge.exe"));
    assert!(command.contains(" --source claude --event PermissionRequest"));
    assert!(!command.contains("cmd.exe"));
    assert!(!command.contains("agent-island-hook.cmd"));
    assert!(!command.contains("powershell.exe"));
    assert!(!command.contains("-EncodedCommand"));
}
