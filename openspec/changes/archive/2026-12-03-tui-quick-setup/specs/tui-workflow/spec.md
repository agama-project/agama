# Spec Delta

## MODIFIED Requirements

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
- **THEN** the quick setup screen is displayed

#### Scenario: Product selected
- **WHEN** Agama is idle, still configuring and a product is selected
- **THEN** the overview screen is displayed
