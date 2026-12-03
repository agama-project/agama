// Copyright (c) [2026] SUSE LLC
//
// All Rights Reserved.
//
// This program is free software; you can redistribute it and/or modify it
// under the terms of the GNU General Public License as published by the Free
// Software Foundation; either version 2 of the License, or (at your option)
// any later version.
//
// This program is distributed in the hope that it will be useful, but WITHOUT
// ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
// FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for
// more details.
//
// You should have received a copy of the GNU General Public License along
// with this program; if not, contact SUSE LLC.
//
// To contact SUSE LLC about this file by physical or electronic mail, you may
// find current contact information at www.suse.com.

//! Read-only network screen: how the installer is connected.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use i18n_format::i18n_format;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, StatefulWidget, Widget, Wrap},
};

use super::{
    data::{NetworkConnection, NetworkDevice, NetworkSystem, ScreenData},
    screens::{layout, render_title},
    widgets::{action_for_key, Action, Footer},
};

/// Actions of the network screen.
pub const ACTIONS: [Action; 3] = [Action::Back, Action::EditJson, Action::Quit];

/// Minimum width of the content to display the connections and the details side by side.
const SIDE_BY_SIDE_WIDTH: u16 = 78;

/// Maximum number of Wi-Fi networks displayed.
const MAX_WIFI_NETWORKS: usize = 6;

/// NetworkManager flag of an access point requiring privacy (WEP or better).
const AP_FLAG_PRIVACY: u32 = 0x1;

/// Label of a connection state.
pub fn connection_state_label(state: &str) -> String {
    match state {
        // TRANSLATORS: state of a network connection in the TUI
        "activated" => gettext("Connected"),
        // TRANSLATORS: state of a network connection in the TUI
        "activating" => gettext("Connecting"),
        // TRANSLATORS: state of a network connection in the TUI
        "deactivating" => gettext("Disconnecting"),
        // TRANSLATORS: state of a network connection in the TUI
        _ => gettext("Disconnected"),
    }
}

/// Label of an IP configuration method (e.g., "auto").
///
/// * `short`: label for the connections list.
pub fn method_label(method: Option<&str>, short: bool) -> String {
    match method {
        Some("auto") if short => {
            // TRANSLATORS: short label of the automatic (DHCP) IP configuration, keep it short
            gettext("Auto")
        }
        // TRANSLATORS: automatic IP configuration in the TUI network screen
        Some("auto") => gettext("Automatic (DHCP)"),
        // TRANSLATORS: manual (static) IP configuration in the TUI network screen
        Some("manual") => gettext("Manual"),
        // TRANSLATORS: disabled IP configuration in the TUI network screen
        Some("disabled") => gettext("Disabled"),
        // TRANSLATORS: link-local IP configuration in the TUI network screen
        Some("linkLocal") => gettext("Link-local"),
        // TRANSLATORS: ignored IPv6 configuration in the TUI network screen
        Some("ignore") => gettext("Ignored"),
        // TRANSLATORS: IPv6 configuration through DHCPv6 in the TUI network screen
        Some("dhcp") => gettext("DHCP"),
        Some(other) => other.to_string(),
        None if short => String::new(),
        // TRANSLATORS: IP configuration method not set, TUI network screen
        None => gettext("Not set"),
    }
}

/// Label of the type of a device (e.g., "ethernet").
fn device_type_label(kind: &str) -> String {
    match kind {
        // TRANSLATORS: type of network device
        "ethernet" => gettext("Ethernet"),
        // TRANSLATORS: type of network device
        "wireless" => gettext("Wi-Fi"),
        // TRANSLATORS: type of network device
        "bond" => gettext("Bond"),
        // TRANSLATORS: type of network device
        "bridge" => gettext("Bridge"),
        // TRANSLATORS: type of network device
        "vlan" => gettext("VLAN"),
        // TRANSLATORS: type of network device
        "loopback" => gettext("Loopback"),
        other => other.to_string(),
    }
}

