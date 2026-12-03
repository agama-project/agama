# tui-l10n Specification

## Purpose

Defines the TUI screen for choosing the language and keyboard, how those choices apply to the
installer and to the system to install, and which interface languages are offered.

## Requirements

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

### Requirement: Interface languages
The language selector SHALL offer the same interface languages as the web UI, each one labeled in
its own language (for example "Español" or "Deutsch"), laid out in several columns and scrollable
only when they do not fit.

#### Scenario: Languages in their own language
- **WHEN** the language selector is displayed
- **THEN** every language of the web UI's list is offered, labeled in that language

#### Scenario: Small terminal
- **WHEN** the languages do not fit in the available space
- **THEN** the selector can be scrolled to reach every language

### Requirement: Change the interface language
Picking a language SHALL immediately change the language of the installer: the TUI redraws its
texts in that language and Agama switches its own locale, so texts provided by the server follow.

#### Scenario: Picking Spanish
- **WHEN** the user picks "Español" in the language selector
- **THEN** the TUI texts are displayed in Spanish and data provided by the server, such as the
  language names of the summary, is read again in Spanish

#### Scenario: Locale unavailable on the client machine
- **WHEN** the user picks a language whose locale is not available on the machine running the TUI
- **THEN** Agama still switches its locale and the TUI keeps displaying its texts in the previous
  language without reporting an error

#### Scenario: Moving the selection
- **WHEN** the user moves the selection over the languages without picking one
- **THEN** nothing is sent to Agama and the TUI language does not change

### Requirement: Change the installer keyboard
When the TUI runs on the installation machine itself, picking a keyboard SHALL immediately change
the keyboard layout of the installer. The keyboard selector SHALL let the user narrow the list by
typing.

#### Scenario: Picking a keyboard locally
- **WHEN** the TUI is connected to `localhost` or a `127.*` address and the user picks a keyboard
- **THEN** Agama changes the keyboard layout of the installer to the picked one

#### Scenario: Filtering keyboards
- **WHEN** the keyboard list is open and the user types "span"
- **THEN** only the keyboards whose name contains "span" are listed

### Requirement: Read-only keyboard on remote connections
When the TUI is connected to any other host, the keyboard selector SHALL display the current
keyboard without allowing changes, as the web UI does.

#### Scenario: Remote host
- **WHEN** the TUI was started with `--host` pointing to a remote machine
- **THEN** the current keyboard is displayed and cannot be changed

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

### Requirement: Stay on the language screen until Continue
Picking a language or a keyboard SHALL NOT leave the language and keyboard screen. When Agama
gets busy while the screen is displayed (for example, adapting the proposal of the selected
product to the new language), the TUI SHALL display the monitor and then return to the language
and keyboard screen with the choices made. Only Continue and Quit SHALL leave it.

#### Scenario: Picking a language with a product selected
- **WHEN** a product is selected, the user picks a language and Agama gets busy adapting to it
- **THEN** the monitor is displayed while Agama works, and then the language and keyboard screen
  is displayed again with the picked language, instead of the overview
