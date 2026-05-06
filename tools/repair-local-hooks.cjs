const fs = require("fs");
const path = require("path");

const home = process.env.USERPROFILE;
const local = process.env.LOCALAPPDATA;

if (!home || !local) {
  throw new Error("USERPROFILE or LOCALAPPDATA is missing");
}

const wrapper = path.join(local, "AgentIsland", "bin", "agent-island-hook.cmd");
const wrapperBody = `@echo off
REM Agent Island hook wrapper
setlocal enabledelayedexpansion
set "SOURCE=%~1"
set "EVENT=%~2"
set "BRIDGE=%LOCALAPPDATA%\\AgentIsland\\bin\\agent-island-bridge.exe"
set "LOGFILE=%TEMP%\\agent-island-events.log"
set "TMPIN=%TEMP%\\agent-island-hook-%RANDOM%-%RANDOM%.json"

more > "%TMPIN%"
for %%A in ("%TMPIN%") do if %%~zA==0 echo {} > "%TMPIN%"

"%BRIDGE%" --source "%SOURCE%" --event "%EVENT%" < "%TMPIN%" > "%TMPIN%.out" 2> "%TMPIN%.err"
set "EXITCODE=%ERRORLEVEL%"

type "%TMPIN%.out"
type "%TMPIN%.out" >> "%LOGFILE%"
type "%TMPIN%.err" >> "%LOGFILE%"
echo [%DATE% %TIME%] hook: source=%SOURCE% event=%EVENT% exit=%EXITCODE% >> "%LOGFILE%"

del "%TMPIN%" >nul 2>nul
del "%TMPIN%.out" >nul 2>nul
del "%TMPIN%.err" >nul 2>nul
exit /b %EXITCODE%
`;

function hookCommand(source, event) {
  return `cmd.exe /d /q /s /c ""${wrapper}" ${source} ${event}"`;
}

function backup(file) {
  if (!fs.existsSync(file)) {
    return null;
  }
  const stamp = new Date().toISOString().replace(/[-:.TZ]/g, "").slice(0, 14);
  const backupFile = `${file}.agent-island.backup.${stamp}`;
  fs.copyFileSync(file, backupFile);
  return backupFile;
}

function managedGroup(group, source) {
  return Array.isArray(group?.hooks) && group.hooks.some((hook) => {
    const command = typeof hook?.command === "string" ? hook.command : "";
    return command.includes("agent-island-hook.cmd") && command.includes(` ${source} `);
  });
}

function updateJsonHooks(file, source, events) {
  if (!fs.existsSync(file)) {
    return { file, status: "missing" };
  }

  const raw = fs.readFileSync(file, "utf8").replace(/^\uFEFF/, "");
  const data = raw.trim() ? JSON.parse(raw) : {};
  if (!data.hooks || typeof data.hooks !== "object" || Array.isArray(data.hooks)) {
    data.hooks = {};
  }

  let removed = 0;
  for (const event of events) {
    const current = Array.isArray(data.hooks[event]) ? data.hooks[event] : [];
    const kept = current.filter((group) => !managedGroup(group, source));
    removed += current.length - kept.length;
    kept.push({ hooks: [{ type: "command", command: hookCommand(source, event) }] });
    data.hooks[event] = kept;
  }

  const backupFile = backup(file);
  fs.writeFileSync(file, `${JSON.stringify(data, null, 2)}\n`, "utf8");
  return { file, status: "updated", removed, added: events.length, backup: backupFile };
}

fs.mkdirSync(path.dirname(wrapper), { recursive: true });
if (!fs.existsSync(wrapper) || fs.readFileSync(wrapper, "utf8") !== wrapperBody) {
  backup(wrapper);
  fs.writeFileSync(wrapper, wrapperBody, "utf8");
}

const claudeEvents = [
  "SessionStart",
  "UserPromptSubmit",
  "PreToolUse",
  "PermissionRequest",
  "PostToolUse",
  "Stop",
  "StopFailure",
  "Notification",
  "SubagentStart",
  "SubagentStop",
  "PreCompact",
  "PostCompact",
  "SessionEnd",
];
const codexEvents = ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];

const results = [
  updateJsonHooks(path.join(home, ".claude", "settings.json"), "claude", claudeEvents),
  updateJsonHooks(path.join(home, ".codex", "hooks.json"), "codex", codexEvents),
];

console.log(JSON.stringify({ wrapper, results }, null, 2));
