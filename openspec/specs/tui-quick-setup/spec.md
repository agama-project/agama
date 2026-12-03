# tui-quick-setup Specification

## Purpose

Defines the TUI quick setup screen: the product, installation disk, authentication and location
it asks for, how it checks them, and how it sends them to Agama, both for a new installation and
when reopened.

## Requirements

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

### Requirement: Product
The product field SHALL offer the available products. When the picked product has modes, the
user SHALL choose one. When it has licenses, the user SHALL accept them and SHALL be able to read
each license before accepting it. A single product SHALL be preselected.

#### Scenario: Several products
- **WHEN** the medium offers several products and the screen is displayed for a new installation
- **THEN** no product is selected until the user picks one

#### Scenario: Single product
- **WHEN** the medium offers a single product
- **THEN** it is preselected

#### Scenario: Product with modes
- **WHEN** the user picks a product with modes
- **THEN** its modes are offered and one must be chosen

#### Scenario: Reading a license
- **WHEN** the picked product has a license and the user asks to read it
- **THEN** the license text is displayed in a scrollable popup that can be closed

### Requirement: Installation disk
The installation disk field SHALL offer the candidate disks of the system, each with its name,
size and the systems found on it. For a disk with content, the user SHALL choose between "Use the
whole disk" and "Keep existing data", and the screen SHALL tell what would be deleted. A disk
with no content SHALL need no choice. A single candidate disk SHALL be preselected. When Agama has
not read the disks yet (no product selected), the TUI SHALL ask Agama to read them.

#### Scenario: Disk with a system
- **WHEN** the user picks a disk holding Windows 11 and chooses "Use the whole disk"
- **THEN** the screen tells that everything on that disk will be deleted, including Windows 11

#### Scenario: Empty disk
- **WHEN** the user picks a disk with no partitions, file system or systems
- **THEN** no choice about its content is offered and the whole disk is used

#### Scenario: Single disk
- **WHEN** the system has a single candidate disk
- **THEN** it is preselected

#### Scenario: Disks not read yet
- **WHEN** quick setup is displayed without a product and Agama has not read the storage devices
- **THEN** the TUI asks Agama to read them once, the monitor is displayed while Agama works, and
  quick setup is displayed again offering the disks, with the values entered kept

### Requirement: Authentication
The authentication field SHALL offer "Configure it later", "Administrator user" and "Root
password". "Administrator user" SHALL ask for the full name, the username, the password and its
confirmation. "Root password" SHALL ask for the password and its confirmation. Passwords SHALL be
masked.

#### Scenario: Administrator user
- **WHEN** the user chooses "Administrator user"
- **THEN** the full name, username, password and password confirmation inputs are displayed

#### Scenario: Configure it later
- **WHEN** the user chooses "Configure it later"
- **THEN** no inputs are displayed and the screen tells that the authentication must be set up
  before installing

### Requirement: Location
The location field SHALL offer the time zones known by Agama, filterable by typing, starting with
the time zone currently set or proposed by Agama.

#### Scenario: Initial time zone
- **WHEN** the quick setup screen is displayed and Agama proposes "Europe/Berlin"
- **THEN** the location field shows "Europe/Berlin"

### Requirement: Check the values before sending
Continue SHALL be available at any time. When something is missing or invalid, Continue SHALL
send nothing and the screen SHALL tell what must be fixed.

#### Scenario: Missing values
- **WHEN** no product, disk or authentication has been chosen and the user selects Continue
- **THEN** nothing is sent and the screen says the product, installation disk and authentication
  must be chosen

#### Scenario: License not accepted
- **WHEN** everything is set but the product license is not accepted and the user selects Continue
- **THEN** nothing is sent and the screen says the license must be accepted

#### Scenario: Passwords do not match
- **WHEN** the password and its confirmation differ and the user selects Continue
- **THEN** nothing is sent and the screen says the passwords do not match

### Requirement: Send the settings
Continue SHALL send the product and its mode, the time zone and the chosen account (none for
"Configure it later"), then, once Agama reports the picked product, the storage setup the product
proposes placed on the picked disk with the chosen handling of its content. The monitor SHALL be
displayed meanwhile and the overview SHALL follow.

#### Scenario: New installation
- **WHEN** the user picked a product, a disk with "Use the whole disk", "Root password" with a
  password and a time zone, and selects Continue
- **THEN** Agama gets the product, the time zone, the root password and a storage setup that
  deletes the content of the picked disk, the monitor is displayed while Agama applies them, and
  then the overview is displayed

#### Scenario: Keeping existing data
- **WHEN** the user picked "Keep existing data" and selects Continue
- **THEN** the storage setup shrinks the existing partitions as needed instead of deleting them

#### Scenario: Sending fails
- **WHEN** Agama rejects the settings
- **THEN** the error is displayed and the quick setup screen remains with the values entered

### Requirement: Reopen quick setup
When reopened, the quick setup screen SHALL start from the current settings and offer a way back
without changes. A storage setup it cannot represent and accounts it cannot display (such as a
hashed password) SHALL be summarized in one line and kept as they are. Changing the product
SHALL require confirmation, as it resets the configuration.

#### Scenario: Reopened with a quick setup storage
- **WHEN** quick setup is reopened and the storage uses one disk with its content deleted or
  shrunk
- **THEN** the disk field shows that disk and that choice

#### Scenario: Reopened with a custom storage setup
- **WHEN** quick setup is reopened and the storage was set up elsewhere using two disks
- **THEN** the disk section says that a custom setup on those disks is kept, and Continue does not
  change the storage setup

#### Scenario: Reopened with a hashed password
- **WHEN** quick setup is reopened and the root password is hashed
- **THEN** the authentication section says the configured accounts are kept, and Continue does not
  change them

#### Scenario: Changing the product
- **WHEN** quick setup was reopened, the user picks another product and selects Continue
- **THEN** the TUI asks for confirmation, telling that settings not shown on the screen go back to
  the defaults of the new product, and sends nothing unless confirmed

#### Scenario: Going back
- **WHEN** quick setup was reopened and the user presses Esc
- **THEN** nothing is sent and the overview is displayed

### Requirement: Stay on quick setup while idle
While the quick setup screen is displayed and Agama is idle, the TUI SHALL keep it, even when
the issues change. It SHALL leave it through Continue, Quit or going back. When Agama gets busy
on its own, the TUI SHALL display the monitor and then return to quick setup with the values
entered. A quick setup displayed because no product was selected SHALL give way to the overview
when Agama reports a product selected elsewhere.

#### Scenario: Issues change while filling the form
- **WHEN** the user is filling the form and Agama reports new issues
- **THEN** the quick setup screen remains with the values entered

#### Scenario: Agama gets busy while filling the form
- **WHEN** the user is filling the form and Agama starts working on its own
- **THEN** the monitor is displayed while Agama works, and then the quick setup screen is
  displayed again with the values entered

#### Scenario: Product selected elsewhere
- **WHEN** quick setup is displayed because no product was selected, and the product is set from
  the JSON editor or another client
- **THEN** the overview is displayed once Agama reports the product
