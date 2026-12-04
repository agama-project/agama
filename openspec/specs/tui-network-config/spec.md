# tui-network-config Specification

## Purpose

Defines how the TUI network screen edits the IP settings of existing connections and connects to
Wi-Fi networks, and how those changes are sent to Agama.

## Requirements

### Requirement: Edit a connection
Selecting a connection to edit SHALL open a form with its current settings: for IPv4 and for IPv6,
a mode (Automatic, Automatic + manual, Manual or Disabled) and, for the modes with manual
settings, the addresses and the gateway; the DNS servers and the DNS search domains. The form
SHALL offer Accept and Cancel. Cancel SHALL send nothing.

#### Scenario: Opening the form
- **WHEN** the user edits the connection "eth0", which uses DHCP for IPv4
- **THEN** the form shows "Automatic" for IPv4, without address and gateway inputs

#### Scenario: Static address
- **WHEN** the user chooses "Manual" for IPv4, enters "192.168.1.10/24" and the gateway
  "192.168.1.1", and accepts
- **THEN** Agama gets the connection "eth0" with the manual IPv4 method, that address and that
  gateway, keeping the rest of its definition

#### Scenario: Canceling
- **WHEN** the user changes some values in the form and presses Esc
- **THEN** nothing is sent and the network screen is displayed again

### Requirement: Check the connection settings
Accept SHALL send nothing while a value is invalid, and the form SHALL tell what must be fixed:
invalid IPv4 or IPv6 addresses, gateways or DNS servers, invalid search domains, and a manual mode
without addresses. Addresses without a prefix SHALL get the default one (by address class for
IPv4, 64 for IPv6).

#### Scenario: Invalid address
- **WHEN** the user enters "192.168.1.300" as an IPv4 address and accepts
- **THEN** nothing is sent and the form says the IPv4 address is invalid

#### Scenario: Address without prefix
- **WHEN** the user enters "192.168.1.10" as an IPv4 address and accepts
- **THEN** Agama gets the address "192.168.1.10/24"

### Requirement: Connections that cannot be edited
Bonds, bridges and their ports SHALL not be editable from the TUI. Trying to edit one SHALL tell
that it can be changed by editing the JSON configuration or in the web interface.

#### Scenario: Editing a bond
- **WHEN** the user tries to edit a bond connection
- **THEN** no form is opened and the screen tells how to change it

### Requirement: Connect to a Wi-Fi network
Selecting a visible Wi-Fi network SHALL open a form to connect to it, with its security preset
from the network ("None" or "WPA & WPA2 Personal") and a masked password input for protected
networks. Connecting to a network without protection SHALL show a warning first. Accepting SHALL
send a new connection named after the network, with automatic IP settings.

#### Scenario: Protected network
- **WHEN** the user selects "HomeNet" (WPA2), enters a password and connects
- **THEN** Agama gets a connection "HomeNet" for that network with WPA & WPA2 Personal security,
  that password and automatic IP settings

#### Scenario: Missing password
- **WHEN** the user connects to a protected network without entering a password
- **THEN** nothing is sent and the form says the password is needed

#### Scenario: Network without protection
- **WHEN** the user selects a network without protection
- **THEN** the form warns that the data sent through it may not be secure

### Requirement: Warn before cutting the remote session
When the TUI is connected to a remote installer through an address of the connection being
changed, it SHALL ask for confirmation before sending, telling that the session may be cut.

#### Scenario: Editing the connection in use
- **WHEN** the TUI was started with `--host` pointing to 192.168.122.10, which belongs to
  "eth0", and the user accepts changes to "eth0"
- **THEN** the TUI asks for confirmation and sends nothing unless confirmed

#### Scenario: Local installer
- **WHEN** the TUI runs on the installation machine and the user accepts changes to "eth0"
- **THEN** the changes are sent without that confirmation

### Requirement: Send network changes
The TUI SHALL send the changed connection within the network configuration, keeping the other
connections and every setting of the changed one that the forms do not show. The monitor SHALL be
displayed while Agama applies the change, and then the network screen SHALL be displayed again
with the new state. When Agama rejects the change, the error SHALL be displayed and the form SHALL
remain with the values entered.

#### Scenario: Applying a change
- **WHEN** the user accepts a valid change to "eth0"
- **THEN** the monitor is displayed while Agama applies it, and then the network screen shows
  "eth0" with its new settings

#### Scenario: Rejected change
- **WHEN** Agama rejects the change
- **THEN** the error is displayed and the form remains with the values entered
