# Proposal

## Why

The network screen from `tui-network` only shows how the installer is connected. When the network
does not work out of the box (no DHCP, a static address required, only Wi-Fi available), console
and SSH users have to edit the JSON configuration by hand. The plan (`agama-tui1.md`) asks the
network screen for "assigning a dynamic or static IP to any existing network connection and
connecting to a WiFi network".

## What Changes

- Edit an existing connection from the network screen, with the choices of the web UI: IPv4 and
  IPv6 modes (Automatic, Automatic + manual, Manual, Disabled), addresses, gateways, DNS servers
  and search domains. Invalid values are listed and nothing is sent until they are fixed.
- Connect to a visible Wi-Fi network from the network screen, with its security preset from the
  network and a masked password; a warning for networks without protection.
- Before changing the connection the TUI is using to reach a remote installer, a confirmation warns
  that the session may be cut.
- After sending, the monitor is displayed while Agama applies the change and the network screen
  comes back with the new state.
- The network screen lets the user move between the connections and the Wi-Fi networks, and it no
  longer says it is read-only.

Out of scope: adding or deleting connections (other than joining a Wi-Fi network), bonds, bridges
and VLANs (and their ports), device binding, the "installation only" setting, hidden Wi-Fi
networks and enterprise (802.1X) Wi-Fi security.

## Capabilities

### New Capabilities

- `tui-network-config`: editing connections and joining Wi-Fi networks from the TUI network
  screen, and how the changes are sent.

### Modified Capabilities

- `tui-network`: the screen offers editing and connecting, lets the user select a Wi-Fi network,
  and no longer says it is read-only.

## Impact

- `rust/agama-cli/src/tui/`: connection and Wi-Fi forms, network screen keys and footer,
  sending the network configuration, SSH warning.
- Uses existing endpoints: `GET /api/extended_config` (complete connection definitions),
  `GET /api/config` and `PATCH /api/config`. No server changes.
- New translatable strings in `rust/po`.
