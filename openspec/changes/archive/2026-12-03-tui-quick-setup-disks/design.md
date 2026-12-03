# Design

## Context

See proposal.md for motivation and specs/ for the required behavior. This fixes quick setup from
`tui-quick-setup` (`rust/agama-cli/src/tui/`); it was found while applying `tui-network`.

## Goals / Non-Goals

**Goals:**

- Offer the disks in quick setup for a new installation, before any product is set.

**Non-Goals:**

- Server changes, or reading the disks again when they are already known.

## Decisions

### 1. Ask Agama to probe the storage

Agama only lists the storage devices in `/system` once it has probed them (the storage section is
absent until then), and it only probes them while applying a configuration with a product. So,
without a product, quick setup had no disks to offer. When quick setup is displayed without a
product and the data has no storage section, the app sends `POST /action
{"probe": {"only": ["storage"]}}` once per session. Agama gets busy (monitor), quick setup comes
back with its state (the "back after the monitor" logic) and the refreshed data lists the disks;
a single candidate disk is then preselected. Probing may activate devices and ask questions (e.g.
an encryption password), which are answered on the monitor as usual.

The data tells whether the disks were read: `StorageSystem.probed` is true only when the storage
section is present in `/system` (the server leaves it out until it has probed).

*Alternatives*: deferring the disk choice until the product is set (no disk choice on the first
pass), or probing at server startup (outside the TUI).

## Risks / Trade-offs

- [Probing may activate devices and ask questions before Continue] → they are answered on the
  monitor, as when Agama probes after the product is set.
- [The web UI's quick setup reads the disks the same way, so it likely has the same gap] → worth
  reporting to the authors of PR#4249; the TUI does not depend on how it gets fixed there.
