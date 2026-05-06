use agent_island::cleanup::{remove_hook_runtime_in_dir, RestoreSummary};

#[test]
fn cleanup_removes_only_agent_island_runtime_files() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = dir.path().join("AgentIsland").join("bin");
    std::fs::create_dir_all(&runtime_dir).unwrap();
    std::fs::write(runtime_dir.join("agent-island-bridge.exe"), "bridge").unwrap();
    std::fs::write(runtime_dir.join("agent-island-hook.cmd"), "wrapper").unwrap();
    std::fs::write(runtime_dir.join("user-file.txt"), "keep").unwrap();

    let removed = remove_hook_runtime_in_dir(&runtime_dir).unwrap();

    assert_eq!(removed, 2);
    assert!(!runtime_dir.join("agent-island-bridge.exe").exists());
    assert!(!runtime_dir.join("agent-island-hook.cmd").exists());
    assert!(runtime_dir.join("user-file.txt").exists());
}

#[test]
fn restore_summary_reports_action_totals() {
    let summary = RestoreSummary {
        claude_hooks_removed: 2,
        codex_hooks_removed: 3,
        kimi_entries_removed: 4,
        kimi_takeover_removed: 1,
        runtime_files_removed: 2,
        settings_updated: false,
        errors: Vec::new(),
    };

    assert_eq!(summary.total_removed(), 12);
    assert!(summary.message().contains("removed 12 Agent Island-managed item"));
    assert!(summary.message().contains("Legacy Kimi takeover files removed"));
}
