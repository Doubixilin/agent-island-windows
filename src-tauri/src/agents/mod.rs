pub mod claude;
pub mod codex;
pub mod codex_transcript;
pub mod kimi;
pub mod process_scan;

use crate::events::AgentSource;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HookHealth {
    pub source: AgentSource,
    pub installed: bool,
    pub needs_repair: bool,
    pub config_path: Option<PathBuf>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallResult {
    Installed {
        hook_count: usize,
        backup: Option<PathBuf>,
    },
    AlreadyInstalled,
    Repaired {
        hook_count: usize,
    },
    Uninstalled {
        removed: usize,
    },
    Error(String),
}

pub trait AgentAdapter {
    fn source(&self) -> AgentSource;
    fn detect_config_path(&self) -> Option<PathBuf>;
    fn verify(&self) -> HookHealth;
}

pub trait HookInstaller {
    fn install(&self) -> InstallResult;
    fn uninstall(&self) -> InstallResult;
    fn verify_hooks(&self) -> bool;
    fn repair(&self) -> InstallResult;
}
