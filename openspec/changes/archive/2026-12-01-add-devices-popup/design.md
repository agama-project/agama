# Design

## Context

Component touched: **web** only. See proposal.md for motivation.

`ConfigureDeviceMenu` renders a `MenuButton` with two items and, next to it, a
`DeviceSelectorModal` that the first item opens. `GlobalActions` is its only user. The modal already
supports a "create new volume group" link in the LVM tab through `newDeviceLinkTexts.volumeGroups`
(shown in the empty state and above the table), so no change to the modal is needed.

## Goals / Non-Goals

**Goals:**
* One click from the button to the device selector.
* Keep creating a volume group reachable, also when every device is in use.

**Non-Goals:**
* No change to `DeviceSelectorModal`, to how devices are added to the config, or to the panel that
  opens on the picked device.
* No change to retarget (`use-retarget`), the other user of the modal.

## Decisions

* **Button instead of menu.** Use a PatternFly `Button` (variant `secondary`, keeping the
  `add_circle` icon and the "bordered, not link-like" look of the current toggle) that sets the
  modal's open state. Alternative: keep a one-item menu, rejected as pointless.
* **Link in the LVM tab, not a second button.** Pass `newDeviceLinkTexts={{ volumeGroups: ... }}` to
  the modal. The modal navigates to `STORAGE.volumeGroup.add`, so `useNavigate` and the menu item go
  away. Trade-off: less discoverable than a top-level item, accepted by the user.
* **Never disabled.** Drop the `isDisabled` logic. The modal's empty states explain the situation
  and the LVM link stays reachable. This removes the "Already using all available devices/disks"
  hint, which was only the description of the disabled menu item. Keep `AddDeviceDescription` for
  the modal intro, without its `isDisabled` branch.
* **Rename** `ConfigureDeviceMenu` to `AddDeviceButton` (file, test, import in `GlobalActions`),
  since it is no longer a menu. The `label` prop is kept.
* **Keep** the existing flow after confirming: add the device with space policy `keep` and open its
  details panel via the `picked` effect.

## Risks / Trade-offs

* [Volume group creation is less visible] -> The link shows in the LVM tab with and without volume
  groups; revisit if users miss it.
* [Rename churns git history] -> Do the rename in its own commit.