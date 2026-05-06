pub mod agents;
pub mod cleanup;
pub mod events;
pub mod hooks;
pub mod ipc;
pub mod settings;
pub mod state;

use agents::{
    claude::ClaudeAdapter,
    codex::CodexAdapter,
    codex_transcript::{
        codex_sessions_root, discover_recent_session_files, events_from_file,
        CodexTranscriptWatcher,
    },
    kimi::KimiAdapter,
    process_scan::{process_session_event, running_agent_sources},
    AgentAdapter, HookHealth, HookInstaller, InstallResult,
};
use events::{AgentEventKind, AgentSource};
use serde::Serialize;
use std::collections::HashSet;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WindowEvent,
};

type SharedIslandState = std::sync::Arc<tokio::sync::Mutex<state::IslandState>>;

#[derive(Debug, Serialize)]
struct HookHealthView {
    source: AgentSource,
    installed: bool,
    needs_repair: bool,
    config_path: Option<String>,
    message: String,
}

#[derive(Debug, Serialize)]
struct HookActionResultView {
    status: String,
    hook_count: Option<usize>,
    removed: Option<usize>,
    backup_path: Option<String>,
    message: String,
}

#[derive(Debug, Serialize)]
struct DiagnosticExportResultView {
    path: String,
    message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoreSummaryView {
    claude_hooks_removed: usize,
    codex_hooks_removed: usize,
    kimi_entries_removed: usize,
    kimi_takeover_removed: usize,
    runtime_files_removed: usize,
    settings_updated: bool,
    errors: Vec<String>,
    message: String,
}

impl From<HookHealth> for HookHealthView {
    fn from(value: HookHealth) -> Self {
        Self {
            source: value.source,
            installed: value.installed,
            needs_repair: value.needs_repair,
            config_path: value.config_path.map(|path| path.display().to_string()),
            message: value.message,
        }
    }
}

fn install_result_view(result: InstallResult) -> Result<HookActionResultView, String> {
    match result {
        InstallResult::Installed { hook_count, backup } => Ok(HookActionResultView {
            status: "installed".to_string(),
            hook_count: Some(hook_count),
            removed: None,
            backup_path: backup.map(|path| path.display().to_string()),
            message: format!("Installed {hook_count} hooks"),
        }),
        InstallResult::AlreadyInstalled => Ok(HookActionResultView {
            status: "already_installed".to_string(),
            hook_count: None,
            removed: None,
            backup_path: None,
            message: "Hooks are already current".to_string(),
        }),
        InstallResult::Repaired { hook_count } => Ok(HookActionResultView {
            status: "repaired".to_string(),
            hook_count: Some(hook_count),
            removed: None,
            backup_path: None,
            message: format!("Repaired {hook_count} hooks"),
        }),
        InstallResult::Uninstalled { removed } => Ok(HookActionResultView {
            status: "uninstalled".to_string(),
            hook_count: None,
            removed: Some(removed),
            backup_path: None,
            message: format!("Removed {removed} hooks"),
        }),
        InstallResult::Error(message) => Err(message),
    }
}

fn verify_hook(source: AgentSource) -> HookHealth {
    match source {
        AgentSource::Claude => ClaudeAdapter.verify(),
        AgentSource::Codex => CodexAdapter.verify(),
        AgentSource::Kimi => KimiAdapter.verify(),
    }
}

fn install_hook_for(source: AgentSource) -> InstallResult {
    match source {
        AgentSource::Claude => ClaudeAdapter.install(),
        AgentSource::Codex => CodexAdapter.install(),
        AgentSource::Kimi => KimiAdapter.install(),
    }
}

fn uninstall_hook_for(source: AgentSource) -> InstallResult {
    match source {
        AgentSource::Claude => ClaudeAdapter.uninstall(),
        AgentSource::Codex => CodexAdapter.uninstall(),
        AgentSource::Kimi => KimiAdapter.uninstall(),
    }
}

fn repair_hook_for(source: AgentSource) -> InstallResult {
    match source {
        AgentSource::Claude => ClaudeAdapter.repair(),
        AgentSource::Codex => CodexAdapter.repair(),
        AgentSource::Kimi => KimiAdapter.repair(),
    }
}

impl From<cleanup::RestoreSummary> for RestoreSummaryView {
    fn from(value: cleanup::RestoreSummary) -> Self {
        Self {
            claude_hooks_removed: value.claude_hooks_removed,
            codex_hooks_removed: value.codex_hooks_removed,
            kimi_entries_removed: value.kimi_entries_removed,
            kimi_takeover_removed: value.kimi_takeover_removed,
            runtime_files_removed: value.runtime_files_removed,
            settings_updated: value.settings_updated,
            errors: value.errors.clone(),
            message: value.message(),
        }
    }
}

fn spawn_codex_transcript_watcher(app: AppHandle, state: SharedIslandState) {
    let Some(root) = codex_sessions_root() else {
        return;
    };

    tauri::async_runtime::spawn(async move {
        let mut watcher = CodexTranscriptWatcher::new();
        seed_recent_codex_desktop_approvals(&app, &state, &root).await;
        watcher.seed_root(&root, 64);
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(1500));

        loop {
            interval.tick().await;
            for event in watcher.poll_root(&root, 64) {
                {
                    let mut state = state.lock().await;
                    state::apply_event(&mut state, event.clone());
                }

                let log_path = std::env::temp_dir().join("agent-island-transcript.log");
                let _ = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log_path)
                    .and_then(|mut file| {
                        use std::io::Write;
                        writeln!(
                            file,
                            "[transcript] source=codex event={:?} session={}",
                            event.event, event.session_id
                        )
                    });

                if let Err(err) = app.emit("agent-event", event) {
                    eprintln!("agent-island codex transcript emit failed: {err}");
                }
            }
        }
    });
}

