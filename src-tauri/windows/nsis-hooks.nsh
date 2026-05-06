!macro NSIS_HOOK_PREUNINSTALL
  MessageBox MB_YESNO|MB_ICONQUESTION "Agent Island may have installed managed hooks in Claude Code, Codex, and Kimi Code configs. Restore Agent Island-managed integrations before uninstalling? This preserves user-owned hooks that do not contain the Agent Island marker." IDNO agent_island_restore_skip
    ExecWait '"$INSTDIR\Agent Island.exe" --restore-integrations' $0
    IntCmp $0 0 agent_island_restore_done agent_island_restore_warn agent_island_restore_warn
    agent_island_restore_warn:
      MessageBox MB_ICONEXCLAMATION "Agent Island tried to restore managed integrations, but one or more cleanup steps reported a warning. If needed, reinstall Agent Island and use Settings > Restore agent configs, or remove the managed hook entries manually."
    agent_island_restore_done:
  agent_island_restore_skip:
!macroend
