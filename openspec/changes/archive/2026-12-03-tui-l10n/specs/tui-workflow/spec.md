# Spec Delta

## MODIFIED Requirements

### Requirement: Translated interface
All texts produced by the TUI SHALL be translatable and displayed in the language of the locale
the command is started with, until the user picks another language on the language and keyboard
screen; from then on they SHALL be displayed in the picked language.

#### Scenario: Spanish locale
- **WHEN** the user runs `agama tui` with a Spanish locale and Spanish translations are available
- **THEN** the TUI texts are displayed in Spanish

#### Scenario: Language picked while running
- **WHEN** the TUI was started with an English locale and the user picks "Deutsch"
- **THEN** all TUI texts, on every screen, are displayed in German from then on

### Requirement: Choose the screen from Agama's state
Whenever the TUI needs to decide what to show (at start, after the monitor finishes and after
leaving the JSON editor) it SHALL pick the screen from Agama's current state and configuration,
applying the rules in the order given by the scenarios.

#### Scenario: Agama is busy
- **WHEN** Agama has running tasks or progresses
- **THEN** the monitor screen is displayed

#### Scenario: A question is pending
- **WHEN** Agama has an unanswered question
- **THEN** the monitor screen is displayed so the question can be answered

#### Scenario: Installation finished or failed
- **WHEN** Agama is idle and the installation stage is finished or failed
- **THEN** the TUI exits and prints the installation status report

#### Scenario: Nothing configured yet
- **WHEN** Agama is idle, still configuring, no product is selected and the configuration has no
  localization settings
- **THEN** the language and keyboard screen is displayed

#### Scenario: No product selected
- **WHEN** Agama is idle, still configuring, no product is selected and the configuration has
  localization settings
- **THEN** the "no product selected" screen is displayed

#### Scenario: Product selected
- **WHEN** Agama is idle, still configuring and a product is selected
- **THEN** the overview screen is displayed
