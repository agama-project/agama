# Spec Delta

## MODIFIED Requirements

### Requirement: Configure menu
The Configure action SHALL open a menu with the configuration options available: "Language and
keyboard" and "Edit JSON configuration". The menu SHALL be dismissable without choosing.

#### Scenario: Opening the menu
- **WHEN** the user selects Configure
- **THEN** a menu with "Language and keyboard" and "Edit JSON configuration" is displayed

#### Scenario: Dismissing the menu
- **WHEN** the configure menu is open and the user presses Esc
- **THEN** the menu closes and the previous screen remains displayed

#### Scenario: Opening the language screen
- **WHEN** the user chooses "Language and keyboard" in the configure menu
- **THEN** the language and keyboard screen is displayed
