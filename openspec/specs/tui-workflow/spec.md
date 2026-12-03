# tui-workflow Specification

## Purpose

Defines how the `agama tui` command starts, decides which screen to show from Agama's state,
moves between screens and hands control to the monitor while Agama is busy.

## Requirements

### Requirement: Launch the terminal UI
The `agama tui` command SHALL open an interactive full-screen terminal UI connected to the Agama
service selected by the global `--host` and `--insecure` options. On exit it SHALL restore the
terminal to its previous state.

#### Scenario: Starting the TUI
- **WHEN** the user runs `agama tui` in a terminal and the service is reachable
- **THEN** a full-screen interface is displayed

#### Scenario: Quitting restores the terminal
- **WHEN** the user quits the TUI
- **THEN** the terminal returns to its previous contents and mode

#### Scenario: Not authenticated
- **WHEN** the user runs `agama tui` without a valid authentication token
- **THEN** the command exits with the same not-authenticated error as other CLI commands

### Requirement: Require an interactive terminal
The `agama tui` command SHALL refuse to start when standard output is not a terminal.

#### Scenario: Output redirected
- **WHEN** the user runs `agama tui` with its output redirected to a file or pipe
- **THEN** the command prints an error explaining that a terminal is required and exits with a
  non-zero status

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

### Requirement: Monitor while Agama is busy
While the monitor screen is displayed, the TUI SHALL show the same progress, issues and question
information as `agama monitor`, let the user answer pending questions, and choose the next screen
again as soon as Agama becomes idle with no pending questions.

#### Scenario: Answering a question
- **WHEN** a question is displayed on the monitor screen and the user answers it
- **THEN** the answer is sent to Agama and the monitor keeps showing the progress

#### Scenario: Work finishes
- **WHEN** Agama becomes idle with no pending questions while the monitor screen is displayed
- **THEN** the TUI chooses the next screen according to Agama's state

### Requirement: Use the monitor after sending changes
After any action that sends changes to Agama or starts an operation, the TUI SHALL display the
monitor screen until Agama becomes idle.

#### Scenario: Configuration changed
- **WHEN** the user applies a configuration change from the TUI
- **THEN** the monitor screen is displayed until Agama is idle

### Requirement: Follow external changes
While an idle screen is displayed, the TUI SHALL react to changes made by other clients: it SHALL
switch to the monitor when Agama becomes busy or asks a question, and refresh the displayed data
when the configuration, proposal or issues change.

#### Scenario: Another client starts an operation
- **WHEN** the overview is displayed and another client applies a new configuration
- **THEN** the TUI switches to the monitor screen

#### Scenario: Issues change
- **WHEN** the overview is displayed and the list of issues changes
- **THEN** the header and available actions are updated

### Requirement: Lost connection
If the connection to the Agama service is lost, the TUI SHALL exit, restore the terminal and
report that the connection was closed.

#### Scenario: Service stops
- **WHEN** the Agama service stops while the TUI is running
- **THEN** the TUI exits with an error message stating that the connection was closed

### Requirement: Existing commands keep their monitor
`agama monitor`, `agama install`, `agama probe` and `agama config edit` SHALL keep displaying the
monitor inline below the command line, with their current behavior and final status report.

#### Scenario: Running agama install
- **WHEN** the user runs `agama install`
- **THEN** the progress is displayed inline as before and the status report is printed when it
  finishes
