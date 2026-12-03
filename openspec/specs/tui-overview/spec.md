# tui-overview Specification

## Purpose

Defines the idle screens of the terminal UI used to review the installation settings, inspect
issues and start the installation: overview, issues, install and "no product selected".

## Requirements

### Requirement: Footer menu with keyboard shortcuts
Every idle screen SHALL display a footer listing its available actions, each with the keyboard
shortcut that triggers it. Only the actions available in the current state SHALL be listed.

#### Scenario: Shortcut triggers the action
- **WHEN** the user presses the shortcut shown next to an action in the footer
- **THEN** that action is performed

#### Scenario: Unavailable action
- **WHEN** an action is not available in the current state
- **THEN** it is not listed in the footer and its shortcut does nothing

### Requirement: Overview header
The overview screen SHALL display a header stating whether the system can be installed: "There
are issues preventing installation" when there are issues, otherwise "potential data loss" when
the storage actions delete any existing data, otherwise "no expected data loss".

#### Scenario: Issues present
- **WHEN** there are installation issues
- **THEN** the header says that there are issues preventing installation

#### Scenario: Destructive storage actions
- **WHEN** there are no issues and the storage actions delete any device or data
- **THEN** the header says that installation can be started with potential data loss

#### Scenario: Safe installation
- **WHEN** there are no issues and no storage action deletes data
- **THEN** the header says that installation can be started with no expected data loss

### Requirement: Overview summary
The overview screen SHALL display a read-only summary of the configuration with one short
section for each of: system, language and region, registration (only when the selected product
requires or supports it), authentication, network, storage and software.

#### Scenario: Summary sections
- **WHEN** the overview is displayed for a product that does not use registration
- **THEN** the summary shows the system, language and region, authentication, network, storage
  and software sections and no registration section

#### Scenario: Registration relevant
- **WHEN** the overview is displayed for a product that supports registration
- **THEN** the summary also includes a registration section

### Requirement: Scrollable read-only content
The overview summary, the issues list and the storage actions list SHALL be scrollable with the
keyboard when they do not fit on the screen, and SHALL NOT offer any other interaction.

#### Scenario: Long summary
- **WHEN** the summary is taller than the available space and the user presses the down arrow
  or Page Down key
- **THEN** the content scrolls to show the following lines

### Requirement: Overview actions
The overview footer SHALL offer Install (only when there are no issues), Issues (only when there
are issues), Configure and Quit.

#### Scenario: No issues
- **WHEN** the overview is displayed and there are no issues
- **THEN** the footer offers Install, Configure and Quit

#### Scenario: Issues present
- **WHEN** the overview is displayed and there are issues
- **THEN** the footer offers Issues, Configure and Quit

#### Scenario: Install selected
- **WHEN** the user selects Install
- **THEN** the install screen is displayed

#### Scenario: Issues selected
- **WHEN** the user selects Issues
- **THEN** the issues screen is displayed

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

### Requirement: Issues screen
The issues screen SHALL display, under a title stating that the issues must be fixed to install
the system, every current issue with its description and affected area. Its footer SHALL offer
Back, Configure and Quit; Back returns to the overview.

#### Scenario: Listing issues
- **WHEN** the issues screen is displayed
- **THEN** every current issue is listed with its description

#### Scenario: Going back
- **WHEN** the user selects Back on the issues screen
- **THEN** the overview screen is displayed

#### Scenario: Issues resolved elsewhere
- **WHEN** the issues screen is displayed and the issues disappear
- **THEN** the TUI returns to the overview screen

### Requirement: Install screen
The install screen SHALL display a header stating that confirming starts the installation
immediately, and the list of storage actions to be performed under a title saying so. Its footer
SHALL offer Confirm and Back; Back returns to the overview.

#### Scenario: Reviewing actions
- **WHEN** the install screen is displayed
- **THEN** every storage action of the current proposal is listed, with destructive actions
  distinguishable from the others

#### Scenario: Going back
- **WHEN** the user selects Back on the install screen
- **THEN** the overview screen is displayed

### Requirement: Starting the installation
Confirming on the install screen SHALL start the installation and display the monitor screen.
If issues appeared since the screen was opened, the installation SHALL NOT start.

#### Scenario: Confirming
- **WHEN** the user selects Confirm and there are no issues
- **THEN** the installation starts and the monitor screen is displayed

#### Scenario: Issues appeared
- **WHEN** issues appear while the install screen is displayed
- **THEN** the TUI returns to the overview screen without starting the installation

### Requirement: No product selected screen
When no product is selected, the TUI SHALL display a screen explaining that a product must be
chosen by editing the JSON configuration or loading a profile with `agama config load`. Its
footer SHALL offer "Edit JSON configuration" and Quit.

#### Scenario: Fresh system
- **WHEN** the TUI starts on an idle system with no product selected
- **THEN** the explanation and the "Edit JSON configuration" and Quit actions are displayed

### Requirement: Quit
The Quit action, and Ctrl+C on any screen, SHALL exit the TUI without changing Agama's
configuration.

#### Scenario: Quitting from the overview
- **WHEN** the user selects Quit on the overview screen
- **THEN** the TUI exits and Agama's configuration is unchanged
