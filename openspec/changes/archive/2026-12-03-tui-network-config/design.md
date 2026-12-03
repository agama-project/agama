# Design

## Context

See proposal.md for motivation and specs/ for the required behavior. This builds on the network
screen of `tui-network` (`rust/agama-cli/src/tui/network.rs`) and the form widgets of
`tui-quick-setup` (`inputs.rs`: `TextInput`, `RadioGroup`, `move_focus`, `scroll_to`).

How the web UI changes a connection (`web/src/hooks/model/config/network.ts`,
`useConnectionMutation`):

```
 current = GET /config  -> network.connections (only what the user configured)
 known   = GET /extended_config -> network.connections (every connection, complete definition)
 edited  = known[id] with the form values      (or a new connection for Wi-Fi)
 current.network.connections: replace the entry with that id, or append it
 PATCH /config { update: { network: current.network } }
```

Server facts:

- The patch replaces the whole `network.connections` list (the update wins in the config merge,
  `agama-manager/src/service.rs`), so the list sent must include the connections already
  configured.
- The network service replaces a connection with the entry received (`update_state` →
  `update_connection`), so the entry must be the complete definition, not only the changed fields.
- Web UI form semantics (`connection-form/transformations.ts`): "Automatic" and "Automatic +
  manual" are method `auto` (the latter with addresses), "Manual" is `manual`, "Disabled" is
  `disabled`; gateways are only kept with addresses; addresses without a prefix get the classful
  prefix for IPv4 (/8, /16, /24) and /64 for IPv6 (`utils/network.ts`).
- Wi-Fi (`WifiConnectionForm.tsx`): a connection with `id` = SSID and
  `wireless: { ssid, security: "wpa-psk" | "none", password, mode: "infrastructure" }`; the
  security is preset to `wpa-psk` when the network offers WPA or WPA2.

## Goals / Non-Goals

**Goals:**

- Same resulting configuration as the web UI for editing the IP settings of a plain connection
  and joining a Wi-Fi network.

**Non-Goals:**

- A Rust port of the web's `placeConnection` for nested ports (bonds and bridges are read-only).

## Decisions

### 1. Building the request

```
 extended = GET /extended_config .network.connections      (fetched when Accept is pressed)
 base     = extended[id]  (edit)   |  { id: ssid, wireless: {...} }  (Wi-Fi; or extended[ssid]
                                                                      with a new wireless part)
 entry    = base + form values: method4/6, addresses (v4 then v6), gateway4/6 (only with
            addresses of that family), nameservers, dnsSearchList
 network  = GET /config .network (or {}), connections: replace id or append entry
 PATCH /config { "network": network }
```

Pure functions in a new `network_config.rs` (`connection_form_values(entry)`,
`apply_form(entry, values)`, `wifi_entry(ssid, security, password, existing)`,
`network_update(current_network, entry)`, `validate(values)`), tested without the app. The JSON is
handled as `serde_json::Value` so unknown fields of the definition are kept untouched.

Not editable: connections with `bond` or `bridge`, and ports (connections listed in a controller's
ports in the extended config). Enter on them shows a message pointing to the JSON editor and the
web interface.

### 2. Forms

The network screen gets a `form: Option<NetworkForm>` (`Connection(ConnectionForm)` or
`Wifi(WifiForm)`, in `network_form.rs`) drawn in the content area instead of the lists, with the
footer `[Enter] Accept` / `[Enter] Connect` and `[Esc] Cancel`. Enter is used instead of a letter
because most fields are text inputs, where letters are typed.

- Connection form fields, in focus order: IPv4 mode (radio, 4 options), IPv4 addresses and
  gateway (only for the modes with manual settings), IPv6 the same, DNS servers, search domains.
  Lists are entered separated by commas (or spaces) in one text input. Problems are listed below
  the form, as in quick setup. A method the form does not offer (e.g., IPv6 "linkLocal") leaves
  the mode unselected, with a note, and is kept unless another mode is chosen. "Automatic +
  manual" and "Manual" need at least one address; unlike the web UI, a gateway is not required
  (static setups without a gateway are valid).
- Wi-Fi form: the network name (fixed), security radio ("None", "WPA & WPA2 Personal"), masked
  password (only for WPA), the warning for networks without protection.
- Letters are typed into the inputs; Ctrl+C quits. On the lists, the footer offers `[Enter] Edit`
  or `[Enter] Connect`, `[Tab] Switch` (between the connections and the Wi-Fi networks, when
  there are any), Back, Edit JSON and Quit.

### 3. Sending and coming back

The app fetches `/extended_config` and `/config` (`Backend::fetch_network_configs`), builds the
patch, and sends it through `start_operation`, then sets `resume_screen = Network` so that, once
Agama is idle (or the operation times out), the network screen is displayed again (`decide()`
keeps it). On success the form is closed and the changed connection is selected in the
connections list, so its new details are displayed; after a timeout the data is read again, as
Agama may apply network changes without getting busy. On error the message is shown and the form
stays.

### 4. Remote session warning

`--host` is resolved once at start-up (`tokio::net::lookup_host`, with a timeout; nothing when the
TUI is local) into `AppSettings::remote_addresses`. Before sending, if one of those addresses is
in use by the connection's device (or configured in the connection), a dialog "Change the
connection in use?" with Confirm / Back is shown (`Overlay::ConfirmNetworkChange`, holding the
update). Joining a Wi-Fi network does not
change an existing connection and needs no warning unless the SSID matches an existing
connection in use.

## Risks / Trade-offs

- [The session is cut anyway after confirming] → expected; the TUI exits with the lost-connection
  message as today, and the change is already applied.
- [Editing a connection that is also in `/config` with fields the TUI does not know] → the entry
  is taken from the extended config and only the form fields are replaced; other fields stay.
- [A Wi-Fi password is sent in the configuration] → as the web UI does; it is masked on screen.
