# Proposal

## Why

Before choosing a product, users of the TUI need to know whether the installer is connected: a
missing network breaks registration and repositories. Today the TUI only summarizes the proposed
connections in the overview, which is not shown before a product is selected. The plan
(`agama-tui1.md`) asks for a network screen and, as a first step, a read-only one like the network
page of PR#4337.

## What Changes

- New read-only network screen showing how the installer is connected:
  - the connectivity state of the installer;
  - the connections with their state and IPv4 method, and, for the selected one, its device
    (type and speed), IPv4/IPv6 methods, the addresses in use, gateway and DNS servers;
  - the visible Wi-Fi networks with their signal strength and security;
  - a note that changes are made by editing the JSON configuration or in the web interface.
- "Configure network" in the footer of the language and keyboard screen and of the quick setup
  screen, and "Network" in the configure menu.
- Back (Esc) returns to the screen the network screen was opened from, keeping its state (the
  quick setup values entered so far). The footer also offers "Edit JSON configuration" and Quit.
- The network screen stays displayed while Agama is idle, and is displayed again after the
  monitor when Agama gets busy on its own.

Out of scope: changing connections (DHCP or static addresses), joining Wi-Fi networks, adding or
removing connections, details of bonds and bridges beyond their name and type, and filters.

## Capabilities

### New Capabilities

- `tui-network`: the read-only network screen, what it shows and how it is opened and left.

### Modified Capabilities

- `tui-overview`: the configure menu offers "Network".
- `tui-l10n`: the language and keyboard screen footer offers "Configure network".
- `tui-quick-setup`: the quick setup screen footer offers "Configure network".

## Impact

- `rust/agama-cli/src/tui/`: new network screen and data (network section of `GET /api/system`),
  footer and configure menu entries, workflow updates to keep and return to the screen.
- Uses the existing `GET /api/system` endpoint (`network.connections`, `network.devices`,
  `network.accessPoints`, `network.state`). No server changes.
- New translatable strings in `rust/po`.
