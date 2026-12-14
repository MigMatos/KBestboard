# Optional Claude Code indicator

`kbestboard-claude.exe` is an opt-in plugin bridge. It shows activity/attention and reported usage limits on six reserved numpad keys of the tested B94 layout. It never receives global keyboard ownership; enable it under each profile's plugin policy after approving its separate consent request.

Run `kbestboard-claude.exe install` only if you want this integration. It copies the bridge into `%LOCALAPPDATA%\K500Studio\claude`, backs up and updates the current user's `.claude/settings.json` hooks, and adds its status line only when a custom one is not already present. The legacy state-directory name remains for existing integration compatibility; no assistant settings directory is distributed or committed.

`kbestboard-claude.exe uninstall` removes its hooks/status line with another backup. It does not install a service, enable Windows startup globally, or change other applications' profiles. Runtime state stays local. Do not publish those files/logs.

The bridge uses keys 16, 33, 50, 53, 92 and 93 on the reference numpad. `+` indicates working/attention, four keys show remaining reported quota and the last indicates reset time. Usage-limit data may be unavailable depending on Claude Code's own emitted payload; the bridge does not scrape credentials or claim a plan entitlement. For other geometries, query layout capabilities and provide a new key mapping instead of assuming this numpad.

Claude/Claude Code are Anthropic products; this project is not endorsed by Anthropic. Attribution for the imported bridge and subsequent maintenance is in CREDITS.md.
