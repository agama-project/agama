# Proposal

## Why

Without a product, the TUI from `tui-foundation` can only send the user to the JSON editor or to
`agama config load`. The web UI is moving to a "Quick setup" screen (PR#4249) that asks, on one
screen, for what every installation needs and Agama cannot guess: the product, the installation
disk, how to log in and the location. Console and SSH users need the same quick path.

## What Changes

- New quick setup screen with a scrollable form:
  - **Product**: drop-down with the products, its modes when it has any and the acceptance of its
    licenses, which can be read in a popup. A single product is preselected.
  - **Installation disk**: drop-down with the candidate disks and what to do with their content:
    "Use the whole disk" or "Keep existing data", telling what will be deleted. An empty disk
    needs no choice. A single disk is preselected.
  - **Authentication**: "Configure it later", "Administrator user" (full name, username, password
    and confirmation) or "Root password" (password and confirmation).
  - **Location**: time zone drop-down, starting from the server's current value.
  - Footer with Continue, "Edit JSON configuration" (as the removed "no product selected" screen
    offered) and Quit. Continue lists what is still missing instead of sending.
- Continue sends the product, the location and the chosen account, then, once Agama reports the
  product, the storage setup for the picked disk; the monitor is displayed meanwhile and the
  overview follows.
- Reopened from the Configure menu ("Quick setup"), the form starts from the current settings.
  Storage set up elsewhere or accounts with hashed passwords are summarized in one line and kept.
  Changing the product asks for confirmation, as it resets the configuration.
- Quick setup replaces the "no product selected" screen: after the language and keyboard screen
  without a product, quick setup follows.

Out of scope: the "Configure network" action (`tui-network`), replacing a storage setup or
accounts made elsewhere ("Replace" / "Keep it" in the web UI), guessing the time zone from the
language, and more storage choices than the two offered.

## Capabilities

### New Capabilities

- `tui-quick-setup`: the quick setup screen, its fields and validations, and how its values are
  sent to Agama.

### Modified Capabilities

- `tui-workflow`: without a product (and with localization settings), quick setup is displayed.
- `tui-overview`: the configure menu offers "Quick setup"; the "no product selected" screen is
  removed.
- `tui-l10n`: Continue without a product leads to quick setup.

## Impact

- `rust/agama-cli/src/tui/`: new screen and form widgets (text and password inputs, radio groups,
  checkbox, field focus), workflow and configure menu updates, removal of the "no product"
  screen.
- Uses existing endpoints: `GET /api/system` (products, modes, licenses, storage devices and
  candidate drives, time zones), `GET /api/licenses/{id}`, `GET /api/config`,
  `GET /api/extended_config` (the storage setup the product proposes), `PATCH /api/config` and
  `PUT /api/config` (product change). No server changes.
- New translatable strings in `rust/po`.
