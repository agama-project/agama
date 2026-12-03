# tui-network Specification

## Purpose

Defines the read-only TUI network screen: what it shows about how the installer is connected,
and how it is opened and left.

## Requirements

### Requirement: Network screen
The network screen SHALL display the connectivity state of the installer, its network
connections, the details of the selected connection and the visible Wi-Fi networks. Its footer
SHALL offer editing the selected connection or connecting to the selected Wi-Fi network, moving
between the connections and the Wi-Fi networks, Back, "Edit JSON configuration" and Quit.

#### Scenario: Screen contents
- **WHEN** the network screen is displayed for an installer with a wired connection "eth0" and a
  visible Wi-Fi network "HomeNet"
- **THEN** it shows the connectivity state, "eth0" in the connections, the details of "eth0",
  "HomeNet" in the Wi-Fi networks, and the edit, Back, "Edit JSON configuration" and Quit actions

#### Scenario: Editing the JSON configuration
- **WHEN** the user selects "Edit JSON configuration" on the network screen
- **THEN** the configuration is opened in the external editor, as from the configure menu

### Requirement: Connections
The connections list SHALL show each connection with its name, its state (such as connected or
disconnected) and its IPv4 method (automatic or manual). The user SHALL be able to select a
connection with the arrow keys; the first one SHALL be selected initially.

#### Scenario: Several connections
- **WHEN** the installer has the connections "eth0" (connected, automatic) and "static-lan"
  (disconnected, manual)
- **THEN** both are listed with their state and method, and "eth0" is selected

#### Scenario: Moving the selection
- **WHEN** the user presses Down on the network screen
- **THEN** the next connection is selected and its details are displayed

#### Scenario: No connections
- **WHEN** the installer has no network connections
- **THEN** the screen says that there are no connections

### Requirement: Connection details
The details of the selected connection SHALL show its device with the device type and link speed
when known, its IPv4 and IPv6 methods, the IP addresses in use, the gateway and the DNS servers.
The addresses in use SHALL be those of the device, which include the ones obtained automatically.

#### Scenario: Automatic connection
- **WHEN** the selected connection uses DHCP and its device "enp1s0" got the address
  192.168.122.10/24
- **THEN** the details show "enp1s0", the automatic method and 192.168.122.10/24

#### Scenario: Connection without a device
- **WHEN** the selected connection is not active on any device
- **THEN** the details say that it is not in use and show the configured addresses, if any

### Requirement: Wi-Fi networks
The screen SHALL list the Wi-Fi networks visible to the installer, each one once, with its name,
signal strength and security (such as WPA2 or open), the strongest first. Without visible Wi-Fi
networks, the list SHALL not be displayed. The user SHALL be able to move the selection from the
connections to the Wi-Fi networks and back (Tab), and to select a network with the arrow keys.

#### Scenario: Visible networks
- **WHEN** the installer sees "HomeNet" at 80% with WPA2 and "Guest" at 35% without security
- **THEN** "HomeNet" is listed before "Guest", with their strength and security

#### Scenario: No wireless
- **WHEN** the installer sees no Wi-Fi networks
- **THEN** no Wi-Fi section is displayed

#### Scenario: Selecting a Wi-Fi network
- **WHEN** the user presses Tab on the network screen and then Down
- **THEN** the second Wi-Fi network is selected, and Enter opens the form to connect to it

### Requirement: Up to date while displayed
The network screen SHALL show the current state of the network whenever the TUI refreshes its
data, keeping the selected connection.

#### Scenario: Connection activated
- **WHEN** the network screen is displayed and a connection becomes connected
- **THEN** its new state is displayed and the selection remains on the same connection

### Requirement: Leave the network screen
Back (Esc) SHALL return to the screen the network screen was opened from, keeping its state.
While Agama is idle, the network screen SHALL remain displayed, even when the issues change.
When Agama gets busy on its own, the TUI SHALL display the monitor and then the network screen
again.

#### Scenario: Back to quick setup
- **WHEN** the user opened the network screen from quick setup after entering some values and
  presses Esc
- **THEN** the quick setup screen is displayed with the values entered

#### Scenario: Back to the overview
- **WHEN** the user opened the network screen from the configure menu of the overview and presses
  Esc
- **THEN** the overview is displayed

#### Scenario: Agama gets busy
- **WHEN** the network screen is displayed and Agama starts working on its own
- **THEN** the monitor is displayed while Agama works, and then the network screen again
