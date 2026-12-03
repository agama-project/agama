# Spec Delta

## MODIFIED Requirements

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
