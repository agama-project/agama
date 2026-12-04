# Tasks

## 1. Data

- [x] 1.1 Extend `data.rs` with the lenient `network` section of `/system` (connections with state, methods, gateways, addresses, DNS, interface and wireless SSID; devices with type, `ipConfig`, `connection`, speed; access points; connectivity), unknown enum values mapped to "unknown"; verify with deserialization tests (full sample, missing fields, unknown values)
- [x] 1.2 Add the display helpers of design decision 2: state and method labels, device of a connection, addresses/gateway/DNS in use (device first, connection otherwise), Wi-Fi networks grouped by SSID, sorted by strength, hidden SSIDs skipped, security from the flags; verify with unit tests (DHCP connection with device, connection without device, WEP/WPA/WPA2/open, duplicated SSID)

## 2. Network screen

- [x] 2.1 Implement the network screen view (note, connectivity, connections list with selection, details, Wi-Fi networks, "No connections" message, side by side from 80 columns and stacked below) and its footer (Back, Edit JSON configuration, Quit); verify with render tests at 80x24 and a narrow width
- [x] 2.2 Handle the keys: Up/Down move the selection (scrolling the list), Esc back, `E` edit, `Q` quit; keep the selection by connection id when the data is refreshed; verify with unit tests

## 3. Navigation

- [x] 3.1 Add `ScreenKind::Network` and `Action::Network` ("Configure network" / "Network", key `N`) to the language and quick setup footers and the configure menu (after "Language and keyboard"); verify with render tests of both footers and the menu
- [x] 3.2 Remember the origin screen and return to it on Back without resetting it (quick setup values and language choices kept); verify with app tests from the language screen, quick setup (values kept) and the overview menu
- [x] 3.3 Keep the network screen while idle in `decide()` and include it in the return after the monitor when Agama gets busy on its own; verify with `decide()` and app tests (issues changing, busy period)
- [x] 3.4 In quick setup, `N` is typed while a text input has the focus; verify with an app test
- [x] 3.5 Read the data again every 5 seconds while the network screen is displayed (Agama does not report network changes to the TUI), stopping once it is left; verify with an app test and a pty scenario where a connection comes up while the screen is displayed

## 4. Integration

- [x] 4.1 Run `rust/build_pot` and check the new messages and their translator comments in the generated pot
- [x] 4.2 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test -p agama-cli`; all pass
- [x] 4.3 Extend the mock server with a network section (wired DHCP connection with device, disconnected static connection, two access points) and drive the TUI in a pty: open from quick setup and back with values kept, open from the configure menu, move the selection; existing scenarios still pass
- [x] 4.4 Add a bullet to `rust/package/agama.changes`