/// Label of the connectivity state of the installer.
pub fn connectivity_label(connectivity: Option<&str>) -> String {
    match connectivity {
        // TRANSLATORS: connectivity of the installer, it reaches the Internet
        Some("full") => gettext("Full"),
        // TRANSLATORS: connectivity of the installer, it only reaches the local network
        Some("limited") => gettext("Limited"),
        // TRANSLATORS: connectivity of the installer, behind a login page
        Some("portal") => gettext("Captive portal"),
        // TRANSLATORS: connectivity of the installer
        Some("none") => gettext("Not connected"),
        // TRANSLATORS: connectivity of the installer, not known
        _ => gettext("Unknown"),
    }
}

/// Device used by a connection, if any.
pub fn device_of<'a>(
    network: &'a NetworkSystem,
    connection: &NetworkConnection,
) -> Option<&'a NetworkDevice> {
    network
        .devices
        .iter()
        .find(|d| d.connection.as_deref() == Some(connection.id.as_str()))
}

/// Details of a connection, ready to be displayed.
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionDetails {
    /// Device (e.g., "enp1s0 - Ethernet, 1000 Mb/s") or "Not in use".
    pub device: String,
    pub ipv4: String,
    pub ipv6: String,
    pub addresses: Vec<String>,
    pub gateways: Vec<String>,
    pub nameservers: Vec<String>,
}

/// Details of a connection: what is in use (the device settings, including the ones obtained
/// automatically) or, for a connection without a device, what is configured.
pub fn connection_details(
    network: &NetworkSystem,
    connection: &NetworkConnection,
) -> ConnectionDetails {
    let device = device_of(network, connection);
    let device_label = match device {
        Some(device) => {
            let mut label = format!("{} - {}", device.name, device_type_label(&device.type_));
            if let Some(speed) = device.speed.filter(|s| *s > 0) {
                // TRANSLATORS: link speed of a network device, {0} is a number
                label.push_str(&format!(", {}", i18n_format!("{0} Mb/s", speed)));
            }
            label
        }
        // TRANSLATORS: TUI network screen, the connection is not active on any device
        None => gettext("Not in use"),
    };

    let ip = device.and_then(|d| d.ip_config.as_ref());
    let pick = |in_use: Option<&Vec<String>>, configured: &Vec<String>| match in_use {
        Some(values) if !values.is_empty() => values.clone(),
        _ => configured.clone(),
    };
    let addresses = pick(ip.map(|i| &i.addresses), &connection.addresses);
    let nameservers = pick(ip.map(|i| &i.nameservers), &connection.nameservers);
    let in_use_gateways: Vec<String> = ip
        .map(|i| {
            [&i.gateway4, &i.gateway6]
                .into_iter()
                .flatten()
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let configured_gateways: Vec<String> = [&connection.gateway4, &connection.gateway6]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let gateways = pick(Some(&in_use_gateways), &configured_gateways);

    let method4 = connection
        .method4
        .as_deref()
        .or(ip.and_then(|i| i.method4.as_deref()));
    let method6 = connection
        .method6
        .as_deref()
        .or(ip.and_then(|i| i.method6.as_deref()));

    ConnectionDetails {
        device: device_label,
        ipv4: method_label(method4, false),
        ipv6: method_label(method6, false),
        addresses,
        gateways,
        nameservers,
    }
}

/// Wi-Fi network seen by the installer.
#[derive(Clone, Debug, PartialEq)]
pub struct WifiNetwork {
    pub ssid: String,
    /// Signal strength (0-100).
    pub strength: u32,
    pub security: String,
}

/// Security of an access point, from its NetworkManager flags (as the web UI does).
pub fn security_label(flags: u32, wpa_flags: u32, rsn_flags: u32) -> String {
    match (wpa_flags > 0, rsn_flags > 0) {
        (true, true) => "WPA/WPA2".to_string(),
        (false, true) => "WPA2".to_string(),
        (true, false) => "WPA".to_string(),
        (false, false) if flags & AP_FLAG_PRIVACY != 0 => "WEP".to_string(),
        // TRANSLATORS: Wi-Fi network without security
        (false, false) => gettext("Open"),
    }
}

/// Wi-Fi networks seen by the installer: one per name (the strongest access point), the strongest
/// first, hidden ones skipped.
pub fn wifi_networks(network: &NetworkSystem) -> Vec<WifiNetwork> {
    let mut networks: Vec<WifiNetwork> = vec![];
    for ap in &network.access_points {
        if ap.ssid.is_empty() {
            continue;
        }
        let candidate = WifiNetwork {
            ssid: ap.ssid.clone(),
            strength: ap.strength,
            security: security_label(ap.flags, ap.wpa_flags, ap.rsn_flags),
        };
        match networks.iter_mut().find(|n| n.ssid == ap.ssid) {
            Some(known) if known.strength < ap.strength => *known = candidate,
            Some(_) => {}
            None => networks.push(candidate),
        }
    }
    networks.sort_by(|a, b| b.strength.cmp(&a.strength).then(a.ssid.cmp(&b.ssid)));
    networks
}

/// What the user did on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkOutcome {
    None,
    Back,
    EditJson,
    Quit,
}

/// State of the network screen.
#[derive(Clone, Debug, Default)]
pub struct NetworkScreen {
    /// Identifier of the selected connection (kept when the data is refreshed).
    selected: Option<String>,
    /// First connection displayed in the list.
    offset: usize,
}

impl NetworkScreen {
    /// Index of the selected connection (the first one when the selected one is gone).
    pub fn selected_index(&self, network: &NetworkSystem) -> Option<usize> {
        if network.connections.is_empty() {
            return None;
        }
        let index = self
            .selected
            .as_ref()
            .and_then(|id| network.connections.iter().position(|c| &c.id == id));
        Some(index.unwrap_or(0))
    }

    /// Selected connection.
    pub fn selected<'a>(&self, network: &'a NetworkSystem) -> Option<&'a NetworkConnection> {
        self.selected_index(network)
            .and_then(|i| network.connections.get(i))
    }

    pub fn handle_key(&mut self, key: &KeyEvent, data: Option<&ScreenData>) -> NetworkOutcome {
        if key.kind != KeyEventKind::Press {
            return NetworkOutcome::None;
        }
        if let Some(network) = data.map(|d| &d.system.network) {
            if let Some(index) = self.selected_index(network) {
                let last = network.connections.len() - 1;
                let new_index = match key.code {
                    KeyCode::Down => Some((index + 1).min(last)),
                    KeyCode::Up => Some(index.saturating_sub(1)),
                    KeyCode::Home => Some(0),
                    KeyCode::End => Some(last),
                    _ => None,
                };
                if let Some(new_index) = new_index {
                    self.selected = Some(network.connections[new_index].id.clone());
                    return NetworkOutcome::None;
                }
            }
        }
        match action_for_key(key, &ACTIONS) {
            Some(Action::Back) => NetworkOutcome::Back,
            Some(Action::EditJson) => NetworkOutcome::EditJson,
            Some(Action::Quit) => NetworkOutcome::Quit,
            _ => NetworkOutcome::None,
        }
    }
}