async fn seed_recent_codex_desktop_approvals(
    app: &AppHandle,
    state: &SharedIslandState,
    root: &std::path::Path,
) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    for event in discover_recent_session_files(root, 64)
        .into_iter()
        .flat_map(|path| events_from_file(&path).unwrap_or_default())
        .filter(|event| {
            event.event == AgentEventKind::PermissionRequest
                && event.source == AgentSource::Codex
                && event
                    .payload
                    .get("approval_source")
                    .and_then(serde_json::Value::as_str)
                    == Some("codex_desktop_guardian")
                && now_ms.saturating_sub(event.timestamp_ms) <= state::PENDING_REQUEST_TTL_MS
        })
    {
        {
            let mut state = state.lock().await;
            state::apply_event(&mut state, event.clone());
        }
        if let Err(err) = app.emit("agent-event", event) {
            eprintln!("agent-island codex approval seed emit failed: {err}");
        }
    }
}

fn spawn_process_watcher(app: AppHandle, state: SharedIslandState) {
    tauri::async_runtime::spawn(async move {
        let mut previously_running: HashSet<AgentSource> = HashSet::new();
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));

        loop {
            interval.tick().await;
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            let running: HashSet<AgentSource> = running_agent_sources().into_iter().collect();

            for source in &running {
                let event =
                    process_session_event(source.clone(), AgentEventKind::SessionStart, now_ms);
                {
                    let mut state = state.lock().await;
                    state::apply_event(&mut state, event.clone());
                }
                if let Err(err) = app.emit("agent-event", event) {
                    eprintln!("agent-island process scan emit failed: {err}");
                }
            }

            for source in previously_running.difference(&running) {
                let event = process_session_event(source.clone(), AgentEventKind::Stop, now_ms);
                {
                    let mut state = state.lock().await;
                    state::apply_event(&mut state, event.clone());
                }
                if let Err(err) = app.emit("agent-event", event) {
                    eprintln!("agent-island process scan emit failed: {err}");
                }
            }

            previously_running = running;
        }
    });
}

fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Agent Island", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Hide", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &quit])?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("Agent Island")
        .menu(&menu)
        .show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

fn refresh_hook_runtime_on_startup(app: &AppHandle) {
    for source in [AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi] {
        if let Err(err) = hooks::runtime::ensure_hook_runtime(source.clone()) {
            let message = format!("Agent Island hook runtime refresh failed for {source:?}: {err}");
            eprintln!("{message}");
            let _ = app.emit("agent-notice", message);
        }
    }
}

fn migrate_managed_hooks_on_startup(app: &AppHandle) {
    for source in [AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi] {
        let health = verify_hook(source.clone());
        if !health.needs_repair {
            continue;
        }

        match repair_hook_for(source.clone()) {
            InstallResult::Installed { .. }
            | InstallResult::Repaired { .. }
            | InstallResult::AlreadyInstalled => {
                let _ = app.emit(
                    "agent-notice",
                    format!("Agent Island migrated {source:?} hooks to the current schema."),
                );
            }
            InstallResult::Uninstalled { .. } => {}
            InstallResult::Error(err) => {
                let message = format!("Agent Island hook migration failed for {source:?}: {err}");
                eprintln!("{message}");
                let _ = app.emit("agent-notice", message);
            }
        }
    }
}

