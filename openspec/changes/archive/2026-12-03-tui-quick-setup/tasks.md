# Tasks

## 1. Server facts

- [x] 1.1 Check against a running Agama (or the storage service tests) that, with a product and no storage section in `/config`, `GET /extended_config` returns the generated storage (`drives[0].search` set to a disk name, `<existing>` entry per the product's space policy, LVM shape for LVM products); record the result in design.md decision 1 and adjust the fallback if needed

## 2. Data

- [x] 2.1 Extend `data.rs`: products with `description`, `modes` and `licenses`; `l10n.timezones`; `storage.devices` and `storage.candidateDrives`; the user config's `product`, `user`, `root` and `storage`; verify with lenient deserialization tests (missing and unknown fields)
- [x] 2.2 Add disk helpers: candidate disks resolved from sids, label "name - size, systems", systems found on a disk and its partitions, empty-disk check; verify with unit tests (disk with Windows, empty disk, unknown sid)
- [x] 2.3 Add `fetch_license(id)` to the `Backend` trait (`GET /licenses/{id}`), plus `put_config` and the fake implementations; verify with app tests on the fake backend

## 3. Storage and settings builders

- [x] 3.1 Implement the storage rewrite (decision 1): set `drives[0].search`, replace or insert the `<existing>` entry for delete/resize, keep LVM and `generate`; verify with unit tests for the plain and LVM shapes, empty disk (always delete) and a missing `<existing>` entry
- [x] 3.2 Implement the storage recognition for reopening (quick setup shape → disk + choice, anything else → custom with its disk names); verify with unit tests (no storage, one disk delete/resize, two disks, md RAID, extra partitions)
- [x] 3.3 Implement the step A body builder (product/mode when set or changed, `l10n.timezone`, chosen account or kept accounts, PUT body on product change with the current `l10n`); verify with unit tests for new install, reopen without changes, product change, each authentication option
- [x] 3.4 Implement the validations with the messages of design decision 6 (missing product/mode/disk/content choice/authentication, license not accepted, empty name/username/password, passwords not matching); verify with unit tests for each message

## 4. Form widgets

- [x] 4.1 Implement `TextInput` (editing keys, masked variant) and verify with unit tests (typing, backspace, cursor movement, masked rendering)
- [x] 4.2 Implement `RadioGroup` and `Checkbox` and verify with unit tests (Left/Right selection, Space toggle, focused rendering)
- [x] 4.3 Implement the form focus model (visible fields from the current values, Tab/Shift+Tab/Up/Down, scrolling to the focused field); verify with unit tests where choosing "Administrator user" adds its inputs to the focus order and a small area scrolls to the focused field

## 5. Quick setup screen

- [x] 5.1 Build the quick setup state and view: product (drop-down, modes, license lines), disk (drop-down, content choice, deletion text), authentication (options and inputs), location (filterable drop-down), missing-values note, footer Continue / Edit JSON configuration / Quit; initial values for a new installation (single product or disk preselected, server time zone); verify with buffer tests of a new installation at 80x24
- [x] 5.2 License popup: Enter on a license line fetches and displays the text in a scrollable popup, Esc closes it; verify with an app test on the fake backend
- [x] 5.3 Reopened state: start from the current settings, custom storage and kept accounts as one-line summaries, Esc goes back to the overview; verify with app tests for the reopen scenarios of the tui-quick-setup spec
- [x] 5.4 Continue: validate, show the product change confirmation when needed, send step A (PATCH or PUT) through `start_operation`, then step B when Agama reports the product, then the overview; on errors return to quick setup with the values and the error; verify with app tests for new installation, keep existing data, product change (confirm and back) and a failing request
- [x] 5.5 Footer shortcuts are ignored while a text input has the focus (typed instead), Ctrl+C still quits, `E` opens the editor otherwise; verify with app tests
- [x] 5.6 Mark new strings for translation and run `rust/build_pot`; verify the new messages appear in the generated pot

## 6. Workflow

- [x] 6.1 Replace `ScreenKind::NoProduct` with `ScreenKind::QuickSetup` in `decide()` (no product and l10n configured; kept while idle) and remove the "no product" screen code and tests; verify with updated `decide()` and app tests (start without product, issues changing while on quick setup, language screen Continue without product)
- [x] 6.2 Add "Quick setup" first in the configure menu, opening the reopened state; verify with an app test and the menu rendering test
- [x] 6.3 Return to the language or quick setup screen after the monitor when Agama got busy on its own (e.g. picking a language with a product selected), keeping its state; verify with app tests and a pty scenario where the mock gets busy after `configureL10n`

## 7. Integration

- [x] 7.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test -p agama-cli`; all pass
- [x] 7.2 Extend the mock server and drive the TUI in a pty: new installation (product with license, disk, root password, time zone) sending config then storage and landing on the overview; missing-values note; reopening from Configure with a custom storage kept; existing scenarios still pass
- [x] 7.3 Add an entry to `rust/package/agama.changes`

## Workflow follow-up

- Verify the change and archive it after review.
