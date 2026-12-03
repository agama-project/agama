# Design

## Context

See proposal.md for motivation and specs/ for the required behavior.

Current state of `rust/agama-cli`:

- `monitor::run()` owns the whole terminal lifecycle: it enables raw mode, creates an inline
  ratatui viewport of 20 rows, runs `MonitorApp::run()` (its own loop over a crossterm
  `EventStream` task plus monitor updates), clears the area, prints a `StatusReport` and calls
  `std::process::exit(0)`. It cannot hand control back to a caller.
- `MonitorApp` already renders as a ratatui `Widget`, and question handling lives in
  `QuestionUiState`/`QuestionWidget`. The pieces needed for a screen exist, but they are tied to
  the loop and to the terminal setup.
- `agama_lib::monitor::Monitor` owns the WebSocket client, keeps an `InstallationStatus`
  (stage, tasks, progresses, issues, unanswered questions, product id and mode) up to date and
  pushes `MonitorUpdate`s over an mpsc channel. With `stop_on_idle = false` it runs for the whole
  connection.
- `config.rs` has `edit()` (temp file, `$EDITOR`, validation) and `patch_config()`, both private
  to the `config` command.
- `GET /config` returns only what the user set; `/extended_config` adds the defaults. `/proposal`
  returns `storage` as untyped JSON, with the storage actions at `storage.actions`.
- In the current manager, selecting a product starts the configuration tasks, including storage
  probing. "Idle and product selected" therefore implies "probed"; no separate flag is needed.
- An older prototype (branch `start-tui-26`) built a separate `agama-tui` crate. It is not reused
  structurally, but its overview and network rendering code may serve as a reference.

## Goals / Non-Goals

**Goals:**

- A single long-lived event loop and terminal setup for the whole `agama tui` session.
- One monitor implementation shared by the TUI and the inline commands.
- A screen structure that later changes (`tui-l10n`, `tui-quick-setup`, `tui-network`) can extend
  by adding screens and configure-menu entries, without touching the workflow core.

**Non-Goals:**

- Server or HTTP API changes.
- Mouse support, theming, or resizing beyond what ratatui does by default.
- Changing how the inline monitor looks or behaves.

## Decisions

### 1. `agama tui` is a subcommand of `agama-cli`, not a new crate

It reuses the global options, authentication, HTTP/WebSocket client construction, gettext setup
and the monitor directly. *Alternative*: a separate `agama-tui` crate as in the prototype. It
would need a shared library crate for the monitor and client helpers, and a second binary to
package, for no user-visible benefit.

### 2. The monitor becomes an embeddable screen

`src/monitor/` is split into:

- a **monitor screen** (state + rendering + key handling) built on the current `MonitorApp`
  widget and `QuestionUiState`: it receives `InstallationStatus` updates and key events, renders
  into any `Rect`, and returns an outcome (`None`, `AnswerQuestion(id, answer)`, `Quit`). It does
  not own the terminal, the WebSocket or any task;
- an **inline runner** that keeps today's behavior for `agama monitor/install/probe/config edit`:
  inline viewport of 20 rows, its own loop, status report at the end, and `stop_on_idle`
  semantics.

The `std::process::exit(0)` at the end of `monitor::run()` stays in the inline runner for now
(it works around the crossterm event task blocking shutdown) but the TUI must not need it: its
event task is cancellable (see decision 5).

*Alternative*: suspend the TUI and run the inline monitor as is (leave the alternate screen, run
`monitor::run()`, re-enter). Rejected: `exit(0)` would still have to go, the screen flashes on
every change, and there would be two terminal setups to keep in sync.

### 3. One `Monitor` connection for the whole session, as the single source of state

The TUI calls `Monitor::connect(ws, http, stop_on_idle = false)` once and keeps the receiver for
the whole session. Every `MonitorUpdate::Status` updates the TUI's `InstallationStatus`; the
workflow decision (decision 4) runs after each update. This also gives "follow external changes"
for free: work started by another client shows up as tasks/progresses or questions.

Screen data not carried in `InstallationStatus` (config, extended config, system info, proposal)
is fetched over HTTP when an idle screen is entered and re-fetched when the status goes from busy
to idle or the issues change. Every change to the configuration or proposal happens through
manager tasks, so it always produces a busy-to-idle transition.

*Alternative*: forward raw WebSocket events (`ProposalChanged`, etc.) from `Monitor`. Not needed
yet; it can be added to `MonitorUpdate` later if refetching on transitions proves insufficient.

### 4. Workflow as a pure function of state

```
fn decide(status: &InstallationStatus, current: &Screen) -> Transition
```

