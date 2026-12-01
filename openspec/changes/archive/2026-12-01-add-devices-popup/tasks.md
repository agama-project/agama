# Tasks

Component touched: **web** only. Run web commands from `web/`.

## 1. Rename

- [x] 1.1 Rename `ConfigureDeviceMenu` (component, file, test, `GlobalActions` import) to
  `AddDeviceButton` with no behavior change; verify `npm test -- AddDeviceButton GlobalActions` and
  `npm run check-types` pass.

## 2. Button and popup

- [x] 2.1 Replace the `MenuButton` with a secondary `Button` (keeping the `add_circle` icon) that
  opens `DeviceSelectorModal`, always enabled; drop the menu items, `Divider`, `useNavigate` and the
  `isDisabled` branch of `AddDeviceDescription`. Verify with tests: the button is not a menu, opens
  the popup, and stays enabled when all devices are used (spec "Add devices from a button" and
  "Button is always available").
- [x] 2.2 Pass `newDeviceLinkTexts={{ volumeGroups: ... }}` to the modal. Verify with tests: the link
  shows in the LVM tab with and without volume groups and points to the volume group creation page
  (spec "Create a volume group from the LVM tab").
- [x] 2.3 Update the remaining tests (adding a disk or RAID, cancelling, intro text) to go through
  the button; remove those for the menu items. Verify `npm test -- AddDeviceButton GlobalActions`.
- [x] 2.4 Update the copyright year of the modified files; run `npm run eslint` and
  `npm run check-types` and verify they are clean.

## 3. Changelog

- [x] 3.1 Add an entry to `web/package/agama-web-ui.changes`; verify it follows the format of the
  entries above it.

## Workflow follow-up

- Archive the change after review, then check that `openspec/specs/storage-add-devices/spec.md`
  was created.