fn cleanup_legacy_kimi_takeover_on_startup(app: &AppHandle) {
    let removed = KimiAdapter::disable_approval_takeover();
    if removed > 0 {
        let _ = app.emit(
            "agent-notice",
            "Removed legacy experimental Kimi approval takeover files.",
        );
    }
}

#[tauri::command(rename_all = "camelCase")]
async fn respond_to_permission(
    request_id: String,
    decision: String,
    answers: Option<serde_json::Value>,
    state: tauri::State<'_, SharedIslandState>,
) -> Result<state::PermissionResponse, String> {
    let decision_string = decision;
    let decision = match decision_string.as_str() {
        "allow_once" => state::PermissionDecision::AllowOnce,
        "allow_session" => state::PermissionDecision::AllowSession,
        "deny" => state::PermissionDecision::Deny,
        "always_allow" => state::PermissionDecision::AlwaysAllow,
        "open_terminal" => state::PermissionDecision::OpenTerminal,
        other => return Err(format!("unknown permission decision: {other}")),
    };
    let mut state = state.lock().await;
    let response = state.respond_to_permission(&request_id, decision, answers)?;
    ipc::permission_response::write_permission_response(&request_id, &decision_string, &response)
        .map_err(|err| format!("write permission response: {err}"))?;
    Ok(response)
}

#[tauri::command]
async fn get_state(
    state: tauri::State<'_, SharedIslandState>,
) -> Result<state::IslandState, String> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let mut state = state.lock().await;
    state.prune_expired_pending_requests(now_ms);
    Ok(state.clone())
}

#[tauri::command(rename_all = "camelCase")]
async fn open_terminal(cwd: Option<String>) -> Result<(), String> {
    ipc::terminal::open_terminal(cwd)
}

#[tauri::command]
async fn hook_health() -> Result<Vec<HookHealthView>, String> {
    Ok([AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi]
        .into_iter()
        .map(verify_hook)
        .map(Into::into)
        .collect())
}

#[tauri::command]
async fn install_hook(source: AgentSource) -> Result<HookActionResultView, String> {
    install_result_view(install_hook_for(source))
}

#[tauri::command]
async fn uninstall_hook(source: AgentSource) -> Result<HookActionResultView, String> {
    install_result_view(uninstall_hook_for(source))
}

#[tauri::command]
async fn repair_hook(source: AgentSource) -> Result<HookActionResultView, String> {
    install_result_view(repair_hook_for(source))
}

#[tauri::command]
async fn export_diagnostics() -> Result<DiagnosticExportResultView, String> {
    let hook_health: Vec<HookHealth> = [AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi]
        .into_iter()
        .map(verify_hook)
        .collect();
    let output_dir = ipc::diagnostics::default_output_dir();
    let sources = ipc::diagnostics::default_sources();
    let path = ipc::diagnostics::export_diagnostics_to_dir(&output_dir, &hook_health, &sources)?;
    Ok(DiagnosticExportResultView {
        path: path.display().to_string(),
        message: "Diagnostics exported".to_string(),
    })
}

#[tauri::command]
async fn restore_agent_island_integrations() -> Result<RestoreSummaryView, String> {
    Ok(cleanup::restore_agent_island_integrations().into())
}

pub fn run() {
    let island_state: SharedIslandState =
        std::sync::Arc::new(tokio::sync::Mutex::new(state::IslandState::default()));

    tauri::Builder::default()
        .manage(island_state.clone())
        .invoke_handler(tauri::generate_handler![
            respond_to_permission,
            get_state,
            open_terminal,
            hook_health,
            install_hook,
            uninstall_hook,
            repair_hook,
            export_diagnostics,
            restore_agent_island_integrations
        ])
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "hide" => hide_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(move |app| {
            setup_tray(app)?;
            refresh_hook_runtime_on_startup(app.handle());
            migrate_managed_hooks_on_startup(app.handle());
            cleanup_legacy_kimi_takeover_on_startup(app.handle());
            ipc::tcp_fallback::spawn_tcp_fallback_server(
                app.handle().clone(),
                island_state.clone(),
            );
            spawn_codex_transcript_watcher(app.handle().clone(), island_state.clone());
            spawn_process_watcher(app.handle().clone(), island_state.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
