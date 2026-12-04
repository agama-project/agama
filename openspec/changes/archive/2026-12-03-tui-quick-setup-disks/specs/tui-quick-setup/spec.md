# Spec Delta

## MODIFIED Requirements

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
