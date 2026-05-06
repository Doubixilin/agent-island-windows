# Release Packaging Checklist

Use this checklist before publishing a public Agent Island build.

## Build

```powershell
npm install
npm run verify
npm run build
```

Expected installer output:

```text
src-tauri/target/release/bundle/nsis/
```

## Manual Smoke Test

1. Install the generated NSIS package.
2. Confirm Agent Island starts as a tray-resident floating window and does not create a normal taskbar button.
3. Install or repair Claude Code hooks.
4. Trigger a Claude Code approval and confirm Agent Island can Allow / Deny it.
5. Close Agent Island and trigger another Claude Code approval; Claude Code should fall back to its native prompt instead of being denied.
6. Install or repair Kimi hooks and confirm status monitoring/reminders only. Kimi approvals must still be approved in the Kimi terminal/window.
7. Install or repair Codex hooks and confirm status observation/reminders only. Codex approvals must still be approved in Codex.
8. Run Settings > Restore agent configs and confirm managed hooks/runtime files are removed.

## Release Notes Must Say

- This is an unofficial project.
- Claude Code is the only direct approval target in the public build.
- Kimi and Codex are monitoring/reminder-only.
- Kimi approval takeover was intentionally excluded from the public build because the working route required a runtime Python shim/monkey patch.
- Codex direct approval is intentionally excluded because there is no stable public approval API to target.
- Agent updates may break hook detection.
- Install/Repair writes local hook config entries and local bridge runtime files.
- Restore/uninstaller can clean up Agent Island-managed integrations.

## Do Not Publish

- Local diagnostics exports.
- User AppData configs.
- Personal screenshots that reveal project paths, tokens, private prompts, or customer data.
- Build artifacts outside the release package.
