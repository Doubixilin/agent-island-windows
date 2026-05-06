# Agent Island Safety And Integration Notes

This document describes the local integration strategy used by the public Agent Island build.

## Public Build Scope

| Area | Status |
| --- | --- |
| Claude Code status | Supported for the tested Claude Code 2.1.131 flow |
| Claude Code approval | Supported for tested PermissionRequest Allow / Deny flows |
| Claude Code session-style allow | Supported for tested rule/directory responses |
| Kimi status | Monitoring and reminder only |
| Kimi direct approval | Not shipped in the public build |
| Codex status | Partial observer/reminder only |
| Codex direct approval | Not shipped in the public build |

## Local Architecture

Agent Island does not connect to a remote relay by default. Supported agents send hook events to a local command:

```text
%LOCALAPPDATA%\AgentIsland\bin\agent-island-hook.cmd <agent> <event>
```

The wrapper forwards hook JSON to:

```text
%LOCALAPPDATA%\AgentIsland\bin\agent-island-bridge.exe
```

The bridge sends events to the running Tauri app over localhost TCP fallback. For Claude blocking approval events, the bridge waits for a local response file under:

```text
%LOCALAPPDATA%\AgentIsland\responses
```

If Agent Island is not running or does not acknowledge a blocking request, the bridge exits successfully without returning an approval decision. The agent then falls back to its native approval flow.

## Managed Config Files

Install/Repair may modify:

- `%USERPROFILE%\.claude\settings.json`
- `%USERPROFILE%\.codex\hooks.json`
- `%USERPROFILE%\.codex\config.toml`
- `%USERPROFILE%\.kimi\config.toml`

Runtime deployment writes:

- `%LOCALAPPDATA%\AgentIsland\bin\agent-island-bridge.exe`
- `%LOCALAPPDATA%\AgentIsland\bin\agent-island-hook.cmd`

Agent Island removes only entries that contain its managed marker when possible.

## Why Kimi Approval Takeover Is Not Included

The private prototype proved that Kimi approval takeover was technically possible, but the route relied on installing a Python shim into Kimi CLI's uv-managed package environment and monkey-patching Kimi's approval handler at runtime.

That is intentionally not shipped in the public build because it is more invasive than normal hook usage, may break with Kimi updates, and may carry compatibility or terms-of-use risk. Public Agent Island uses Kimi hooks for status monitoring and reminders only.

The restore path still removes these legacy files if they exist from older private/test builds:

- `%APPDATA%\uv\tools\kimi-cli\Lib\site-packages\agent_island_kimi_approval_shim.py`
- `%APPDATA%\uv\tools\kimi-cli\Lib\site-packages\agent_island_kimi_approval_shim.pth`

## Restore And Uninstall

Use **Settings > Restore agent configs** before uninstalling or whenever you want to remove Agent Island integrations. It:

- removes Agent Island-managed Claude hooks
- removes Agent Island-managed Codex hooks
- removes Agent Island-managed Kimi hooks
- removes legacy experimental Kimi takeover files if present
- removes the local bridge wrapper and bridge binary
- preserves user-owned hooks that do not contain Agent Island markers

The NSIS uninstaller also asks whether to run this restore path before uninstalling.

## Diagnostics Privacy

Diagnostics exports are local files. They may contain agent names, event types, working directories, request IDs, tool names, and command snippets. Do not publish diagnostics without reviewing them.
