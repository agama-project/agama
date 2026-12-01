# Proposal

## Why

On the storage page (`/storage`), "Add more devices" is a menu button with two items: pick a device
(which opens `DeviceSelectorModal`) and add an LVM volume group (which navigates to another page).
The menu is a thin wrapper around a popup that already exists, so choosing a device takes an extra
click, and the disabled item hides the fact that a new volume group can still be created when every
device is in use.

## What Changes

* Replace the "Add more devices" menu button with a regular button that opens the device selector
  popup directly.
* Creating a new LVM volume group becomes a link inside the popup's LVM tab, instead of a menu item.
* The button is always enabled. When no unused devices remain, the popup shows its empty states and
  the LVM tab still offers the link to create a volume group.
* The button label ("Add more devices") and the popup's contextual title and intro do not change.
* `ConfigureDeviceMenu` stops being a menu and is renamed (e.g. `AddDeviceButton`).
* The "Already using all available devices/disks" hint of the disabled menu item goes away.

## Capabilities

### New Capabilities

- `storage-add-devices`: how a user adds more devices (disks, RAID devices, LVM volume groups) to
  the storage configuration from the storage page, including creating a new volume group.

### Modified Capabilities

<!-- None: `openspec/specs/` is empty. -->

## Impact

* Component touched: **web** only. No Rust, Ruby or schema changes.
* Code: `web/src/components/storage/ConfigureDeviceMenu.tsx` (and its test),
  `web/src/components/storage/storage-page/GlobalActions.tsx` (and its test).
  `DeviceSelectorModal` is reused unchanged (`newDeviceLinkTexts` already exists).
* User-visible: needs an entry in `web/package/*.changes`.
