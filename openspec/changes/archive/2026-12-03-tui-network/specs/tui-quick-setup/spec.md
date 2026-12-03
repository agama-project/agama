# Spec Delta

## MODIFIED Requirements

### Requirement: Quick setup screen
The quick setup screen SHALL display, in a scrollable form, the product, installation disk,
authentication and location fields, and a footer offering Continue, "Configure network", "Edit
JSON configuration" and Quit. The user SHALL be able to move between the fields with the keyboard.

#### Scenario: Screen contents
- **WHEN** the quick setup screen is displayed for a new installation
- **THEN** it shows the product, installation disk, authentication and location fields and the
  Continue, "Configure network", "Edit JSON configuration" and Quit actions

#### Scenario: Editing the JSON configuration
- **WHEN** the user selects "Edit JSON configuration" on the quick setup screen
- **THEN** the configuration is opened in the external editor, as from the configure menu

#### Scenario: Configuring the network
- **WHEN** the user selects "Configure network" on the quick setup screen
- **THEN** the network screen is displayed, and going back from it returns to quick setup with the
  values entered

#### Scenario: Small terminal
- **WHEN** the form does not fit in the terminal
- **THEN** it scrolls so the field with the focus is always visible
