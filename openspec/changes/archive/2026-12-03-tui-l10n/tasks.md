# Tasks

## 1. Language list and server facts

- [x] 1.1 Generate `rust/share/languages.json` with `web/share/update-languages.py` (same content as `web/src/languages.json`), add a `rust/share/README` line saying it is generated, and verify the two files are identical with `diff`
- [x] 1.2 Extend `.github/workflows/weblate-merge-po.yml` to write and stage `rust/share/languages.json` next to the web copy, with a comment that it is generated; verify the step with `actionlint` or by reading the resulting diff
- [x] 1.3 Add `tui/languages.rs`: embed the file with `include_str!`, parse it into a sorted `Vec<(tag, name)>`, and add `language_to_locale` (`es-ES` -> `es_ES.UTF-8`); verify with unit tests (parses, contains `en-US`, mapping cases with and without territory)
- [x] 1.4 Check against a running Agama (or the mock plus a `cargo test` in `agama-utils`/`agama-manager` if available) whether `PATCH /config {"update": {"l10n": {}}}` keeps `"l10n": {}` in `GET /config`; record the result in design.md decision 2 and pick the fallback if needed

## 2. Backend and data

- [x] 2.1 Add `configure_l10n(locale, keymap)` (`POST /api/action`) and `patch_config` use for l10n to the `Backend` trait, `HttpBackend` and `FakeBackend`; verify with app tests using the fake
- [x] 2.2 Extend `ScreenData` with `system.l10n` (locales, keymaps, current locale and keymap) and `config.l10n` presence, all lenient; verify with deserialization tests including missing fields
- [x] 2.3 Add `is_local(url)` (`localhost`, `127.*`, `::1`) and pass the result from `tui::run` to `App`; verify with unit tests for local, remote and IPv6 hosts

## 3. Workflow

- [x] 3.1 Add `ScreenKind::L10n` and the "nothing configured yet" rule to `decide()` (no product and no l10n section), keep the language screen while idle like Issues and Install; verify with new `decide()` unit tests for each scenario in the tui-workflow delta
- [x] 3.2 Fetch `/config` before the first decision in `tui::run` so the start screen uses the l10n check; verify with an app test where the fake returns no product and no l10n and the language screen is shown
- [x] 3.3 Add "Language and keyboard" before "Edit JSON configuration" in `configure_items()` and open the language screen from it; verify with an app test and an updated menu snapshot

## 4. Widgets

- [x] 4.1 Implement the multi-column language selector (column width from the longest name, columns from the width, arrow navigation, Enter/Space picks, row scrolling); verify with unit tests for layout at several widths, navigation and scrolling
- [x] 4.2 Implement the keyboard drop-down (one-line field, popup with case-insensitive filtering on description and id, Enter picks, Esc closes) and its read-only mode; verify with unit tests for filtering ("span"), picking, cancelling and read-only rendering

## 5. Language and keyboard screen

- [x] 5.1 Build the screen: explanation, language selector with the current language, keyboard selector with the current keymap, footer with Continue and Quit, Tab/Shift+Tab focus; verify with a buffer snapshot test
- [x] 5.2 Picking a language: call `configure_l10n {locale}`, `set_service_locale`, refetch data, redraw; moving the selection sends nothing; verify with app tests on the fake backend (calls recorded, no call on movement)
- [x] 5.3 Picking a keyboard (local only): call `configure_l10n {keymap}`; on remote connections no call is possible; verify with app tests for both cases
- [x] 5.4 Continue: build the l10n patch following the web UI rules (locale if offered by the product, keymap if local, empty otherwise or the fallback from 1.4), send it through `start_operation`, then `decide()`; verify with app tests for the supported-language, nothing-to-copy, no-product and product scenarios
- [x] 5.5 Mark new strings for translation and run `rust/build_pot`; verify the new messages appear in the generated pot

## 6. Integration

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test -p agama-cli`; all pass
- [x] 6.2 Drive the TUI against the mock server with the pty harness: start with no product and no l10n (language screen), pick a language (texts change), Continue (monitor, then "no product selected"), open the screen again from Configure, and check the read-only keyboard with a non-local host
- [x] 6.3 Add an entry to `rust/package/agama.changes`

## Workflow follow-up

- Verify the change and archive it after review.
