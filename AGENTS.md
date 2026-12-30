# AGENTS.md

## Language

- Use English only for everything in this project: code, identifiers, code comments,
  UI text, error messages, log output, CLI help, tests, documentation, and commit messages.

## UI

- Keep the design simple.
- Do not add explanatory text, such as "Press button B and X becomes Y". Labels
  and controls should speak for themselves.
- Only where an explanation is truly needed, keep it short.

## System changes

Always ask the user for permission BEFORE making any change that affects the system
outside this project directory, and wait for a clear "yes". This includes:

- Anything that requires `sudo`
- System settings, preferences (`defaults write`), and system files
- LaunchAgents, LaunchDaemons, login items, and `launchctl` operations
- Stopping, killing, disabling, or replacing macOS processes or services
  (for example, `ptpcameradaemon`)
- Installing, updating, or removing software or tools, including global or user-level installs
- Editing files in the home directory, such as shell configuration or global tool config

When asking, explain:

1. What will be changed (the exact command or file)
2. Why it is needed
3. What it affects
4. How to undo it

Permission covers only that one change. Ask again for the next one.
If the user says no, do not work around it; propose an alternative or stop.
