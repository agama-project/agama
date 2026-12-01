# storage-add-devices Specification

## Purpose

Describes how a user adds more devices (disks, RAID devices and LVM volume groups) to the storage
configuration from the storage page, including creating a new volume group.

## Requirements

### Requirement: Add devices from a button
The storage page SHALL offer an "Add more devices" button that opens the device selector popup
directly, without an intermediate menu.

#### Scenario: Opening the popup
- **WHEN** the user clicks "Add more devices" on the storage page
- **THEN** the device selector popup opens with Disks, RAID and LVM tabs

#### Scenario: No intermediate menu
- **WHEN** the storage page is shown
- **THEN** "Add more devices" is a button and not a menu toggle

### Requirement: Button is always available
The "Add more devices" button SHALL be enabled whether or not unused devices remain.

#### Scenario: All devices already in use
- **GIVEN** every available device is already part of the configuration
- **WHEN** the user clicks "Add more devices"
- **THEN** the popup opens and each tab shows its empty state

### Requirement: Choose an unused device
The popup SHALL list only the devices not yet part of the configuration, and confirming the
selection SHALL add the chosen device to the configuration with the "keep" space policy and open its
details.

#### Scenario: Adding a disk
- **GIVEN** an unused disk
- **WHEN** the user selects it in the popup and confirms
- **THEN** the disk is added to the configuration and the popup closes

#### Scenario: Cancelling
- **WHEN** the user cancels the popup
- **THEN** the popup closes and the configuration is unchanged

### Requirement: Create a volume group from the LVM tab
The LVM tab of the popup SHALL offer a link to create a new LVM volume group, both when volume
groups are listed and when there are none.

#### Scenario: Volume groups available
- **GIVEN** unused volume groups exist
- **WHEN** the user opens the LVM tab
- **THEN** the tab lists them and shows the link to create a new volume group

#### Scenario: No volume groups available
- **GIVEN** no unused volume groups exist
- **WHEN** the user opens the LVM tab
- **THEN** the empty state is shown with the link to create a new volume group

#### Scenario: Following the link
- **WHEN** the user clicks the link to create a new volume group
- **THEN** the volume group creation page opens
