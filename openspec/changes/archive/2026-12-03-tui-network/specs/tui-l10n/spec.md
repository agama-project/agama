# Spec Delta

## MODIFIED Requirements

### Requirement: Language and keyboard screen
The language and keyboard screen SHALL display an explanation that the settings apply to the
interface and to the system to install, a language selector, a keyboard selector and a footer
offering Continue, "Configure network" and Quit.

#### Scenario: Screen contents
- **WHEN** the language and keyboard screen is displayed
- **THEN** it shows the explanation, the language selector with the current language selected,
  the keyboard selector with the current keyboard, and the Continue, "Configure network" and Quit
  actions

#### Scenario: Configuring the network
- **WHEN** the user selects "Configure network" on the language and keyboard screen
- **THEN** the network screen is displayed, and going back from it returns to the language and
  keyboard screen with the choices made
