# Agent Icon Catalog

Agent Island currently supports `codex`, `claude`, and `kimi` events. The icon system also includes dormant assets for likely future coding-agent integrations so UI work does not need to be redesigned when protocol support is added.

## Active Icons

- `windows`: Agent Island default overview state.
- `codex`: Codex sessions and approval reminders.
- `claude`: Claude Code sessions and approval requests.
- `kimi`: Kimi sessions and approval reminders.

## Future Icon Assets

These icons are present in `src/assets/icons/` and registered in `src/ui/AgentIcon.tsx`, but they are not shown in the app until matching agent protocol support is implemented.

- `gemini`: Gemini CLI style.
- `copilot`: GitHub Copilot coding agent style.
- `cursor`: Cursor-style coding assistant.
- `qwen`: Qwen Code style.
- `opencode`: OpenCode style.
- `aider`: Aider pair-programming style.

## Design Rule

Icons should remain identity markers, not the main visual surface. The island container should stay subdued; use the richer icon assets at small sizes and keep row backgrounds low-saturation.
