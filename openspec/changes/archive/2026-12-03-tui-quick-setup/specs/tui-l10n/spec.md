# Spec Delta

## ADDED Requirements

### Requirement: Stay on the language screen until Continue
Picking a language or a keyboard SHALL NOT leave the language and keyboard screen. When Agama
gets busy while the screen is displayed (for example, adapting the proposal of the selected
product to the new language), the TUI SHALL display the monitor and then return to the language
and keyboard screen with the choices made. Only Continue and Quit SHALL leave it.

#### Scenario: Picking a language with a product selected
- **WHEN** a product is selected, the user picks a language and Agama gets busy adapting to it
- **THEN** the monitor is displayed while Agama works, and then the language and keyboard screen
  is displayed again with the picked language, instead of the overview

## MODIFIED Requirements

### Requirement: Continue applies the settings to the system to install
Continue SHALL copy the chosen settings to the configuration of the system to install: the
language only when the selected product offers a matching locale, and the keyboard only on local
connections. The configuration SHALL record that localization was configured even when nothing
can be copied. Then the TUI SHALL display the monitor and choose the next screen from Agama's
state.

#### Scenario: Continue with a supported language
- **WHEN** the user picked Spanish locally, the product offers a Spanish locale and the user
  selects Continue
- **THEN** the configuration of the system to install gets the Spanish locale and the picked
  keyboard, the monitor is displayed while Agama applies it, and then the next screen is chosen

#### Scenario: Continue with nothing to copy
- **WHEN** the TUI is remote, the product offers no locale for the picked language and the user
  selects Continue
- **THEN** the configuration records that localization was configured, so the language screen is
  not chosen again at the next start

#### Scenario: Next screen without a product
- **WHEN** no product is selected and the user selects Continue
- **THEN** the quick setup screen is displayed after the monitor

#### Scenario: Next screen with a product
- **WHEN** a product is selected and the user selects Continue
- **THEN** the overview screen is displayed after the monitor
