# Proposal

## Why

Agama has a web UI and a scriptable CLI, but no guided interactive interface for a plain terminal
(serial consoles, SSH sessions, systems without a browser). The CLI already has a ratatui-based
monitor that shows progress and answers questions, so a terminal UI can be built on top of it
instead of from scratch. This change lays the foundation: the `agama tui` command, its workflow
and the screens needed to inspect a configuration, fix it and install. Later changes add the
language/keyboard, quick setup and network screens.

## What Changes

- New `agama tui` subcommand that opens a full-screen, translatable (gettext) terminal UI.
- The TUI decides which screen to show from Agama's state:
  - busy or waiting for an answer: monitor screen;
  - installation finished or failed: exit the TUI and print the status report, as
    `agama install` does;
  - idle with no product selected: a "no product selected" screen offering to edit the JSON
    configuration;
  - idle with a product selected: overview screen.
- Overview screen: header stating whether installation can start (no expected data loss,
  potential data loss, or blocked by issues), a scrollable read-only summary of the
  configuration (system, language and region, registration when relevant, authentication,
  network, storage, software) and a footer menu (Install or Issues, Configure, Quit).
- Issues screen: scrollable list of the current issues, with Back, Configure and Quit actions.
- Install screen: scrollable list of the storage actions with Confirm and Back actions;
  confirming starts the installation and shows the monitor.
- Configure menu offering "Edit JSON configuration", which works like `agama config edit` and
  returns to the TUI afterwards. Unchanged files send nothing; invalid files can be edited again
  or discarded.
- The existing monitor is turned into a reusable screen that runs inside the TUI's event loop.
  `agama monitor`, `agama install`, `agama probe` and `agama config edit` keep their current
  inline monitor and behavior.

Out of scope (later changes): language and keyboard screen and live language switching
(`tui-l10n`), quick setup (`tui-quick-setup`), network screen (`tui-network`), and reboot or
other actions after the installation finishes.

## Capabilities

### New Capabilities

- `tui-workflow`: launching `agama tui`, choosing the screen from Agama's state, moving between
  screens, delegating to the monitor while Agama is busy, and exiting.
- `tui-overview`: content and actions of the overview, issues, install and "no product selected"
  screens.
- `tui-config-editing`: editing the JSON configuration from the TUI with an external editor and
  applying the result.

### Modified Capabilities

None.

## Impact

- `rust/agama-cli`: new `tui` subcommand and module; refactor of `src/monitor/` so the monitor
  screen can be embedded in another event loop as well as run inline; `src/config.rs` editing
  helpers made reusable.
- Reads existing HTTP endpoints (`/status`, `/issues`, `/config`, `/extended_config`, `/system`,
  `/proposal`) and the WebSocket event stream. No server or API changes.
- No new crate dependencies expected (ratatui and crossterm are already used).
- New translatable strings in `rust/po`.