/// Widget rendering the network screen.
pub struct NetworkView<'a> {
    pub data: Option<&'a ScreenData>,
    pub data_error: Option<&'a str>,
    pub product_name: Option<String>,
}

fn bold(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::default().add_modifier(Modifier::BOLD))
}

fn pad(text: &str, width: usize) -> String {
    let len = Line::from(text).width();
    format!("{}{}", text, " ".repeat(width.saturating_sub(len)))
}

/// Lines of the connections list (without the title), the selected one marked.
fn connection_lines(network: &NetworkSystem, selected: Option<usize>) -> Vec<Line<'static>> {
    let names: Vec<&str> = network.connections.iter().map(|c| c.id.as_str()).collect();
    let states: Vec<String> = network
        .connections
        .iter()
        .map(|c| connection_state_label(&c.state))
        .collect();
    let name_width = names
        .iter()
        .map(|n| Line::from(*n).width())
        .max()
        .unwrap_or(0);
    let state_width = states
        .iter()
        .map(|s| Line::from(s.as_str()).width())
        .max()
        .unwrap_or(0);
    network
        .connections
        .iter()
        .enumerate()
        .map(|(index, connection)| {
            let is_selected = selected == Some(index);
            let marker = if is_selected { "> " } else { "  " };
            let text = format!(
                "{}{}  {}  {}",
                marker,
                pad(&connection.id, name_width),
                pad(&states[index], state_width),
                method_label(connection.method4.as_deref(), true)
            );
            let text = text.trim_end().to_string();
            if is_selected {
                Line::from(bold(text))
            } else {
                Line::from(text)
            }
        })
        .collect()
}

