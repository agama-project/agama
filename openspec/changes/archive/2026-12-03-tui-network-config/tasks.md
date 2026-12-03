# Tasks

## 1. Request building

- [x] 1.1 Implement in `network_config.rs` the form values of a connection (modes inferred from method and addresses, addresses split by family, gateways, DNS) and applying them back to its JSON definition keeping unknown fields; verify with unit tests (DHCP, static, automatic + manual, disabled IPv6, unknown fields kept)
- [x] 1.2 Implement the validations (IPv4/IPv6 addresses with or without prefix, gateways, DNS servers, search domains, manual mode without addresses, missing Wi-Fi password) and the default prefixes; verify with unit tests for each message and prefix class
- [x] 1.3 Implement the Wi-Fi entry (new or updating an existing connection with that SSID, security preset from the flags) and the network update (replace by id or append in the configured connections); verify with unit tests
- [x] 1.4 Detect the connections that cannot be edited (bonds, bridges, ports); verify with unit tests

## 2. Forms

- [x] 2.1 Implement the connection form state and view (radio modes, comma-separated inputs shown only for manual modes, problems list, scrolling, Accept/Cancel footer); verify with render and key tests
- [x] 2.2 Implement the Wi-Fi form state and view (fixed name, security radio, masked password only for WPA, warning without protection, Connect/Cancel footer); verify with render and key tests

## 3. Network screen

- [x] 3.1 Add the Wi-Fi selection (Tab between lists, arrows within), Enter to edit or connect, the message for non-editable connections, the new footer and header; verify with render and key tests
- [x] 3.2 Add `fetch_network_configs` (extended and user configuration) to the `Backend` and the fake one, send the patch through `start_operation`, come back to the network screen afterwards, keep the form with an error message on failure; verify with app tests (edit applied, Wi-Fi joined, rejected change, cancel sends nothing)
- [x] 3.3 Resolve the `--host` address and ask for confirmation before changing the connection in use remotely; verify with app tests (remote in use: confirm and back; local: no dialog)

## 4. Integration

- [x] 4.1 Run `rust/build_pot` and check the new messages and their translator comments
- [x] 4.2 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test -p agama-cli`; all pass
- [x] 4.3 Extend the mock server (`/extended_config` network section, applying network patches to its connections) and drive the TUI in a pty: switch eth0 to a static address, join HomeNet with a password, cancel, invalid address; existing scenarios still pass
- [x] 4.4 Add a bullet to `rust/package/agama.changes`
