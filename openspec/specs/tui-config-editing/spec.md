# tui-config-editing Specification

## Purpose

Defines how the terminal UI lets users edit Agama's JSON configuration with an external text
editor and apply the result, as `agama config edit` does on the command line.

## Requirements

### Requirement: Open the configuration in an external editor
The "Edit JSON configuration" action SHALL suspend the TUI and open the current user
configuration, as JSON, in the editor named by the `EDITOR` environment variable, or `/usr/bin/vi`
when it is not set. While the editor runs, the TUI SHALL NOT read keyboard input or draw.

#### Scenario: Editor configured
- **WHEN** `EDITOR` is set to `nano` and the user selects "Edit JSON configuration"
- **THEN** nano opens with the current configuration and receives all keystrokes

#### Scenario: Editor not configured
- **WHEN** `EDITOR` is not set and the user selects "Edit JSON configuration"
- **THEN** `/usr/bin/vi` opens with the current configuration

### Requirement: Apply saved changes
When the editor exits successfully and the configuration was modified and is valid, the TUI SHALL
send it to Agama and display the monitor screen until Agama is idle.

#### Scenario: Valid changes saved
- **WHEN** the user modifies the configuration, saves it and closes the editor
- **THEN** the new configuration is sent to Agama and the monitor screen is displayed

### Requirement: Ignore unchanged or abandoned edits
When the configuration is unchanged, or the editor exits with an error code, the TUI SHALL send
nothing and choose the screen from Agama's state again. An editor error SHALL be reported.

#### Scenario: Closed without changes
- **WHEN** the user closes the editor without modifying the configuration
- **THEN** nothing is sent to Agama and the previous screen is displayed again

#### Scenario: Editor fails
- **WHEN** the editor exits with an error code
- **THEN** nothing is sent to Agama and the TUI shows that the changes were ignored

### Requirement: Recover from invalid configurations
When the edited configuration is not valid JSON or does not pass Agama's validation, the TUI SHALL
show the validation error and offer to edit it again, keeping the user's text, or to discard it.

#### Scenario: Editing again
- **WHEN** the saved configuration is invalid and the user chooses to edit it again
- **THEN** the editor opens with the text the user had saved, not the original configuration

#### Scenario: Discarding
- **WHEN** the saved configuration is invalid and the user chooses to discard it
- **THEN** nothing is sent to Agama and the screen is chosen from Agama's state again

### Requirement: Editor cannot be started
If the editor program cannot be started, the TUI SHALL restore its screen and report the error
without sending anything.

#### Scenario: Missing editor
- **WHEN** `EDITOR` names a program that does not exist
- **THEN** the TUI is displayed again with an error saying the editor could not be started