/// Lines with the details of a connection.
fn detail_lines(network: &NetworkSystem, connection: &NetworkConnection) -> Vec<Line<'static>> {
    let details = connection_details(network, connection);
    // TRANSLATORS: TUI network screen, no addresses, gateways or DNS servers
    let none = gettext("None");
    let list = |values: &[String]| {
        if values.is_empty() {
            none.clone()
        } else {
            values.join(", ")
        }
    };
    let fields = [
        // TRANSLATORS: label in the TUI network screen
        (gettext("Device"), details.device.clone()),
        // TRANSLATORS: label in the TUI network screen
        (gettext("IPv4"), details.ipv4.clone()),
        // TRANSLATORS: label in the TUI network screen
        (gettext("IPv6"), details.ipv6.clone()),
        // TRANSLATORS: label in the TUI network screen
        (gettext("Addresses"), list(&details.addresses)),
        // TRANSLATORS: label in the TUI network screen
        (gettext("Gateway"), list(&details.gateways)),
        // TRANSLATORS: label in the TUI network screen, name servers
        (gettext("DNS"), list(&details.nameservers)),
    ];
    let label_width = fields
        .iter()
        .map(|(label, _)| Line::from(label.as_str()).width())
        .max()
        .unwrap_or(0);
    let mut lines = vec![Line::from(bold(connection.id.clone()))];
    for (label, value) in fields {
        lines.push(Line::from(vec![
            Span::raw(" "),
            bold(pad(&label, label_width)),
            Span::raw(format!("  {}", value)),
        ]));
    }
    lines
}

/// Lines of the Wi-Fi networks (without the title).
fn wifi_lines(networks: &[WifiNetwork]) -> Vec<Line<'static>> {
    let width = networks
        .iter()
        .map(|n| Line::from(n.ssid.as_str()).width())
        .max()
        .unwrap_or(0);
    networks
        .iter()
        .take(MAX_WIFI_NETWORKS)
        .map(|n| {
            Line::from(format!(
                "  {}  {:>4}  {}",
                pad(&n.ssid, width),
                format!("{}%", n.strength),
                n.security
            ))
        })
        .collect()
}

/// Renders the connections list, scrolling it to keep the selection visible.
fn render_connections(
    lines: Vec<Line<'static>>,
    selected: Option<usize>,
    offset: &mut usize,
    area: Rect,
    buf: &mut Buffer,
) {
    let height = area.height as usize;
    if height == 0 {
        return;
    }
    if let Some(selected) = selected {
        if selected < *offset {
            *offset = selected;
        } else if selected >= *offset + height {
            *offset = selected + 1 - height;
        }
    }
    *offset = (*offset).min(lines.len().saturating_sub(height));
    let visible: Vec<Line> = lines.into_iter().skip(*offset).take(height).collect();
    Paragraph::new(visible).render(area, buf);
}

