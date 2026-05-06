// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--restore-integrations") {
        let summary = agent_island::cleanup::restore_agent_island_integrations();
        eprintln!("{}", summary.message());
        if summary.errors.is_empty() {
            std::process::exit(0);
        }
        std::process::exit(1);
    }

    agent_island::run();
}
