use crate::ipc::parse_and_apply_event_json;
use crate::state::IslandState;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

pub const TCP_FALLBACK_ADDR: &str = "127.0.0.1:37987";

pub fn spawn_tcp_fallback_server(app: AppHandle, state: Arc<Mutex<IslandState>>) {
    tauri::async_runtime::spawn(async move {
        let listener = match TcpListener::bind(TCP_FALLBACK_ADDR).await {
            Ok(listener) => listener,
            Err(err) => {
                let message =
                    format!("Agent Island TCP bridge bind failed on {TCP_FALLBACK_ADDR}: {err}");
                log_tcp_warning(&message);
                let _ = app.emit("agent-notice", message);
                return;
            }
        };

        loop {
            let (mut socket, _) = match listener.accept().await {
                Ok(connection) => connection,
                Err(err) => {
                    eprintln!("agent-island tcp fallback accept failed: {err}");
                    continue;
                }
            };
            let app = app.clone();
            let state = state.clone();

            tauri::async_runtime::spawn(async move {
                let mut payload = String::new();
                if let Err(err) = socket.read_to_string(&mut payload).await {
                    log_tcp_warning(&format!("agent-island tcp fallback read failed: {err}"));
                    return;
                }

                let event = {
                    let mut state = state.lock().await;
                    match parse_and_apply_event_json(&mut state, payload.trim()) {
                        Ok(event) => event,
                        Err(err) => {
                            log_tcp_warning(&format!("agent-island event parse failed: {err}"));
                            return;
                        }
                    }
                };

                if let Err(err) = app.emit("agent-event", event) {
                    log_tcp_warning(&format!("agent-island event emit failed: {err}"));
                }
                if let Err(err) = socket.write_all(b"agent-island:ok\n").await {
                    log_tcp_warning(&format!("agent-island tcp fallback ack failed: {err}"));
                }
            });
        }
    });
}

fn log_tcp_warning(message: &str) {
    eprintln!("{message}");
    let path = std::env::temp_dir().join("agent-island-events.log");
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| {
            use std::io::Write;
            writeln!(file, "[desktop] {message}")
        });
}
