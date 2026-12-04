# Spec Delta

## MODIFIED Requirements

### Requirement: Configure menu
The Configure action SHALL open a menu with the configuration options available: "Quick setup",
"Language and keyboard" and "Edit JSON configuration". The menu SHALL be dismissable without choosing.

#### Scenario: Opening the menu
- **WHEN** the user selects Configure
- **THEN** a menu with "Quick setup", "Language and keyboard" and "Edit JSON configuration" is
  displayed

#### Scenario: Dismissing the menu
- **WHEN** the configure menu is open and the user presses Esc
- **THEN** the menu closes and the previous screen remains displayed

#### Scenario: Opening the language screen
- **WHEN** the user chooses "Language and keyboard" in the configure menu
- **THEN** the language and keyboard screen is displayed

#### Scenario: Opening quick setup
- **WHEN** the user chooses "Quick setup" in the configure menu
- **THEN** the quick setup screen is displayed, starting from the current settings

## REMOVED Requirements

### Requirement: No product selected screen
**Reason**: Quick setup lets the user choose the product (and the other basic settings) from the
TUI, so a screen that only points to the JSON editor or `agama config load` is no longer needed.
**Migration**: Without a product, the quick setup screen is displayed instead (see `tui-workflow`
and `tui-quick-setup`), which also offers "Edit JSON configuration". Profiles can still be loaded
with `agama config load`.
