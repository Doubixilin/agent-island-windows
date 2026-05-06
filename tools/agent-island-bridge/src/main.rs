use anyhow::{Context, Result};
use clap::Parser;
use serde_json::{json, Value};
use std::io::Write;
use std::io::{self, Read};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

const DEFAULT_TCP_FALLBACK_ADDR: &str = "127.0.0.1:37987";
#[derive(Parser, Debug)]
struct Args {
    #[arg(long)]
    source: String,
    #[arg(long)]
    event: Option<String>,
    #[arg(long)]
    dry_run: bool,

    #[arg(long, default_value = DEFAULT_TCP_FALLBACK_ADDR)]
    addr: String,

    #[arg(long)]
    response_dir: Option<PathBuf>,

    #[arg(long, default_value_t = 600_000)]
    approval_timeout_ms: u64,

    #[arg(long, default_value_t = 700)]
    connect_timeout_ms: u64,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .context("read stdin")?;
    let parse_input = input.trim_start_matches('\u{feff}');
    let raw: Value = if parse_input.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(parse_input).unwrap_or_else(|_| json!({ "raw_text": input }))
    };

    let hook_event = args.event.unwrap_or_else(|| "Unknown".to_string());
    let normalized_event = normalized_event_name(&args.source, &hook_event, &raw);

    let session_id = raw
        .get("session_id")
        .and_then(Value::as_str)
        .or_else(|| raw.get("sessionId").and_then(Value::as_str))
        .unwrap_or("unknown-session");

    let timestamp_ms = chrono_like_now_ms();
    let request_id = raw
        .get("request_id")
        .or_else(|| raw.get("requestId"))
        .or_else(|| raw.get("tool_use_id"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            if is_blocking_permission_event(&args.source, &hook_event, &normalized_event, &raw) {
                Some(format!("{session_id}:{timestamp_ms}"))
            } else {
                None
            }
        });

    let normalized = json!({
        "protocol_version": "agent-island.v1",
        "source": args.source,
        "event": normalized_event,
        "hook_event": hook_event,
        "session_id": session_id,
        "request_id": request_id,
        "cwd": raw.get("cwd").cloned(),
        "timestamp_ms": timestamp_ms,
        "terminal": null,
        "payload": { "raw": raw }
    });

    if args.dry_run {
        println!("{}", serde_json::to_string(&normalized)?);
        return Ok(());
    }

    if is_blocking_permission_event(
        normalized
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        normalized
            .get("hook_event")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        normalized
            .get("event")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        &raw,
    ) {
        let request_id = normalized
            .get("request_id")
            .and_then(Value::as_str)
            .context("permission event missing request_id")?;
        if let Err(err) = send_to_tcp_fallback(
            &args.addr,
            &normalized,
            Duration::from_millis(args.connect_timeout_ms),
        ) {
            log_bridge_warning(&format!("permission transport failed: {err:#}"));
            // The island is a companion UI, not a mandatory approval authority.
            // Returning no hook output lets Claude/Kimi fall back to their native
            // approval prompt when the desktop app is closed or cannot ACK delivery.
            return Ok(());
        }
        match wait_for_permission_response(
            &response_dir(args.response_dir),
            request_id,
            Duration::from_millis(args.approval_timeout_ms),
        ) {
            Ok(Some(response)) => println!(
                "{}",
                permission_response_text_for_agent(&normalized, &response)?
            ),
            Ok(None) => {
                log_bridge_warning(&format!(
                    "permission response timed out for request_id={request_id}"
                ));
                println!(
                    "{}",
                    permission_response_for_agent(
                        &normalized,
                        &deny_response_value(
                            "Agent Island approval timed out; request denied safely."
                        ),
                    )?
                );
            }
            Err(err) => {
                log_bridge_warning(&format!("permission response failed: {err:#}"));
                println!(
                    "{}",
                    permission_response_for_agent(
                        &normalized,
                        &deny_response_value(
                            "Agent Island response failed; request denied safely."
                        ),
                    )?
                );
            }
        }
    } else if let Err(err) = send_to_tcp_fallback(
        &args.addr,
        &normalized,
        Duration::from_millis(args.connect_timeout_ms),
    ) {
        log_bridge_warning(&format!("non-blocking transport failed open: {err:#}"));
    }
    Ok(())
}

