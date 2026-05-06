use crate::state::PermissionResponse;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
struct BridgePermissionResponse<'a> {
    continue_run: bool,
    decision: &'a str,
    message: Option<String>,
    answers: Option<serde_json::Value>,
}

pub fn write_permission_response(
    request_id: &str,
    decision: &str,
    response: &PermissionResponse,
) -> std::io::Result<PathBuf> {
    write_permission_response_to_dir(&default_response_dir(), request_id, decision, response)
}

pub fn write_permission_response_to_dir(
    dir: &Path,
    request_id: &str,
    decision: &str,
    response: &PermissionResponse,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.json", request_id_file_stem(request_id)));
    let body = BridgePermissionResponse {
        continue_run: response.continue_run,
        decision,
        message: response.message.clone(),
        answers: response.answers.clone(),
    };
    let json = serde_json::to_string(&body)?;
    std::fs::write(&path, json)?;
    Ok(path)
}

fn default_response_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AgentIsland")
        .join("responses")
}

fn request_id_file_stem(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_injective_permission_response_file() {
        let dir = tempfile::tempdir().unwrap();
        let response = PermissionResponse {
            continue_run: true,
            message: None,
            answers: None,
        };

        let path = write_permission_response_to_dir(
            dir.path(),
            "session:approval/1",
            "allow_once",
            &response,
        )
        .unwrap();

        assert_eq!(
            path.file_name().unwrap(),
            "73657373696f6e3a617070726f76616c2f31.json"
        );
        let body = std::fs::read_to_string(path).unwrap();
        assert!(body.contains(r#""continue_run":true"#));
        assert!(body.contains(r#""decision":"allow_once""#));
    }

    #[test]
    fn writes_session_allow_decision_for_agent_bridges() {
        let dir = tempfile::tempdir().unwrap();
        let response = PermissionResponse {
            continue_run: true,
            message: None,
            answers: None,
        };

        let path = write_permission_response_to_dir(
            dir.path(),
            "kimi:session-approval",
            "allow_session",
            &response,
        )
        .unwrap();

        let body = std::fs::read_to_string(path).unwrap();
        assert!(body.contains(r#""continue_run":true"#));
        assert!(body.contains(r#""decision":"allow_session""#));
    }

    #[test]
    fn request_id_file_stems_do_not_collide() {
        assert_ne!(request_id_file_stem("a:b"), request_id_file_stem("a/b"));
    }
}
