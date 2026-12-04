# Design

## Context

See proposal.md for motivation and specs/ for the required behavior. This builds on the TUI from
`tui-foundation` and `tui-l10n` (`rust/agama-cli/src/tui/`).

The reference is the web UI's quick setup from PR#4249 (branch `first-steps-quick-setup`, not
merged yet), file `web/src/components/quick-setup/quick-setup-form/`. On Accept it:

1. sends the product and mode (only when set or changed), `l10n.timezone` and the chosen account
   (`user` or `root` with a plain password, nothing for "Configure it later"); changing an
   already selected product uses `PUT /config`, as it resets the configuration (bsc#1264438),
   otherwise `PATCH /config`;
2. once Agama reports the product, takes the storage model the product proposes, moves it to the
   picked disk with space policy `delete` or `resize` and sends it with
   `PUT /private/storage_model`.

Relevant server facts:

- `GET /api/system`: `products[]` with `id`, `name`, `description`, `licenses` (ids) and `modes`
  (`id`, `name`, `description`); `licenses[]`; `l10n.timezones`; `storage.devices` (with `sid`,
  `name`, `description`, `block.size`, `block.systems`, `partitions`, `filesystem`) and
  `storage.candidateDrives` (sids). `GET /api/licenses/{id}` returns the license text.
- When the configuration has no storage section, the server generates one for the product
  (`ConfigJSONGenerator`), and `GET /api/extended_config` returns it:

  ```
  product without LVM:  drives: [{ search: <disk>, partitions: [<existing>, {generate: "default"}] }]
  product with LVM:     drives: [{ alias: "system-target", search: <disk>, partitions: [<existing>] }]
                        volumeGroups: [{ name: "system",
                                         physicalVolumes: [{ generate: ["system-target"] }],
                                         logicalVolumes: [{ generate: "default" }] }]
  <existing> = { search: "*", delete: true }                      (space policy "delete")
             | { search: "*", size: { min: 0, max: "current" } }  (space policy "resize")
             | absent                                             (other policies)
  ```

  This is also what the storage model conversion produces for `spacePolicy` `delete`/`resize`
  (`new_for_delete_all`, `new_for_shrink_any_if_needed`).

## Goals / Non-Goals

**Goals:**

- Same choices and same resulting settings as the web UI for a new installation.
- Never overwrite settings made elsewhere that the form cannot represent.

**Non-Goals:**

- "Replace" / "Keep it" for settings made elsewhere, username suggestions from the full name,
  time zone guessing, the "Configure network" action.

## Decisions

### 1. Storage through the JSON configuration (confirmed)

Instead of the storage model, the TUI edits the JSON storage config the server generates:

```
 GET /extended_config  -> storage (generated for the product, or the current one)
 drives[0].search      := picked disk name
 <existing> entry      := { search: "*", delete: true }                      "Use the whole disk"
                        | { search: "*", size: { min: 0, max: "current" } }  "Keep existing data"
                          (an empty disk always uses delete)
 PATCH /config {"storage": <result>}
```

Verified (task 1.1): with no storage section in the configuration, the storage service runs
`Configurator#configure(nil)`, which calculates the proposal from `default_storage_json(device)`
(the `ConfigJSONGenerator` output) for up to five candidate devices and keeps the one used as
`source_json`; `GET /extended_config` returns `proposal.storage_json`, that is, `source_json`
(`search` is the device name, e.g. "/dev/sda"). With a storage section, it returns that section.
`search` may be absent when there are no candidate devices; the TUI sets it anyway. The storage
section is only included once the storage service is available (after the product is set), so
step B always reads it after Agama reports the product.

The `<existing>` entry is the partition with `search: "*"` and either `delete: true` or `size`;
it is replaced, or inserted first when absent. Everything else (LVM, `generate`) is kept, so the
result is the config the server would generate for that disk and policy.

*Alternative*: the storage model (`/private/storage_model`), as the web UI does. Same result,
but it needs a Rust port of the web's model conversion; rejected for simplicity.

Recognizing the storage when reopening (`GET /config`): no storage section, or one drive (plus at
most the LVM volume group above) whose partitions are an optional `<existing>` entry and
`generate` entries → the disk is `drives[0].search` and the choice comes from `<existing>`
(absent `<existing>` shows no choice selected). Anything else is a custom setup: summarized
("Custom setup on sda, sdb.") and not sent.

### 2. Sending in two steps

```
 Continue --validate--> step A: config         --monitor--> product reported? --> step B: storage --monitor--> overview
                        PATCH (or PUT on                                          (only if the disk
                        product change)                                            or choice changed,
                                                                                   or new install)
```

- Step A body: `product` (`id`, `mode`) when set or changed, `l10n.timezone`, and `user` or
  `root` unless the accounts are kept. On a product change, `PUT /config` with that body plus the
  current `l10n` section (the language and keyboard picked earlier) and the kept accounts.
- Replacing accounts already set (another option, or other values) also uses `PUT /config`: the
  current configuration with the new accounts and time zone, because the config merge of a patch
  keeps an existing `user` when only `root` is sent (as the web UI's "replaces accounts" path).
  Accounts that quick setup cannot edit (hashed password or SSH keys) are kept and not sent.
- A product change drops a kept custom storage setup (the configuration is reset, as the
  confirmation says); the storage is then the new product's default unless a disk is picked.
- The app remembers a pending storage step. When Agama is idle again and reports the picked
  product, it fetches `/extended_config`, builds the storage (decision 1) and sends it through
  `start_operation`. The monitor refreshes the product only on `IssuesChanged`, which comes after
  the tasks finish, so an idle status without the product waits for it (same timeout as the
  operations). If the product is still not reported or a request fails, the quick setup screen
  comes back with the values entered and the error.
- A quick setup entered without a product gives way to the overview when Agama reports one
  set elsewhere (JSON editor, another client); a reopened one stays.
- When Agama gets busy on its own while the language or quick setup screen is displayed (with a
  product, `configureL10n` makes software and storage adapt to the new locale), the app
  remembers that screen, shows the monitor and returns to it with its state; an operation
  started by the TUI (Continue, the JSON editor) forgets it, so the next screen is chosen as
  usual.

### 3. Form widgets and keys

New widgets in `pickers.rs` (or a new `form.rs`): `TextInput` (with a masked variant), `RadioGroup`
and `Checkbox`; product, disk and time zone reuse `DropdownState`. The form state builds the list
of visible fields from the current values (modes only for products with modes, account inputs
only for the chosen option), so focus order follows what is displayed.

- Tab / Shift+Tab and Down / Up move between fields; Left / Right change a radio group; Space
  toggles a checkbox; Enter opens a drop-down; on a license line, Enter opens the license popup
  and Space toggles its acceptance.
- Footer shortcuts (`C` Continue, `E` Edit JSON configuration, `Q` Quit, Esc back when reopened)
  work unless a text input has the focus, where letters are typed; Ctrl+C always quits. The
  footer keeps "Edit JSON configuration" from the removed "no product selected" screen
  (confirmed), so the JSON editor stays reachable without a product.
- The form scrolls to keep the focused field visible (spec "Small terminal").

### 4. Workflow

- `ScreenKind::NoProduct` becomes `ScreenKind::QuickSetup`: `decide()` shows it with no product
  and l10n configured, and keeps it while idle (like the language screen).
- Configure menu: "Quick setup" first, then "Language and keyboard", "Edit JSON configuration".
- Changing the product of a reopened quick setup shows a confirmation dialog (Confirm / Back)
  before sending.

### 5. Data

The initial time zone is the one in the configuration, else the proposed one, else the time
zone of the installer (`system.l10n.timezone`), as there may be no proposal without a product.

`ScreenData` gains the products with modes and licenses, the time zones, the storage devices and
candidate drives (`/system`), and the user config's `product`, `user`, `root` and `storage`
(`/config`). All lenient, as the rest of `data.rs`. The disk label is "name - size, systems"
(e.g. "sda - 50 GiB, Windows 11"), using `format_size`.

### 6. Messages (as in the web UI)

- Missing values: "Choose the product, installation disk, and authentication to continue." (only
  the missing ones), "Accept the license to continue.", "The passwords do not match.", "Enter the
  full name and username." etc.
- Disk: "Everything on sda will be deleted, including Windows 11." / "Partitions on sda are shrunk
  as needed to make room; nothing is deleted."
- Product change: "Settings not set here, such as software or network, go back to the defaults of
  the new product."

## Risks / Trade-offs

- [The web UI's quick setup is not merged and may change] → the TUI only depends on the
  server API; texts and choices are aligned again when the PR lands.
- [Custom storage or hashed passwords cannot be replaced from the TUI] → by decision (scope B);
  the JSON editor remains available from the configure menu.

## Migration Plan

Additive for users; the "no product selected" screen disappears.