| Condition (checked in order)                   | Result                        |
|------------------------------------------------|-------------------------------|
| tasks or progresses non-empty                  | Monitor                       |
| any question with no answer                    | Monitor                       |
| stage is `finished` or `failed`                | Exit with status report       |
| `system_info.product_id` is `None`             | NoProduct                     |
| otherwise                                      | Overview (keep current idle   |
|                                                | screen if it is still valid)  |

"Still valid": Issues stays if there are still issues, Install stays if there are still no
issues; otherwise they fall back to Overview. Keeping `decide` free of I/O makes every scenario in
`specs/tui-workflow` testable without a terminal or a server. Later changes extend the table
(e.g. language screen when there is no `l10n` in `/config`).

### 5. Application structure and event loop

```
              +--------------------------------------------+
 crossterm -->|                                            |
 EventStream  |  mpsc<Message>  -->  App::update(msg)      |--> terminal.draw(App)
 (task)       |                       |                    |
 Monitor   -->|                       +-> decide()         |
 updates      |                       +-> HTTP fetch/patch |
 (task)       |                                            |
              +--------------------------------------------+
```

- `App` holds the current `Screen` enum (`Monitor`, `Overview`, `Issues`, `Install`, `NoProduct`),
  an optional overlay (configure menu, error/confirmation dialogs) and the shared data.
- Each screen implements rendering and key handling and returns an `Action` (e.g. `Install`,
  `OpenConfigure`, `EditJson`, `Back`, `Quit`). `App` performs actions; screens never do I/O.
- The footer is built from the actions a screen reports as available, so the shortcut list and
  key handling cannot disagree.
- The terminal input task is owned through a handle that can be **stopped and restarted** (see
  decision 6). Long HTTP calls run in spawned tasks that post their result as a `Message`, so
  the UI never blocks.
- Full-screen alternate screen + raw mode, restored on exit and on panic (a panic hook that
  restores the terminal before printing).

### 6. Running the external editor

Sequence for "Edit JSON configuration":

1. Stop the terminal input task (await its end so it no longer reads stdin).
2. Leave the alternate screen, disable raw mode, show the cursor.
3. Run the editor on a temp file with `GET /config` pretty-printed (reusing `edit()` logic from
   `config.rs`, made public and split so that it returns the edited text and lets the caller
   handle validation errors).
4. Re-enter the alternate screen and raw mode, restart the input task, force a full redraw.
5. If the text is unchanged (compare parsed JSON values, so whitespace-only edits count as
   unchanged) or the editor failed: send nothing. If invalid: show a dialog with the error and
   "Edit again" (reopen with the user's text) / "Discard". Otherwise patch the config like
   `patch_config()` and let the monitor take over via the status updates.

The editor selection (`EDITOR`, falling back to `/usr/bin/vi`) is the same as `config edit`.

### 7. Overview data and destructive-action rule

Small read-only serde types, kept in the TUI module like the monitor's `MinimalProduct`, read
only the fields the summary needs from `/extended_config`, `/system` and `/proposal`. Unknown
fields are ignored so newer servers do not break the TUI (API-COMPATIBILITY-POLICY.md).

Summary content mirrors the web UI overview sections. "Potential data loss" follows the web UI's
`use-destructive-actions.ts`: any storage action with `delete: true` that is not a Btrfs
subvolume action (`subvol: false`) counts. Resizes do not. The registration section is shown only
when the selected product declares registration support.

### 8. Install confirmation

Confirm re-reads issues and stage via `ManagerHTTPClient` (as `agama install` does) right before
calling `install()`. If issues exist, it goes back to the overview instead. The monitor then
takes over through the normal status updates.

## Risks / Trade-offs

- [Monitor refactor changes the inline commands' look or behavior] → keep the inline runner's
  layout and status report code paths, and add rendering tests with ratatui's `TestBackend` for
  the monitor widget before and after the split.
- [Editor and TUI both reading stdin] → input task is stopped and awaited before the editor
  starts; covered by a manual test on a real terminal and on a serial console.
- [Summary types drift from the server's JSON] → deserialize leniently (optional fields,
  `#[serde(default)]`), show "unknown" rather than failing the whole overview.
- [Refetch on busy-to-idle misses a change that happens without tasks] → acceptable for now;
  the fallback is adding raw events to `MonitorUpdate` (decision 3).
- [Small terminals (80x24 serial consoles)] → layouts must fit 80x24; the summary and lists
  scroll; tested with `TestBackend` at that size.
- [Remote use via `--host`] → works like other CLI commands. No keyboard-related behavior in this
  change; the remote keyboard question belongs to `tui-l10n`.

## Migration Plan

Additive: a new subcommand. The monitor refactor ships in the same change; rollback is reverting
the change. No configuration or packaging changes.

## Open Questions

- Exact wording and content of each overview summary section; settle while implementing, using
  the web UI summaries as the reference.
- Whether `agama monitor` should later run the full-screen monitor screen too; not needed now.
