# Agent Island for Windows

An unofficial, local-first floating island for Windows AI coding agents.

Agent Island helps you see what your command-line agents are doing and brings Claude Code approval requests to the desktop, so a long-running agent does not sit unnoticed in a terminal waiting for permission.

![Agent Island cover](docs/marketing/xiaohongshu/01-cover-windows-agent-island.png)

> Early public build. Agent Island integrates with fast-moving agent CLIs through local hooks and local logs. Agent updates may break detection or approval behavior.

## What Works Today

| Agent | Tested version | Public build support |
| --- | --- | --- |
| Claude Code | 2.1.131 | Status monitoring, approval waiting, Allow / Deny, and tested session-style approvals |
| Kimi CLI | 1.35.0 | Status monitoring and approval reminder only. Approve in the Kimi terminal/window |
| Codex CLI / Desktop | 0.128.0 | Status/transcript observer and approval-like reminder only. Approve in Codex |

## Why Kimi And Codex Are Monitoring-Only

The private prototype explored deeper approval handling for more agents, but the public build intentionally keeps the boundary conservative:

- **Kimi approval takeover is not shipped.** The working approach relied on writing a Python runtime shim into Kimi CLI's uv-managed environment and monkey-patching Kimi's approval handler at runtime. That is more invasive than a normal hook integration, may break after Kimi updates, and may carry compatibility or terms-of-use risk. The open-source build therefore only installs normal Kimi monitoring hooks.
- **Codex direct approval is not shipped.** Current Codex Desktop already has its own approval UI, and there is no stable public approval API for Agent Island to target across CLI/Desktop scenarios. Agent Island can observe activity and surface reminders, but it does not simulate clicks or take over Codex approval.

This keeps the public project focused on a safer promise: **Claude direct approval, Kimi/Codex monitoring and reminders.**

## Features

- Windows 11-style floating island with tray residency.
- Agent status rows for Claude Code, Kimi, and Codex.
- Claude Code approval actions directly on the island.
- Local hook bridge with localhost-only transport.
- Offline fail-open behavior: if Agent Island is not running, hooks defer to the agent's native approval flow instead of denying requests.
- Settings panel for installing, repairing, uninstalling, and restoring Agent Island-managed integrations.
- Local diagnostics export.

## What It Changes On Your Machine

When you click Install or Repair for integrations, Agent Island may write managed hook entries to:

- `%USERPROFILE%\.claude\settings.json`
- `%USERPROFILE%\.codex\hooks.json`
- `%USERPROFILE%\.codex\config.toml`
- `%USERPROFILE%\.kimi\config.toml`
- `%LOCALAPPDATA%\AgentIsland\bin\agent-island-bridge.exe`
- `%LOCALAPPDATA%\AgentIsland\bin\agent-island-hook.cmd`

Agent Island marks its managed hook entries and tries to preserve user-owned hooks.

The public build does **not** install a Kimi approval takeover shim. The restore path will still remove legacy Agent Island Kimi takeover files if they exist from earlier private/test builds.

## Restore Or Uninstall Cleanly

Before uninstalling, open:

```text
Agent Island > Settings > Restore agent configs
```

This removes Agent Island-managed Claude, Codex, and Kimi hook entries, deletes the local bridge runtime files, and removes any legacy experimental Kimi takeover files if present.

The NSIS uninstaller also asks whether to restore managed integrations before uninstalling. If you skip that prompt, reinstall Agent Island and run **Restore agent configs**, or manually remove the managed entries listed above.

## Privacy Model

Agent Island is local by default:

- no analytics by default
- no cloud relay by default
- no project content upload by default
- localhost-only fallback server
- diagnostics exports are local files

Approval/status payloads can include agent names, event types, working directories, request IDs, tool names, and command snippets. Treat diagnostics exports as local sensitive files.

## Not Official

Agent Island is an independent open-source project. It is not affiliated with, endorsed by, or sponsored by Anthropic, OpenAI, Moonshot AI, Claude, Codex, or Kimi. Product names are used only to describe compatibility.

## Install From Source

Requirements: Windows, Node.js, Rust, and Cargo.

```powershell
npm install
npm run verify
```

Build the installer:

```powershell
npm run build
```

The NSIS installer is generated under:

```text
src-tauri/target/release/bundle/nsis/
```

## Development

```powershell
npm run dev
npm run test
npm run rust:test
npm run bridge:test
```

## Current Limitations

- Claude Code is the only agent with direct approval actions in the public build.
- Kimi and Codex approvals are reminders only; approve in their own terminal or app.
- Integrations depend on hook schemas, transcript formats, and installed agent versions.
- The app currently targets Windows only.
- Unsigned builds may trigger Windows SmartScreen warnings.

## License

MIT
