# Tasks

## 1. Monitor screen refactor

- [x] 1.1 Add `TestBackend` rendering tests for the current monitor widget (progress, issues and question states) and verify they pass on the unmodified code
- [x] 1.2 Extract a monitor screen (state, render into a `Rect`, key handling returning an outcome) from `MonitorApp` with no terminal, WebSocket or task ownership; verify the 1.1 tests pass unchanged against it
- [x] 1.3 Rebuild the inline runner (`monitor::run`) on top of the monitor screen, keeping the 20-row viewport, `stop_on_idle`, headless mode and final status report; verify `cargo test -p agama-cli` passes and `agama monitor`, `agama probe` and `agama config edit` behave as before against a running service
- [x] 1.4 Add unit tests for question answering through the monitor screen outcome and verify they pass

## 2. TUI skeleton and workflow

- [x] 2.1 Add the `tui` subcommand (translatable help text) and a `tui` module wired into `run_command`; verify `agama tui --help` shows it
- [x] 2.2 Implement terminal setup and teardown (alternate screen, raw mode, panic hook restoring the terminal) and the "terminal required" check; verify `agama tui > out.txt` prints the error and exits non-zero, and quitting restores the terminal
- [x] 2.3 Implement the event loop: messages from a stoppable crossterm input task, the session-long `Monitor` connection and background HTTP results; verify Ctrl+C exits cleanly without `process::exit`
- [x] 2.4 Implement the pure `decide()` function (design decision 4) with unit tests for every scenario of "Choose the screen from Agama's state" and for the "keep current idle screen if still valid" rules; verify the tests pass
- [x] 2.5 Embed the monitor screen and switch screens on status updates, sending question answers; verify manually that probing from another terminal (`agama probe`) switches the TUI to the monitor and back
- [x] 2.6 On `finished`/`failed` exit the TUI and print the status report; on disconnection exit with the "connection was closed" error; verify both with unit tests of the exit path and manually by stopping the service
- [x] 2.7 Implement the footer (built from each screen's available actions) and the configure menu overlay with Esc to dismiss; verify with `TestBackend` tests that unavailable actions are neither shown nor triggered

## 3. Idle screens

- [x] 3.1 Add lenient read-only serde types for the summary data (`/extended_config`, `/system`, `/proposal` storage actions) with unit tests deserializing sample JSON that contains unknown and missing fields; verify the tests pass
- [x] 3.2 Implement data fetching on entering an idle screen and on busy-to-idle and issues-changed transitions; verify with unit tests on the transition logic
- [x] 3.3 Implement the overview header with the data-loss rule (`delete && !subvol`) and unit tests for the three header states; verify the tests pass
- [x] 3.4 Implement the overview summary sections (system, language and region, registration when relevant, authentication, network, storage, software) based on the web UI summaries, with scrolling; verify with `TestBackend` snapshots at 80x24 and a larger size
- [x] 3.5 Implement the issues screen (title, scrollable list with scope and description, Back/Configure/Quit, return to overview when issues disappear); verify with `TestBackend` tests
- [x] 3.6 Implement the install screen (header, scrollable storage actions with destructive ones marked, Confirm/Back) and confirmation re-checking issues and stage before `install()`; verify with tests that issues block the start and manually that confirming starts the installation and shows the monitor
- [x] 3.7 Implement the "no product selected" screen with "Edit JSON configuration" and Quit; verify with a `TestBackend` test and manually on a fresh system

## 4. JSON configuration editing

- [x] 4.1 Make the editing helpers in `config.rs` reusable (editor selection, edit returning the text, validation and patch callable separately) without changing `agama config edit`; verify `cargo test -p agama-cli` passes and `agama config edit` works as before
- [x] 4.2 Implement suspend/resume around the editor (stop and await the input task, leave and re-enter the alternate screen, full redraw); verify manually with vi and nano that no keystrokes are lost on a local terminal and over SSH
- [x] 4.3 Implement the outcomes: unchanged (compared as parsed JSON) or editor failure sends nothing, valid changes are patched and the monitor takes over, invalid text opens the "Edit again / Discard" dialog keeping the user's text, a missing editor shows an error; verify with unit tests of the outcome handling and a manual run of each case

## 5. Translations, docs and integration

- [x] 5.1 Mark every TUI string for translation with `TRANSLATORS` comments and regenerate the template with `rust/build_pot`; verify the new strings appear in the generated `.pot` file
- [x] 5.2 Add a `rust/package/agama.changes` entry describing `agama tui`; verify the entry is present
- [x] 5.3 End-to-end check against a real Agama instance: start on a fresh system, select a product via the JSON editor, review overview and issues, fix issues, install; verify every `tui-workflow`, `tui-overview` and `tui-config-editing` scenario has been exercised by a test or this run
- [x] 5.4 Run `cargo fmt --check`, `cargo clippy` and `cargo test` for the workspace and verify they pass