impl StatefulWidget for NetworkView<'_> {
    type State = NetworkScreen;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut NetworkScreen) {
        let header = gettext(
            // TRANSLATORS: explanation at the top of the TUI network screen
            "Network of the installer (read-only). To change it, edit the JSON configuration or \
             use the web interface.",
        );
        let screen = layout(area, &header);
        render_title(self.product_name.as_deref(), screen.title, buf);
        Paragraph::new(bold(header.clone()))
            .wrap(Wrap { trim: true })
            .render(screen.header, buf);
        Footer::new(&ACTIONS).render(screen.footer, buf);

        let Some(data) = self.data else {
            let text = match self.data_error {
                Some(error) => format!(
                    "{} {}",
                    // TRANSLATORS: TUI error message, followed by the technical details
                    gettext("Could not read the installation settings:"),
                    error
                ),
                // TRANSLATORS: TUI message shown while reading data from the server
                None => gettext("Loading..."),
            };
            Paragraph::new(text)
                .wrap(Wrap { trim: true })
                .render(screen.content, buf);
            return;
        };
        let network = &data.system.network;

        let [connectivity_area, _, main_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(screen.content);
        Paragraph::new(Line::from(vec![
            // TRANSLATORS: label in the TUI network screen, followed by "Full", "Limited"...
            bold(gettext("Connectivity:")),
            Span::raw(format!(
                " {}",
                connectivity_label(network.state.connectivity.as_deref())
            )),
        ]))
        .render(connectivity_area, buf);

        let selected = state.selected_index(network);
        let list = connection_lines(network, selected);
        let details = state
            .selected(network)
            .map(|c| detail_lines(network, c))
            .unwrap_or_default();
        let wifi = wifi_lines(&wifi_networks(network));
        let wifi_height = if wifi.is_empty() {
            0
        } else {
            wifi.len() as u16 + 2
        };
        // TRANSLATORS: title of the list of network connections in the TUI
        let connections_title = gettext("Connections");
        // TRANSLATORS: title of the list of visible Wi-Fi networks in the TUI
        let wifi_title = gettext("Wi-Fi networks");

        let render_wifi = |area: Rect, buf: &mut Buffer| {
            if wifi.is_empty() {
                return;
            }
            let mut lines = vec![Line::default(), Line::from(bold(wifi_title.clone()))];
            lines.extend(wifi.iter().cloned());
            Paragraph::new(lines).render(area, buf);
        };

        if list.is_empty() {
            let [title_area, message_area, wifi_area] = Layout::vertical([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(wifi_height),
            ])
            .areas(main_area);
            Paragraph::new(bold(connections_title)).render(title_area, buf);
            Paragraph::new(format!(
                "  {}",
                // TRANSLATORS: TUI network screen without connections
                gettext("There are no network connections.")
            ))
            .render(message_area, buf);
            render_wifi(wifi_area, buf);
            return;
        }

        if main_area.width >= SIDE_BY_SIDE_WIDTH {
            let [left, _, right] = Layout::horizontal([
                Constraint::Percentage(45),
                Constraint::Length(1),
                Constraint::Fill(1),
            ])
            .areas(main_area);
            let [title_area, list_area, wifi_area] = Layout::vertical([
                Constraint::Length(1),
                Constraint::Fill(1),
                Constraint::Length(wifi_height),
            ])
            .areas(left);
            Paragraph::new(bold(connections_title)).render(title_area, buf);
            render_connections(list, selected, &mut state.offset, list_area, buf);
            render_wifi(wifi_area, buf);
            Paragraph::new(details)
                .wrap(Wrap { trim: false })
                .render(right, buf);
        } else {
            let list_height = (list.len() as u16).min(4);
            let [title_area, list_area, _, details_area, wifi_area] = Layout::vertical([
                Constraint::Length(1),
                Constraint::Length(list_height),
                Constraint::Length(1),
                Constraint::Fill(1),
                Constraint::Length(wifi_height),
            ])
            .areas(main_area);
            Paragraph::new(bold(connections_title)).render(title_area, buf);
            render_connections(list, selected, &mut state.offset, list_area, buf);
            Paragraph::new(details)
                .wrap(Wrap { trim: false })
                .render(details_area, buf);
            render_wifi(wifi_area, buf);
        }
    }
}

