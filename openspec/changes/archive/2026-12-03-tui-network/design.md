# Design

## Context

See proposal.md for motivation and specs/ for the required behavior. This builds on the TUI from
`tui-foundation`, `tui-l10n` and `tui-quick-setup` (`rust/agama-cli/src/tui/`).

The reference is the network page of PR#4337 (`start-tui-26`, `rust/agama-tui/src/ui/network_page.rs`):
a list of the connections from `GET /system` (`network.connections`) and, for the selected one,
its state, IPv4 method, addresses, DNS servers and gateway.

`GET /api/system` → `network` (agama-utils `network::SystemInfo`, camelCase):

```
connections[]  { id, interface?, wireless?{ssid,...}, bond?, bridge?, vlan?,
                 method4?, method6?, gateway4?, gateway6?, addresses[], nameservers[],
                 state: "activating"|"activated"|"deactivating"|"deactivated"|"unknown" }
devices[]      { name, type: "ethernet"|"wireless"|"bond"|"vlan"|"bridge"|"loopback"|"dummy",
                 macAddress, ipConfig?{ method4, method6, addresses[], nameservers[],
                 gateway4, gateway6 }, connection? (connection id), state, speed?, carrier? }
accessPoints[] { device, ssid, hwAddress, strength (0-100), flags, rsnFlags, wpaFlags }
state          { connectivity?: "unknown"|"none"|"portal"|"limited"|"full", ... }
```

## Goals / Non-Goals

**Goals:**

- Same information as PR#4337, plus the addresses actually in use and the Wi-Fi networks.
- Reuse the screen machinery (footer actions, kept-while-idle, back after the monitor).

**Non-Goals:**

- Any request that changes the network; a dedicated network endpoint.

## Decisions

### 1. Data

`ScreenData.system` gains a lenient `network` section (`connections`, `devices`, `accessPoints`,
`state.connectivity`), deserialized like the rest of `data.rs`. Unknown enum values become
"unknown" instead of failing the whole data load. Besides the existing data fetches (after busy
periods and issue changes), the data is read again every 5 seconds while the network screen is
displayed (also while the monitor shows over it), because the monitor ignores the network events:
otherwise a cable plugged in or a connection coming up would not show. Found while verifying.

### 2. What is displayed

```
 Network of the installer (read-only). To change it, edit the JSON         Connectivity: Full
 configuration or use the web interface.
 Connections                        | eth0
 > eth0        Connected     Auto   |  Device     enp1s0 - Ethernet, 1000 Mb/s
   static-lan  Disconnected  Manual |  IPv4       Automatic (DHCP)   IPv6  Automatic
                                    |  Addresses  192.168.122.10/24, fe80::1/64
 Wi-Fi networks                     |  Gateway    192.168.122.1
   HomeNet     80%  WPA2            |  DNS        192.168.122.1
 [Esc] Back  [E] Edit JSON configuration  [Q] Quit
```

- Connection state: activated → "Connected", activating → "Connecting", deactivating →
  "Disconnecting", otherwise "Disconnected".
- Method labels: `auto` → "Automatic (DHCP)" ("Auto" in the list), `manual` → "Manual",
  `disabled` → "Disabled", missing → "Not set"; IPv6 adds `linkLocal`/`ignore` labels.
- Device: the device whose `connection` is the connection id (else none: "Not in use").
  Type and speed come from the device.
- Addresses, gateway and DNS: from the device's `ipConfig` (what is in use, including DHCP
  results); for a connection without a device, from the connection itself (configured values).
- Wi-Fi: access points grouped by SSID (keep the strongest), sorted by strength, hidden SSIDs
  skipped. Security as the web UI's `securityFromFlags`: privacy flag without WPA flags → WEP,
  `wpaFlags` → WPA, `rsnFlags` → WPA2, none → "Open".
- Layout: list and details side by side when the width allows (at least 80 columns), otherwise
  stacked; each column scrolls the list to keep the selection visible.

### 3. Navigation

- `ScreenKind::Network`. The app remembers the screen it was opened from (`network_origin`):
  language, quick setup or overview. Back returns to it without resetting it (quick setup keeps
  its state, as with the monitor; the language screen is not reset).
- `decide()` keeps the network screen while idle, like the language and quick setup screens, and
  the "back after the monitor" logic from `tui-quick-setup` (resume screen) includes it.
- The selection is kept by connection id when the data is refreshed.
- Actions: `Action::Network` ("Configure network" in footers, "Network" in the menu, key `N`).
  In the quick setup footer, `N` is typed while a text input has the focus, like the other
  shortcuts.
- While quick setup is still loading its data, "Configure network" and "Edit JSON
  configuration" already work (they do not need the form), not only Quit.

## Risks / Trade-offs

- [The read-only screen cannot fix a broken network] → it points to the JSON editor (available on
  the same footer) and the web interface; editing comes in a later change (scopes B and C).
- [Reading all the data every 5 seconds while the screen is displayed] → only on that screen and
  only while Agama is idle; a network-only fetch can replace it if it proves too heavy.
