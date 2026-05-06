use agent_island::settings::AppSettings;

#[test]
fn settings_default_to_private_local_mode() {
    let settings = AppSettings::default();
    assert!(!settings.analytics_enabled);
    assert!(!settings.sounds_enabled);
    assert!(!settings.remote_enabled);
    assert_eq!(settings.permission_timeout_seconds, 120);
}

#[test]
fn settings_loads_public_local_defaults() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"analytics_enabled":true,"enabled_agents":["kimi"]}"#,
    )
    .unwrap();

    let settings = AppSettings::load_from_path(&path).unwrap();

    assert!(settings.analytics_enabled);
    assert_eq!(settings.enabled_agents, vec!["kimi"]);
}
