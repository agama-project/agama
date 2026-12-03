# Proposal

## Why

Without a product, the quick setup disk selector of the TUI was empty: Agama only lists the
storage devices in `GET /api/system` once it has probed them, and it only probes them while
applying a configuration with a product. A new installation could not choose its disk.

## What Changes

- When quick setup is displayed without a product and Agama has not read the storage devices, the
  TUI asks Agama once to read them. The monitor is displayed while Agama works and quick setup
  comes back offering the disks, with the values entered kept.
- A single candidate disk is preselected once the disks are known, not only when the screen opens.

Out of scope: changing the server so it reads the disks at startup.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tui-quick-setup`: quick setup asks Agama to read the disks when they are not known yet.

## Impact

- `rust/agama-cli/src/tui/`: storage data, quick setup state and the app.
- Uses the existing `POST /api/action` endpoint (`probe` limited to storage). No server changes.
- One new translatable string in `rust/po`.