/// Data with network information for the tests.
#[cfg(test)]
pub fn test_network_data() -> ScreenData {
    ScreenData {
        system: serde_json::from_value(serde_json::json!({
            "network": {
                "connections": [
                    { "id": "eth0", "method4": "auto", "method6": "auto",
                      "state": "activated" },
                    { "id": "static-lan", "method4": "manual", "method6": "disabled",
                      "addresses": ["10.0.0.5/24"], "gateway4": "10.0.0.1",
                      "nameservers": ["10.0.0.1"], "state": "deactivated" }
                ],
                "devices": [
                    { "name": "enp1s0", "type": "ethernet", "connection": "eth0",
                      "state": "connected", "speed": 1000,
                      "ipConfig": { "method4": "auto", "method6": "auto",
                                    "addresses": ["192.168.122.10/24", "fe80::1/64"],
                                    "gateway4": "192.168.122.1",
                                    "nameservers": ["192.168.122.1"] } }
                ],
                "accessPoints": [
                    { "device": "wlan0", "ssid": "Guest", "strength": 35, "flags": 0,
                      "wpaFlags": 0, "rsnFlags": 0 },
                    { "device": "wlan0", "ssid": "HomeNet", "strength": 60, "flags": 1,
                      "wpaFlags": 0, "rsnFlags": 392 },
                    { "device": "wlan0", "ssid": "HomeNet", "strength": 80, "flags": 1,
                      "wpaFlags": 0, "rsnFlags": 392 },
                    { "device": "wlan0", "ssid": "", "strength": 90, "flags": 1,
                      "wpaFlags": 0, "rsnFlags": 392 }
                ],
                "state": { "connectivity": "full" }
            }
        }))
        .unwrap(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::buffer_lines;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn render(data: Option<&ScreenData>, state: &mut NetworkScreen, width: u16) -> Vec<String> {
        let area = Rect::new(0, 0, width, 24);
        let mut buf = Buffer::empty(area);
        NetworkView {
            data,
            data_error: None,
            product_name: None,
        }
        .render(area, &mut buf, state);
        buffer_lines(&buf)
    }

    #[test]
    fn test_details_of_a_dhcp_connection() {
        let data = test_network_data();
        let network = &data.system.network;
        let details = connection_details(network, &network.connections[0]);
        assert_eq!(
            details,
            ConnectionDetails {
                device: "enp1s0 - Ethernet, 1000 Mb/s".to_string(),
                ipv4: "Automatic (DHCP)".to_string(),
                ipv6: "Automatic (DHCP)".to_string(),
                addresses: vec!["192.168.122.10/24".to_string(), "fe80::1/64".to_string()],
                gateways: vec!["192.168.122.1".to_string()],
                nameservers: vec!["192.168.122.1".to_string()],
            }
        );
    }

    #[test]
    fn test_details_of_a_connection_without_device() {
        let data = test_network_data();
        let network = &data.system.network;
        let details = connection_details(network, &network.connections[1]);
        assert_eq!(details.device, "Not in use");
        assert_eq!(details.ipv4, "Manual");
        assert_eq!(details.ipv6, "Disabled");
        assert_eq!(details.addresses, ["10.0.0.5/24"]);
        assert_eq!(details.gateways, ["10.0.0.1"]);
        assert_eq!(details.nameservers, ["10.0.0.1"]);
    }

    #[test]
    fn test_labels() {
        assert_eq!(connection_state_label("activated"), "Connected");
        assert_eq!(connection_state_label("activating"), "Connecting");
        assert_eq!(connection_state_label("somethingNew"), "Disconnected");
        assert_eq!(method_label(Some("auto"), true), "Auto");
        assert_eq!(method_label(None, true), "");
        assert_eq!(method_label(None, false), "Not set");
        assert_eq!(method_label(Some("linkLocal"), false), "Link-local");
        assert_eq!(method_label(Some("other"), false), "other");
        assert_eq!(connectivity_label(Some("full")), "Full");
        assert_eq!(connectivity_label(Some("none")), "Not connected");
        assert_eq!(connectivity_label(None), "Unknown");
    }

    #[test]
    fn test_security_from_flags() {
        assert_eq!(security_label(1, 0, 392), "WPA2");
        assert_eq!(security_label(1, 392, 0), "WPA");
        assert_eq!(security_label(1, 392, 392), "WPA/WPA2");
        assert_eq!(security_label(1, 0, 0), "WEP");
        assert_eq!(security_label(0, 0, 0), "Open");
    }

    #[test]
    fn test_wifi_networks_grouped_and_sorted() {
        let data = test_network_data();
        let networks = wifi_networks(&data.system.network);
        assert_eq!(
            networks,
            [
                WifiNetwork {
                    ssid: "HomeNet".to_string(),
                    strength: 80,
                    security: "WPA2".to_string()
                },
                WifiNetwork {
                    ssid: "Guest".to_string(),
                    strength: 35,
                    security: "Open".to_string()
                },
            ]
        );
    }

    #[test]
    fn test_render_side_by_side() {
        let data = test_network_data();
        let mut state = NetworkScreen::default();
        let lines = render(Some(&data), &mut state, 80);
        let text = lines.join("\n");
        assert!(lines[2].contains("Network of the installer (read-only)."));
        assert!(text.contains("Connectivity: Full"));
        let eth0 = lines.iter().find(|l| l.contains("> eth0")).unwrap();
        assert!(eth0.contains("Connected") && eth0.contains("Auto"));
        // The details are on the same line as the title of the list.
        let title = lines.iter().find(|l| l.contains("Connections")).unwrap();
        assert!(title.contains("eth0"));
        assert!(text.contains("static-lan  Disconnected  Manual"));
        assert!(text.contains("Device     enp1s0 - Ethernet, 1000 Mb/s"));
        assert!(text.contains("192.168.122.10/24"));
        assert!(text.contains("Wi-Fi networks"));
        assert!(text.contains("HomeNet   80%  WPA2"));
        assert!(text.contains("Guest     35%  Open"));
        assert!(lines[23].contains("[B] Back  [E] Edit JSON configuration  [Q] Quit"));
    }

    #[test]
    fn test_render_stacked() {
        let data = test_network_data();
        let mut state = NetworkScreen::default();
        let lines = render(Some(&data), &mut state, 50);
        let list = lines.iter().position(|l| l.contains("> eth0")).unwrap();
        let device = lines.iter().position(|l| l.contains("enp1s0")).unwrap();
        let wifi = lines
            .iter()
            .position(|l| l.contains("Wi-Fi networks"))
            .unwrap();
        assert!(list < device && device < wifi);
    }

    #[test]
    fn test_render_without_connections_nor_wifi() {
        let data = ScreenData::default();
        let mut state = NetworkScreen::default();
        let text = render(Some(&data), &mut state, 80).join("\n");
        assert!(text.contains("There are no network connections."));
        assert!(!text.contains("Wi-Fi networks"));
        assert!(text.contains("Connectivity: Unknown"));
    }

    #[test]
    fn test_render_loading() {
        let mut state = NetworkScreen::default();
        let text = render(None, &mut state, 80).join("\n");
        assert!(text.contains("Loading..."));
    }

    #[test]
    fn test_keys() {
        let data = test_network_data();
        let mut state = NetworkScreen::default();
        let network = &data.system.network;
        assert_eq!(state.selected(network).unwrap().id, "eth0");
        assert_eq!(
            state.handle_key(&key(KeyCode::Down), Some(&data)),
            NetworkOutcome::None
        );
        assert_eq!(state.selected(network).unwrap().id, "static-lan");
        state.handle_key(&key(KeyCode::Down), Some(&data));
        assert_eq!(state.selected(network).unwrap().id, "static-lan");
        state.handle_key(&key(KeyCode::Up), Some(&data));
        assert_eq!(state.selected(network).unwrap().id, "eth0");
        assert_eq!(
            state.handle_key(&key(KeyCode::Esc), Some(&data)),
            NetworkOutcome::Back
        );
        assert_eq!(
            state.handle_key(&key(KeyCode::Char('e')), Some(&data)),
            NetworkOutcome::EditJson
        );
        assert_eq!(
            state.handle_key(&key(KeyCode::Char('q')), None),
            NetworkOutcome::Quit
        );
    }

    #[test]
    fn test_selection_kept_when_data_changes() {
        let mut data = test_network_data();
        let mut state = NetworkScreen::default();
        state.handle_key(&key(KeyCode::Down), Some(&data));
        // A new connection appears before the selected one.
        let mut first = data.system.network.connections[0].clone();
        first.id = "new".to_string();
        data.system.network.connections.insert(0, first);
        assert_eq!(
            state.selected(&data.system.network).unwrap().id,
            "static-lan"
        );
        // The selected connection disappears: the first one is selected.
        data.system.network.connections.pop();
        assert_eq!(state.selected(&data.system.network).unwrap().id, "new");
    }

    #[test]
    fn test_list_scrolls_to_the_selection() {
        let mut data = test_network_data();
        let template = data.system.network.connections[1].clone();
        for i in 0..20 {
            let mut connection = template.clone();
            connection.id = format!("conn{i}");
            data.system.network.connections.push(connection);
        }
        let mut state = NetworkScreen::default();
        for _ in 0..21 {
            state.handle_key(&key(KeyCode::Down), Some(&data));
        }
        let text = render(Some(&data), &mut state, 80).join("\n");
        assert!(text.contains("> conn19"));
        assert!(!text.contains("> eth0"));
    }
}
