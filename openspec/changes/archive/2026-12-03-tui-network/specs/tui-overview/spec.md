# Spec Delta

## MODIFIED Requirements

### Requirement: Configure menu
The Configure action SHALL open a menu with the configuration options available: "Quick setup",
"Language and keyboard", "Network" and "Edit JSON configuration". The menu SHALL be dismissable
without choosing.

#### Scenario: Opening the menu
- **WHEN** the user selects Configure
- **THEN** a menu with "Quick setup", "Language and keyboard", "Network" and "Edit JSON
  configuration" is displayed

#### Scenario: Dismissing the menu
- **WHEN** the configure menu is open and the user presses Esc
- **THEN** the menu closes and the previous screen remains displayed

#### Scenario: Opening the language screen
- **WHEN** the user chooses "Language and keyboard" in the configure menu
- **THEN** the language and keyboard screen is displayed

#### Scenario: Opening quick setup
- **WHEN** the user chooses "Quick setup" in the configure menu
- **THEN** the quick setup screen is displayed, starting from the current settings

#### Scenario: Opening the network screen
- **WHEN** the user chooses "Network" in the configure menu
- **THEN** the network screen is displayed