fn send_to_tcp_fallback(addr: &str, event: &Value, connect_timeout: Duration) -> Result<()> {
    let socket_addr = addr
        .to_socket_addrs()
        .with_context(|| format!("resolve agent island address {addr}"))?
        .next()
        .context("could not resolve to any addresses")?;
    let mut stream = connect_with_timeout(socket_addr, connect_timeout)
        .with_context(|| format!("connect agent island at {addr}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .context("set ack timeout")?;
    let payload = serde_json::to_string(event)?;
    stream
        .write_all(payload.as_bytes())
        .context("write event")?;
    stream.write_all(b"\n").context("write event newline")?;
    stream.shutdown(Shutdown::Write).ok();
    let mut ack = String::new();
    stream.read_to_string(&mut ack).context("read event ack")?;
    if ack.trim() != "agent-island:ok" {
        anyhow::bail!("agent island did not acknowledge event delivery");
    }
    Ok(())
}

fn connect_with_timeout(socket_addr: SocketAddr, timeout: Duration) -> Result<TcpStream> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(TcpStream::connect(socket_addr));
    });
    match rx.recv_timeout(timeout) {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(err)) => Err(err).context("tcp connect failed"),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            anyhow::bail!("tcp connect timed out after {} ms", timeout.as_millis())
        }
        Err(err) => Err(err).context("tcp connect worker failed"),
    }
}

fn wait_for_permission_response(
    dir: &PathBuf,
    request_id: &str,
    timeout: Duration,
) -> Result<Option<String>> {
    let path = dir.join(format!("{}.json", request_id_file_stem(request_id)));
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    let deadline = Instant::now() + timeout;
    loop {
        match std::fs::read_to_string(&path) {
            Ok(response) => {
                let _ = std::fs::remove_file(&path);
                return Ok(Some(response));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound && Instant::now() < deadline => {
                sleep(Duration::from_millis(50));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("read permission response {}", path.display()))
            }
        }
    }
}

fn response_dir(override_dir: Option<PathBuf>) -> PathBuf {
    override_dir.unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("AgentIsland")
            .join("responses")
    })
}

