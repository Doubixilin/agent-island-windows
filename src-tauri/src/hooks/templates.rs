use serde_json::{json, Value};

pub fn merge_managed_json_array(mut original: Value, key: &str, managed: Value) -> Value {
    let managed_name = managed.get("name").and_then(Value::as_str).unwrap_or("");
    let obj = original
        .as_object_mut()
        .expect("settings must be a json object");
    let entry = obj
        .entry(key.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    let arr = entry.as_array_mut().expect("target key must be an array");
    arr.retain(|item| item.get("name").and_then(Value::as_str) != Some(managed_name));
    arr.push(managed);
    original
}

pub fn bridge_hook_command(source: &str, event: &str) -> String {
    let bridge = crate::hooks::runtime::runtime_bin_dir().join("agent-island-bridge.exe");
    let bridge = if source == "claude" {
        format!("\"{}\"", bash_command_path(&bridge))
    } else {
        bridge.display().to_string()
    };
    format!("{bridge} --source {source} --event {event}")
}

fn bash_command_path(path: &std::path::Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    let bytes = raw.as_bytes();
    if bytes.len() > 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        format!("/{drive}{}", &raw[2..])
    } else {
        raw
    }
}

pub fn merge_managed_lifecycle_hooks(mut original: Value, source: &str, events: &[&str]) -> Value {
    let obj = original
        .as_object_mut()
        .expect("settings must be a json object");
    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Default::default()));
    let hooks_obj = hooks
        .as_object_mut()
        .expect("hooks must be a json object keyed by event name");

    for event in events {
        let groups = hooks_obj
            .entry((*event).to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        let groups = groups
            .as_array_mut()
            .expect("event hook groups must be arrays");

        groups.retain(|group| !lifecycle_group_contains_managed(group, source));
        let mut group = json!({
            "hooks": [
                {
                    "type": "command",
                    "command": bridge_hook_command(source, event)
                }
            ]
        });
        if requires_tool_matcher(source, event) {
            group["matcher"] = json!("*");
        }
        groups.push(group);
    }

    original
}

pub fn count_managed_lifecycle_hooks(config: &Value, source: &str) -> usize {
    config
        .get("hooks")
        .and_then(Value::as_object)
        .map(|events| {
            events
                .values()
                .filter_map(Value::as_array)
                .flatten()
                .filter(|group| lifecycle_group_contains_managed(group, source))
                .count()
        })
        .unwrap_or(0)
}

pub fn lifecycle_hooks_current(config: &Value, source: &str, events: &[&str]) -> bool {
    events.iter().all(|event| {
        let expected = bridge_hook_command(source, event);
        config
            .get("hooks")
            .and_then(Value::as_object)
            .and_then(|hooks| hooks.get(*event))
            .and_then(Value::as_array)
            .map(|groups| {
                groups.iter().any(|group| {
                    let matcher_current = !requires_tool_matcher(source, event)
                        || group.get("matcher").and_then(Value::as_str) == Some("*");
                    matcher_current
                        && group
                            .get("hooks")
                            .and_then(Value::as_array)
                            .map(|handlers| {
                                handlers.iter().any(|handler| {
                                    handler
                                        .get("command")
                                        .and_then(Value::as_str)
                                        .map(|command| command == expected)
                                        .unwrap_or(false)
                                })
                            })
                            .unwrap_or(false)
                })
            })
            .unwrap_or(false)
    })
}

pub fn remove_managed_lifecycle_hooks(config: &mut Value, source: &str) -> usize {
    let Some(events) = config.get_mut("hooks").and_then(Value::as_object_mut) else {
        return 0;
    };

    let mut removed = 0;
    for groups in events.values_mut().filter_map(Value::as_array_mut) {
        let before = groups.len();
        groups.retain(|group| !lifecycle_group_contains_managed(group, source));
        removed += before - groups.len();
    }
    removed
}

fn lifecycle_group_contains_managed(group: &Value, source: &str) -> bool {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .map(|handlers| {
            handlers.iter().any(|handler| {
                handler
                    .get("command")
                    .and_then(Value::as_str)
                    .map(|command| lifecycle_command_contains_managed(command, source))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn lifecycle_command_contains_managed(command: &str, source: &str) -> bool {
    (command.contains("agent-island-hook.cmd") || command.contains("agent-island-bridge.exe"))
        && command.contains(&format!(" {source} "))
}

fn requires_tool_matcher(source: &str, event: &str) -> bool {
    source == "claude"
        && matches!(
            event,
            "PreToolUse"
                | "PermissionRequest"
                | "PermissionDenied"
                | "PostToolUse"
                | "PostToolUseFailure"
        )
}
