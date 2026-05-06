use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[test]
fn bridge_accepts_codex_session_start_json() {
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args(["--source", "codex", "--event", "SessionStart", "--dry-run"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s1","cwd":"D:\\work"}"#)
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(r#""source":"codex""#));
    assert!(text.contains(r#""event":"SessionStart""#));
    assert!(text.contains(r#""session_id":"s1""#));
}

#[test]
fn bridge_accepts_bom_prefixed_json() {
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args(["--source", "codex", "--event", "SessionStart", "--dry-run"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all("\u{feff}{\"session_id\":\"bom-session\",\"cwd\":\"D:\\\\work\"}".as_bytes())
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(r#""session_id":"bom-session""#));
    assert!(!text.contains("raw_text"));
}

#[test]
fn bridge_treats_empty_stdin_as_empty_json() {
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let output = Command::new(exe)
        .args(["--source", "claude", "--event", "SessionStart", "--dry-run"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .output()
        .expect("bridge output");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(r#""source":"claude""#));
    assert!(text.contains(r#""event":"SessionStart""#));
    assert!(text.contains(r#""session_id":"unknown-session""#));
}

#[test]
fn bridge_wraps_invalid_stdin_as_raw_text() {
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args(["--source", "claude", "--event", "SessionStart", "--dry-run"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"not json")
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(r#""source":"claude""#));
    assert!(text.contains(r#""raw_text":"not json""#));
}

#[test]
fn bridge_sends_normalized_event_to_tcp_fallback() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "kimi",
            "--event",
            "SessionStart",
            "--addr",
            &addr,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-real","request_id":"r-real"}"#)
        .unwrap();
    drop(child.stdin.take());

    let output = child.wait_with_output().expect("bridge output");
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut text = String::new();
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.read_to_string(&mut text).expect("read event");
                break;
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                sleep(Duration::from_millis(25));
            }
            Err(err) => panic!("accept event: {err}"),
        }
    }

    assert!(output.status.success());
    assert!(text.contains(r#""source":"kimi""#));
    assert!(text.contains(r#""event":"SessionStart""#));
    assert!(text.contains(r#""session_id":"s-real""#));
}

#[test]
fn bridge_waits_for_permission_response_file() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-response");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"r-approval"}"#)
        .unwrap();
    drop(child.stdin.take());

    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"r-approval""#));

    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("r-approval"))),
        r#"{"continue_run":true,"decision":"allow_once","message":null}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""hookEventName":"PermissionRequest""#));
    assert!(stdout.contains(r#""decision":{"behavior":"allow""#));
    assert!(stdout.contains(r#""behavior":"allow""#));
}

#[test]
fn bridge_defers_claude_permission_to_native_prompt_when_unreachable() {
    let addr = unused_tcp_addr();
    let response_dir = unique_response_dir("bridge-claude-deny-schema");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "100",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"r-offline"}"#)
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert_eq!(
        stdout, "",
        "Claude should fall back to its native permission prompt when Agent Island is offline"
    );
}

#[test]
fn bridge_fails_open_when_non_blocking_event_cannot_reach_island() {
    let addr = unused_tcp_addr();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "codex",
            "--event",
            "SessionStart",
            "--addr",
            &addr,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-offline"}"#)
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");

    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn bridge_fails_open_quickly_when_tcp_connect_hangs() {
    let addr = "10.255.255.1:37987";
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let start = Instant::now();
    let mut child = Command::new(exe)
        .args([
            "--source",
            "codex",
            "--event",
            "SessionStart",
            "--addr",
            addr,
            "--connect-timeout-ms",
            "50",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-hang"}"#)
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");

    assert!(output.status.success());
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn bridge_defers_kimi_permission_to_native_prompt_when_unreachable() {
    let addr = unused_tcp_addr();
    let response_dir = unique_response_dir("bridge-unreachable");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "kimi",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "100",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"r-offline"}"#)
        .unwrap();
    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert_eq!(
        stdout, "",
        "Kimi should fall back to its native approval prompt when Agent Island is offline"
    );
}

#[test]
fn bridge_denies_permission_when_desktop_does_not_ack_delivery() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-no-ack");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"r-no-ack"}"#)
        .unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_without_ack(&listener);
    assert!(event_text.contains(r#""request_id":"r-no-ack""#));

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert_eq!(
        stdout, "",
        "Claude should fall back to its native permission prompt when Agent Island does not ack delivery"
    );
}

#[test]
fn bridge_handles_claude_ask_user_question_as_pre_tool_use_response() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-ask-user-question");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PreToolUse",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child.stdin.as_mut().unwrap().write_all(br#"{"session_id":"s-question","request_id":"r-question","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which framework?","options":[{"label":"React"},{"label":"Vue"}]}]}}"#).unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""event":"AskUserQuestion""#));

    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("r-question"))),
        r#"{"continue_run":true,"decision":"allow_once","message":null,"answers":{"Which framework?":"React"}}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""hookEventName":"PreToolUse""#));
    assert!(stdout.contains(r#""permissionDecision":"allow""#));
    assert!(stdout.contains(r#""answers":{"Which framework?":"React"}"#));
}

#[test]
fn bridge_keeps_claude_pre_tool_use_bash_as_non_blocking_status() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PreToolUse",
            "--addr",
            &addr,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child.stdin.as_mut().unwrap().write_all(br#"{"session_id":"s-bash","tool_use_id":"toolu-bash-1","tool_name":"Bash","tool_input":{"command":"Get-ChildItem D:\\work","description":"List files"},"permission_mode":"default"}"#).unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""event":"PreToolUse""#));
    assert!(event_text.contains(r#""hook_event":"PreToolUse""#));
    assert!(event_text.contains(r#""request_id":"toolu-bash-1""#));
    assert!(event_text.contains(r#""tool_name":"Bash""#));

    let output = child.wait_with_output().expect("bridge output");

    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn bridge_accepts_bom_prefixed_permission_response_file() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-bom-response");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child.stdin.as_mut().unwrap().write_all(br#"{"session_id":"s-bom","request_id":"toolu-bom-1","tool_name":"Bash","tool_input":{"command":"echo bom"}} "#).unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"toolu-bom-1""#));

    let mut response = b"\xEF\xBB\xBF".to_vec();
    response.extend_from_slice(br#"{"continue_run":true,"decision":"allow_once","message":null}"#);
    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("toolu-bom-1"))),
        response,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""hookEventName":"PermissionRequest""#));
    assert!(stdout.contains(r#""decision":{"behavior":"allow""#));
}

#[test]
fn bridge_outputs_claude_session_permission_updates_from_suggestions() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-claude-session-permission");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child.stdin.as_mut().unwrap().write_all(br#"{"session_id":"s-claude-session","request_id":"r-claude-session","tool_name":"Bash","tool_input":{"command":"Get-ChildItem C:\\Users\\ASUS\\Desktop\\test","description":"List test files"},"permission_suggestions":[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"Get-ChildItem C:\\Users\\ASUS\\Desktop\\test"}],"behavior":"allow","destination":"localSettings"}]}"#).unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"r-claude-session""#));

    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("r-claude-session"))),
        r#"{"continue_run":true,"decision":"allow_session","message":null}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""hookEventName":"PermissionRequest""#));
    assert!(stdout.contains(r#""updatedPermissions":[{"behavior":"allow","destination":"session""#));
    assert!(!stdout.contains("localSettings"));
}

#[test]
fn bridge_outputs_claude_session_directory_permission_updates_from_suggestions() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-claude-session-directory-permission");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "claude",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child.stdin.as_mut().unwrap().write_all(br#"{"session_id":"s-claude-session-dir","request_id":"r-claude-session-dir","tool_name":"Bash","tool_input":{"command":"Set-Content -Path C:\\Users\\ASUS\\Desktop\\test\\probe.txt -Value probe","description":"Create test file"},"permission_suggestions":[{"type":"addDirectories","directories":["C:\\Users\\ASUS\\Desktop\\test"],"destination":"localSettings"}]}"#).unwrap();
    drop(child.stdin.take());
    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"r-claude-session-dir""#));

    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("r-claude-session-dir"))),
        r#"{"continue_run":true,"decision":"allow_session","message":null}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""hookEventName":"PermissionRequest""#));
    assert!(stdout.contains(r#""updatedPermissions":[{"destination":"session","directories":["C:\\Users\\ASUS\\Desktop\\test"],"type":"addDirectories"}]"#));
    assert!(!stdout.contains("localSettings"));
}

#[test]
fn bridge_waits_for_permission_response_file_with_injective_request_id_stem() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-injective-response");
    std::fs::create_dir_all(&response_dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "kimi",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"a:b"}"#)
        .unwrap();
    drop(child.stdin.take());

    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"a:b""#));

    std::fs::write(
        response_dir.join(format!("{}.json", hex_stem("a:b"))),
        r#"{"continue_run":true,"decision":"allow_once","message":null}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""continue_run":true"#));
}

#[test]
fn bridge_removes_stale_permission_response_before_waiting() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    let response_dir = unique_response_dir("bridge-stale-response");
    std::fs::create_dir_all(&response_dir).unwrap();
    let response_path = response_dir.join(format!("{}.json", hex_stem("r-stale")));
    std::fs::write(
        &response_path,
        r#"{"continue_run":false,"decision":"deny","message":"stale"}"#,
    )
    .unwrap();

    let exe = env!("CARGO_BIN_EXE_agent-island-bridge");
    let mut child = Command::new(exe)
        .args([
            "--source",
            "kimi",
            "--event",
            "PermissionRequest",
            "--addr",
            &addr,
            "--response-dir",
            response_dir.to_str().unwrap(),
            "--approval-timeout-ms",
            "3000",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bridge");

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"session_id":"s-approval","request_id":"r-stale"}"#)
        .unwrap();
    drop(child.stdin.take());

    let event_text = accept_text_with_timeout(&listener);
    assert!(event_text.contains(r#""request_id":"r-stale""#));
    wait_until_missing(&response_path);

    std::fs::write(
        &response_path,
        r#"{"continue_run":true,"decision":"allow_once","message":"fresh"}"#,
    )
    .unwrap();

    let output = child.wait_with_output().expect("bridge output");
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(output.status.success());
    assert!(stdout.contains(r#""continue_run":true"#));
    assert!(stdout.contains(r#""message":"fresh""#));
}

fn unique_response_dir(prefix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "{prefix}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn unused_tcp_addr() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let addr = listener.local_addr().unwrap().to_string();
    drop(listener);
    addr
}

fn hex_stem(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn accept_text_with_timeout(listener: &TcpListener) -> String {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut text = String::new();
                stream.read_to_string(&mut text).expect("read event");
                stream.write_all(b"agent-island:ok\n").expect("write ack");
                return text;
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                sleep(Duration::from_millis(25));
            }
            Err(err) => panic!("accept event: {err}"),
        }
    }
}

fn accept_text_without_ack(listener: &TcpListener) -> String {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut text = String::new();
                stream.read_to_string(&mut text).expect("read event");
                return text;
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                sleep(Duration::from_millis(25));
            }
            Err(err) => panic!("accept event: {err}"),
        }
    }
}

fn wait_until_missing(path: &std::path::Path) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while path.exists() && Instant::now() < deadline {
        sleep(Duration::from_millis(25));
    }
    assert!(!path.exists());
}