fn request_id_file_stem(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn permission_response_text_for_agent(event: &Value, response: &str) -> Result<String> {
    let response = response.trim_start_matches('\u{feff}');
    let response: Value = serde_json::from_str(response).context("parse permission response")?;
    permission_response_for_agent(event, &response)
}

fn permission_response_for_agent(event: &Value, response: &Value) -> Result<String> {
    if event.get("source").and_then(Value::as_str) == Some("claude")
        && event.get("event").and_then(Value::as_str) == Some("AskUserQuestion")
    {
        let continue_run = response
            .get("continue_run")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let permission_decision = if continue_run { "allow" } else { "deny" };
        let raw_tool_input = event
            .get("payload")
            .and_then(|payload| payload.get("raw"))
            .and_then(|raw| raw.get("tool_input"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let mut updated_input = raw_tool_input;
        if continue_run {
            if let Some(answers) = response.get("answers") {
                updated_input["answers"] = answers.clone();
            }
        }
        return Ok(serde_json::to_string(&json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": permission_decision,
                "permissionDecisionReason": response
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or(if continue_run { "Answered by Agent Island" } else { "Denied by Agent Island" }),
                "updatedInput": updated_input
            },
            "suppressOutput": true
        }))?);
    }

    if event.get("source").and_then(Value::as_str) == Some("claude")
        && event.get("hook_event").and_then(Value::as_str) == Some("PreToolUse")
    {
        let continue_run = response
            .get("continue_run")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let reason = response
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or(if continue_run {
                "Approved by Agent Island"
            } else {
                "Denied by Agent Island"
            });
        let permission_decision = if continue_run { "allow" } else { "deny" };
        let mut hook_output = json!({
            "hookEventName": "PreToolUse",
            "permissionDecision": permission_decision,
            "permissionDecisionReason": reason
        });
        if continue_run {
            if let Some(raw) = event
                .get("payload")
                .and_then(|payload| payload.get("raw"))
                .and_then(|raw| raw.get("tool_input"))
            {
                hook_output["updatedInput"] = raw.clone();
            }
        }
        return Ok(serde_json::to_string(&json!({
            "hookSpecificOutput": hook_output,
            "suppressOutput": true
        }))?);
    }

    if event.get("source").and_then(Value::as_str) == Some("claude")
        && event.get("event").and_then(Value::as_str) == Some("PermissionRequest")
    {
        let continue_run = response
            .get("continue_run")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let message = response
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or(if continue_run {
                "Approved by Agent Island"
            } else {
                "Denied by Agent Island"
            });
        let behavior = if continue_run { "allow" } else { "deny" };
        let mut decision = json!({ "behavior": behavior });
        if continue_run {
            if let Some(raw) = event
                .get("payload")
                .and_then(|payload| payload.get("raw"))
                .and_then(|raw| raw.get("tool_input"))
            {
                decision["updatedInput"] = raw.clone();
            }
            if response.get("decision").and_then(Value::as_str) == Some("allow_session") {
                if let Some(updated_permissions) = claude_session_permission_updates(event) {
                    decision["updatedPermissions"] = updated_permissions;
                }
            }
        } else {
            decision["message"] = json!(message);
        }
        return Ok(serde_json::to_string(&json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": decision
            },
            "suppressOutput": true
        }))?);
    }

    Ok(serde_json::to_string(response)?)
}

fn claude_session_permission_updates(event: &Value) -> Option<Value> {
    let suggestions = event
        .get("payload")?
        .get("raw")?
        .get("permission_suggestions")?
        .as_array()?;
    let mut suggestion = suggestions.iter().find_map(|suggestion| {
        if is_claude_session_permission_suggestion(suggestion) {
            Some(suggestion.clone())
        } else {
            None
        }
    })?;
    suggestion["destination"] = json!("session");
    Some(json!([suggestion]))
}

fn is_claude_session_permission_suggestion(suggestion: &Value) -> bool {
    match suggestion.get("type").and_then(Value::as_str) {
        Some("addRules") | Some("replaceRules") => {
            suggestion.get("behavior").and_then(Value::as_str) == Some("allow")
        }
        Some("addDirectories") => true,
        Some("setMode") => suggestion
            .get("mode")
            .and_then(Value::as_str)
            .is_some_and(|mode| mode != "bypassPermissions"),
        _ => false,
    }
}

fn deny_response_value(message: &str) -> Value {
    json!({
        "continue_run": false,
        "decision": "deny",
        "message": message,
    })
}

fn log_bridge_warning(message: &str) {
    let path = std::env::temp_dir().join("agent-island-events.log");
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| writeln!(file, "[bridge] {message}"));
}

fn is_blocking_permission_event(
    source: &str,
    hook_event: &str,
    normalized_event: &str,
    raw: &Value,
) -> bool {
    matches!(normalized_event, "PermissionRequest" | "AskUserQuestion")
        || (source == "claude"
            && hook_event == "PreToolUse"
            && raw.get("tool_name").and_then(Value::as_str) == Some("AskUserQuestion"))
}

fn normalized_event_name(source: &str, hook_event: &str, raw: &Value) -> String {
    if source == "claude"
        && hook_event == "PreToolUse"
        && raw.get("tool_name").and_then(Value::as_str) == Some("AskUserQuestion")
    {
        "AskUserQuestion".to_string()
    } else {
        hook_event.to_string()
    }
}

fn chrono_like_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
