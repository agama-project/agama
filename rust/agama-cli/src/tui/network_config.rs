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

//! Network changes made from the TUI: the values of the forms and how they become the
//! configuration sent to Agama (as the web UI does it).
//!
//! Agama replaces the whole list of connections of the configuration with the one received, and
//! each connection with its new definition, so the request includes the connections already
//! configured and the complete definition of the changed one (see [network_update]).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use gettextrs::gettext;
use i18n_format::i18n_format;
use serde_json::{json, Map, Value};

/// IP configuration mode offered by the connection form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpMode {
    /// Automatic (DHCP, SLAAC...).
    Automatic,
    /// Automatic plus some addresses set by the user.
    AutomaticManual,
    Manual,
    Disabled,
}

/// Modes in the order the form displays them.
pub const IP_MODES: [IpMode; 4] = [
    IpMode::Automatic,
    IpMode::AutomaticManual,
    IpMode::Manual,
    IpMode::Disabled,
];

impl IpMode {
    pub fn label(&self) -> String {
        match self {
            // TRANSLATORS: IP mode in the TUI connection form
            IpMode::Automatic => gettext("Automatic"),
            // TRANSLATORS: IP mode in the TUI connection form, automatic plus addresses set by
            // the user
            IpMode::AutomaticManual => gettext("Automatic + manual"),
            // TRANSLATORS: IP mode in the TUI connection form
            IpMode::Manual => gettext("Manual"),
            // TRANSLATORS: IP mode in the TUI connection form
            IpMode::Disabled => gettext("Disabled"),
        }
    }

    /// Whether the user enters addresses (and a gateway) in this mode.
    pub fn has_manual_settings(&self) -> bool {
        matches!(self, IpMode::AutomaticManual | IpMode::Manual)
    }

    fn method(&self) -> &'static str {
        match self {
            IpMode::Automatic | IpMode::AutomaticManual => "auto",
            IpMode::Manual => "manual",
            IpMode::Disabled => "disabled",
        }
    }

    /// Mode of a configuration method. `None` for the methods the form does not offer (e.g.,
    /// "linkLocal"), which are kept as they are.
    fn from_method(method: Option<&str>, has_addresses: bool) -> Option<Self> {
        match method {
            None | Some("auto") if has_addresses => Some(IpMode::AutomaticManual),
            None | Some("auto") => Some(IpMode::Automatic),
            Some("manual") => Some(IpMode::Manual),
            Some("disabled") => Some(IpMode::Disabled),
            Some(_) => None,
        }
    }
}

/// IP version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    fn of(address: &str) -> Self {
        if address.contains(':') {
            Family::V6
        } else {
            Family::V4
        }
    }

    fn suffix(&self) -> &'static str {
        match self {
            Family::V4 => "4",
            Family::V6 => "6",
        }
    }

    fn parse(&self, text: &str) -> Option<IpAddr> {
        match self {
            Family::V4 => text.parse::<Ipv4Addr>().ok().map(IpAddr::V4),
            Family::V6 => text.parse::<Ipv6Addr>().ok().map(IpAddr::V6),
        }
    }
}

/// Values of one IP version in the connection form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IpValues {
    /// `None` when the connection uses a method the form does not offer.
    pub mode: Option<IpMode>,
    /// Addresses, separated by commas or spaces.
    pub addresses: String,
    pub gateway: String,
}

/// Values of the connection form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectionValues {
    pub ipv4: IpValues,
    pub ipv6: IpValues,
    /// DNS servers, separated by commas or spaces.
    pub nameservers: String,
    /// DNS search domains, separated by commas or spaces.
    pub search_domains: String,
}

impl ConnectionValues {
    fn family(&self, family: Family) -> &IpValues {
        match family {
            Family::V4 => &self.ipv4,
            Family::V6 => &self.ipv6,
        }
    }
}

/// Splits a list entered in an input (separated by commas or spaces).
pub fn split_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Values of the form for a connection definition (as `/extended_config` gives it).
pub fn connection_values(definition: &Value) -> ConnectionValues {
    let addresses = strings(definition.get("addresses"));
    let family_values = |family: Family| {
        let own: Vec<&str> = addresses
            .iter()
            .filter(|a| Family::of(a) == family)
            .map(String::as_str)
            .collect();
        let method = definition
            .get(format!("method{}", family.suffix()))
            .and_then(Value::as_str);
        IpValues {
            mode: IpMode::from_method(method, !own.is_empty()),
            addresses: own.join(", "),
            gateway: definition
                .get(format!("gateway{}", family.suffix()))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }
    };
    let search = match definition.get("dnsSearchList") {
        Some(list) => strings(Some(list)),
        None => strings(definition.get("dnsSearchlist")),
    };
    ConnectionValues {
        ipv4: family_values(Family::V4),
        ipv6: family_values(Family::V6),
        nameservers: strings(definition.get("nameservers")).join(", "),
        search_domains: search.join(", "),
    }
}

/// Default prefix of an address without one: by address class for IPv4 (as the web UI does),
/// 64 for IPv6.
pub fn default_prefix(address: &IpAddr) -> u8 {
    match address {
        IpAddr::V4(ip) => match ip.octets()[0] {
            1..=127 => 8,
            128..=191 => 16,
            _ => 24,
        },
        IpAddr::V6(_) => 64,
    }
}

/// Address with its prefix ("192.168.1.10/24"), adding the default one when missing. `None` if
/// the text is not a valid address of that IP version.
pub fn parse_address(text: &str, family: Family) -> Option<String> {
    let (address, prefix) = match text.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (text, None),
    };
    let ip = family.parse(address)?;
    let max = match family {
        Family::V4 => 32,
        Family::V6 => 128,
    };
    let prefix = match prefix {
        Some(prefix) if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) => {
            prefix.parse::<u8>().ok().filter(|p| *p <= max)?
        }
        Some(_) => return None,
        None => default_prefix(&ip),
    };
    Some(format!("{ip}/{prefix}"))
}

/// Whether the text is a valid DNS search domain (RFC 1123 labels, as the web UI checks).
pub fn is_valid_search_domain(text: &str) -> bool {
    let text = text.strip_suffix('.').unwrap_or(text);
    !text.is_empty()
        && text.len() <= 253
        && text.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

/// Problems of the connection form values (empty if they can be sent).
pub fn validate(values: &ConnectionValues) -> Vec<String> {
    let mut problems = vec![];
    for family in [Family::V4, Family::V6] {
        let ip = values.family(family);
        if !ip.mode.is_some_and(|m| m.has_manual_settings()) {
            continue;
        }
        let addresses = split_list(&ip.addresses);
        let invalid: Vec<&str> = addresses
            .iter()
            .filter(|a| parse_address(a, family).is_none())
            .map(String::as_str)
            .collect();
        if !invalid.is_empty() {
            let list = invalid.join(", ");
            problems.push(match family {
                // TRANSLATORS: TUI connection form error, {0} is what the user entered
                Family::V4 => i18n_format!("Invalid IPv4 address: {0}", list),
                // TRANSLATORS: TUI connection form error, {0} is what the user entered
                Family::V6 => i18n_format!("Invalid IPv6 address: {0}", list),
            });
        } else if addresses.is_empty() {
            problems.push(match family {
                // TRANSLATORS: TUI connection form error
                Family::V4 => gettext("Enter at least one IPv4 address."),
                // TRANSLATORS: TUI connection form error
                Family::V6 => gettext("Enter at least one IPv6 address."),
            });
        }
        let gateway = ip.gateway.trim();
        if !gateway.is_empty() && family.parse(gateway).is_none() {
            problems.push(match family {
                // TRANSLATORS: TUI connection form error, {0} is what the user entered
                Family::V4 => i18n_format!("Invalid IPv4 gateway: {0}", gateway),
                // TRANSLATORS: TUI connection form error, {0} is what the user entered
                Family::V6 => i18n_format!("Invalid IPv6 gateway: {0}", gateway),
            });
        }
    }
    let invalid: Vec<String> = split_list(&values.nameservers)
        .into_iter()
        .filter(|s| s.parse::<IpAddr>().is_err())
        .collect();
    if !invalid.is_empty() {
        // TRANSLATORS: TUI connection form error, {0} is what the user entered
        problems.push(i18n_format!("Invalid DNS server: {0}", invalid.join(", ")));
    }
    let invalid: Vec<String> = split_list(&values.search_domains)
        .into_iter()
        .filter(|s| !is_valid_search_domain(s))
        .collect();
    if !invalid.is_empty() {
        // TRANSLATORS: TUI connection form error, {0} is what the user entered
        problems.push(i18n_format!(
            "Invalid search domain: {0}",
            invalid.join(", ")
        ));
    }
    problems
}

fn set_or_remove(object: &mut Map<String, Value>, key: &str, values: Vec<String>) {
    if values.is_empty() {
        object.remove(key);
    } else {
        object.insert(key.to_string(), json!(values));
    }
}

/// Applies the (valid) form values to a connection definition, keeping everything else.
///
/// As in the web UI, the gateway of an IP version is only kept when it has addresses.
pub fn apply_values(definition: &Value, values: &ConnectionValues) -> Value {
    let mut definition = definition.clone();
    let current = strings(definition.get("addresses"));
    let Some(object) = definition.as_object_mut() else {
        return definition;
    };
    let mut addresses = vec![];
    for family in [Family::V4, Family::V6] {
        let ip = values.family(family);
        let suffix = family.suffix();
        let Some(mode) = ip.mode else {
            // A method the form does not offer: kept as it is.
            addresses.extend(current.iter().filter(|a| Family::of(a) == family).cloned());
            continue;
        };
        object.insert(format!("method{suffix}"), json!(mode.method()));
        let own: Vec<String> = if mode.has_manual_settings() {
            split_list(&ip.addresses)
                .iter()
                .filter_map(|a| parse_address(a, family))
                .collect()
        } else {
            vec![]
        };
        let gateway_key = format!("gateway{suffix}");
        let gateway = ip.gateway.trim();
        if own.is_empty() || gateway.is_empty() {
            object.remove(&gateway_key);
        } else {
            object.insert(gateway_key, json!(gateway));
        }
        addresses.extend(own);
    }
    set_or_remove(object, "addresses", addresses);
    set_or_remove(object, "nameservers", split_list(&values.nameservers));
    object.remove("dnsSearchlist");
    set_or_remove(object, "dnsSearchList", split_list(&values.search_domains));
    definition
}

/// Security of a Wi-Fi connection offered by the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiSecurity {
    None,
    WpaPersonal,
}

/// Securities in the order the form displays them.
pub const WIFI_SECURITIES: [WifiSecurity; 2] = [WifiSecurity::None, WifiSecurity::WpaPersonal];

impl WifiSecurity {
    pub fn label(&self) -> String {
        match self {
            // TRANSLATORS: Wi-Fi security in the TUI, no protection
            WifiSecurity::None => gettext("None"),
            // TRANSLATORS: Wi-Fi security in the TUI
            WifiSecurity::WpaPersonal => gettext("WPA & WPA2 Personal"),
        }
    }

    /// Security preset for a network, from what it offers (as the web UI does).
    pub fn preset(protected: bool) -> Self {
        if protected {
            WifiSecurity::WpaPersonal
        } else {
            WifiSecurity::None
        }
    }

    fn id(&self) -> &'static str {
        match self {
            WifiSecurity::None => "none",
            WifiSecurity::WpaPersonal => "wpa-psk",
        }
    }
}

/// Problems of the Wi-Fi form values (empty if they can be sent).
pub fn validate_wifi(security: WifiSecurity, password: &str) -> Vec<String> {
    if security == WifiSecurity::WpaPersonal && password.is_empty() {
        // TRANSLATORS: TUI Wi-Fi form error
        vec![gettext("Enter the password of the network.")]
    } else {
        vec![]
    }
}

/// Connection to join a Wi-Fi network: named after it, with automatic IP settings. When there
/// is a connection with that name already, only its wireless settings are replaced.
pub fn wifi_definition(
    ssid: &str,
    security: WifiSecurity,
    password: &str,
    existing: Option<&Value>,
) -> Value {
    let mut wireless = json!({
        "ssid": ssid,
        "security": security.id(),
        "mode": "infrastructure",
    });
    if security == WifiSecurity::WpaPersonal {
        wireless["password"] = json!(password);
    }
    let mut definition = match existing {
        Some(existing) if existing.is_object() => existing.clone(),
        _ => json!({ "id": ssid, "method4": "auto", "method6": "auto" }),
    };
    definition["wireless"] = wireless;
    definition
}

/// Connections of a `network` section (of `/config` or `/extended_config`).
fn connections(network: Option<&Value>) -> &[Value] {
    network
        .and_then(|n| n.get("connections"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// Connection with the given id in a `network` section.
pub fn find_connection<'a>(network: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    connections(network)
        .iter()
        .find(|c| c.get("id").and_then(Value::as_str) == Some(id))
}

/// Why a connection cannot be edited from the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotEditable {
    /// A bond or a bridge.
    Controller,
    /// Not a connection of its own (e.g., a port of a bond) or not known.
    Unknown,
}

/// Definition of a connection to edit, from the `network` section of `/extended_config`.
pub fn editable_definition<'a>(
    extended_network: Option<&'a Value>,
    id: &str,
) -> Result<&'a Value, NotEditable> {
    let definition = find_connection(extended_network, id).ok_or(NotEditable::Unknown)?;
    let present = |key: &str| definition.get(key).is_some_and(|v| !v.is_null());
    if present("bond") || present("bridge") {
        return Err(NotEditable::Controller);
    }
    Ok(definition)
}

/// `network` section to send: the configured one (from `/config`), with the definition
/// replacing the connection with the same id, or added.
pub fn network_update(configured_network: Option<&Value>, definition: Value) -> Value {
    let mut network = match configured_network {
        Some(network) if network.is_object() => network.clone(),
        _ => json!({}),
    };
    let id = definition.get("id").cloned();
    let mut list = connections(Some(&network)).to_vec();
    match list.iter_mut().find(|c| c.get("id") == id.as_ref()) {
        Some(connection) => *connection = definition,
        None => list.push(definition),
    }
    network["connections"] = json!(list);
    network
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dhcp() -> Value {
        json!({ "id": "eth0", "interface": "enp1s0", "method4": "auto", "method6": "auto",
                "ignoreAutoDns": false, "persistent": true })
    }

    #[test]
    fn test_values_of_a_dhcp_connection() {
        let values = connection_values(&dhcp());
        assert_eq!(values.ipv4.mode, Some(IpMode::Automatic));
        assert_eq!(values.ipv6.mode, Some(IpMode::Automatic));
        assert_eq!(values.ipv4.addresses, "");
        assert_eq!(values.nameservers, "");
        // No method means automatic.
        assert_eq!(
            connection_values(&json!({ "id": "x" })).ipv4.mode,
            Some(IpMode::Automatic)
        );
    }

    #[test]
    fn test_values_of_a_static_connection() {
        let values = connection_values(&json!({
            "id": "lan", "method4": "manual", "method6": "auto",
            "addresses": ["10.0.0.5/24", "fd00::5/64"], "gateway4": "10.0.0.1",
            "nameservers": ["10.0.0.1", "fd00::1"], "dnsSearchList": ["example.net"]
        }));
        assert_eq!(
            values.ipv4,
            IpValues {
                mode: Some(IpMode::Manual),
                addresses: "10.0.0.5/24".to_string(),
                gateway: "10.0.0.1".to_string(),
            }
        );
        assert_eq!(values.ipv6.mode, Some(IpMode::AutomaticManual));
        assert_eq!(values.ipv6.addresses, "fd00::5/64");
        assert_eq!(values.nameservers, "10.0.0.1, fd00::1");
        assert_eq!(values.search_domains, "example.net");
    }

    #[test]
    fn test_values_of_other_methods() {
        let values = connection_values(&json!({
            "id": "x", "method4": "disabled", "method6": "linkLocal"
        }));
        assert_eq!(values.ipv4.mode, Some(IpMode::Disabled));
        assert_eq!(values.ipv6.mode, None);
        let values = connection_values(&json!({ "id": "x", "dnsSearchlist": ["a.org"] }));
        assert_eq!(values.search_domains, "a.org");
    }

    #[test]
    fn test_apply_static_settings_keeps_the_rest() {
        let mut values = connection_values(&dhcp());
        values.ipv4 = IpValues {
            mode: Some(IpMode::Manual),
            addresses: "192.168.1.10/24".to_string(),
            gateway: "192.168.1.1".to_string(),
        };
        values.nameservers = "192.168.1.1, 1.1.1.1".to_string();
        values.search_domains = "example.net".to_string();
        let result = apply_values(&dhcp(), &values);
        assert_eq!(
            result,
            json!({ "id": "eth0", "interface": "enp1s0", "method4": "manual", "method6": "auto",
                    "addresses": ["192.168.1.10/24"], "gateway4": "192.168.1.1",
                    "nameservers": ["192.168.1.1", "1.1.1.1"],
                    "dnsSearchList": ["example.net"],
                    "ignoreAutoDns": false, "persistent": true })
        );
    }

    #[test]
    fn test_apply_back_to_dhcp_removes_the_manual_settings() {
        let definition = json!({
            "id": "lan", "method4": "manual", "method6": "disabled",
            "addresses": ["10.0.0.5/24"], "gateway4": "10.0.0.1",
            "nameservers": ["10.0.0.1"], "dnsSearchlist": ["old.org"], "mtu": 9000
        });
        let mut values = connection_values(&definition);
        values.ipv4.mode = Some(IpMode::Automatic);
        values.nameservers = String::new();
        values.search_domains = String::new();
        assert_eq!(
            apply_values(&definition, &values),
            json!({ "id": "lan", "method4": "auto", "method6": "disabled", "mtu": 9000 })
        );
    }

    #[test]
    fn test_apply_automatic_plus_manual_and_default_prefixes() {
        let mut values = connection_values(&dhcp());
        values.ipv4 = IpValues {
            mode: Some(IpMode::AutomaticManual),
            addresses: "192.168.1.10 10.1.1.1".to_string(),
            gateway: String::new(),
        };
        values.ipv6 = IpValues {
            mode: Some(IpMode::Manual),
            addresses: "fd00::5".to_string(),
            gateway: "fd00::1".to_string(),
        };
        let result = apply_values(&dhcp(), &values);
        assert_eq!(result["method4"], "auto");
        assert_eq!(result["method6"], "manual");
        assert_eq!(
            result["addresses"],
            json!(["192.168.1.10/24", "10.1.1.1/8", "fd00::5/64"])
        );
        assert!(result.get("gateway4").is_none());
        assert_eq!(result["gateway6"], "fd00::1");
    }

    #[test]
    fn test_apply_keeps_the_methods_the_form_does_not_offer() {
        let definition = json!({
            "id": "x", "method4": "auto", "method6": "linkLocal",
            "addresses": ["fe80::5/64"], "gateway6": "fe80::1"
        });
        let mut values = connection_values(&definition);
        values.ipv4.mode = Some(IpMode::Disabled);
        let result = apply_values(&definition, &values);
        assert_eq!(result["method4"], "disabled");
        assert_eq!(result["method6"], "linkLocal");
        assert_eq!(result["addresses"], json!(["fe80::5/64"]));
        assert_eq!(result["gateway6"], "fe80::1");
    }

    #[test]
    fn test_gateway_without_addresses_is_dropped() {
        let mut values = connection_values(&dhcp());
        values.ipv4.gateway = "192.168.1.1".to_string();
        let result = apply_values(&dhcp(), &values);
        assert!(result.get("gateway4").is_none());
    }

    #[test]
    fn test_default_prefixes() {
        let prefix = |a: &str| default_prefix(&a.parse().unwrap());
        assert_eq!(prefix("10.0.0.1"), 8);
        assert_eq!(prefix("127.0.0.1"), 8);
        assert_eq!(prefix("172.16.0.1"), 16);
        assert_eq!(prefix("191.1.1.1"), 16);
        assert_eq!(prefix("192.168.1.10"), 24);
        assert_eq!(prefix("0.1.2.3"), 24);
        assert_eq!(prefix("fd00::1"), 64);
    }

    #[test]
    fn test_parse_address() {
        assert_eq!(
            parse_address("192.168.1.10", Family::V4).as_deref(),
            Some("192.168.1.10/24")
        );
        assert_eq!(
            parse_address("10.0.0.1/16", Family::V4).as_deref(),
            Some("10.0.0.1/16")
        );
        assert_eq!(parse_address("192.168.1.300", Family::V4), None);
        assert_eq!(parse_address("10.0.0.1/33", Family::V4), None);
        assert_eq!(parse_address("10.0.0.1/", Family::V4), None);
        assert_eq!(parse_address("10.0.0.1/a", Family::V4), None);
        assert_eq!(parse_address("fd00::1", Family::V4), None);
        assert_eq!(
            parse_address("fd00::1/48", Family::V6).as_deref(),
            Some("fd00::1/48")
        );
        assert_eq!(parse_address("fd00::1/129", Family::V6), None);
        assert_eq!(parse_address("10.0.0.1", Family::V6), None);
    }

    #[test]
    fn test_search_domains() {
        assert!(is_valid_search_domain("example.net"));
        assert!(is_valid_search_domain("my-lab.example.net."));
        assert!(is_valid_search_domain("localdomain"));
        assert!(!is_valid_search_domain("-bad.net"));
        assert!(!is_valid_search_domain("bad..net"));
        assert!(!is_valid_search_domain("bad_name.net"));
        assert!(!is_valid_search_domain(&"a".repeat(64)));
    }

    fn manual(addresses: &str, gateway: &str) -> IpValues {
        IpValues {
            mode: Some(IpMode::Manual),
            addresses: addresses.to_string(),
            gateway: gateway.to_string(),
        }
    }

    #[test]
    fn test_validate() {
        let mut values = connection_values(&dhcp());
        assert!(validate(&values).is_empty());

        values.ipv4 = manual("192.168.1.300", "");
        assert_eq!(validate(&values), ["Invalid IPv4 address: 192.168.1.300"]);
        values.ipv4 = manual("", "");
        assert_eq!(validate(&values), ["Enter at least one IPv4 address."]);
        values.ipv4.mode = Some(IpMode::AutomaticManual);
        assert_eq!(validate(&values), ["Enter at least one IPv4 address."]);
        values.ipv4 = manual("192.168.1.10", "192.168.1.256");
        assert_eq!(validate(&values), ["Invalid IPv4 gateway: 192.168.1.256"]);
        values.ipv4 = manual("192.168.1.10", "192.168.1.1");
        values.ipv6 = manual("fd00::5, x::y", "10.0.0.1");
        assert_eq!(
            validate(&values),
            [
                "Invalid IPv6 address: x::y",
                "Invalid IPv6 gateway: 10.0.0.1"
            ]
        );
        values.ipv6 = manual("", "");
        assert_eq!(validate(&values), ["Enter at least one IPv6 address."]);
        values.ipv6.mode = Some(IpMode::Disabled);
        values.nameservers = "1.1.1.1 fd00::1 dns.example.net".to_string();
        values.search_domains = "example.net, bad_domain".to_string();
        assert_eq!(
            validate(&values),
            [
                "Invalid DNS server: dns.example.net",
                "Invalid search domain: bad_domain"
            ]
        );
    }

    #[test]
    fn test_hidden_inputs_are_not_validated() {
        let mut values = connection_values(&dhcp());
        values.ipv4.addresses = "garbage".to_string();
        values.ipv4.gateway = "garbage".to_string();
        assert!(validate(&values).is_empty());
    }

    #[test]
    fn test_wifi_definition() {
        assert_eq!(
            wifi_definition("HomeNet", WifiSecurity::WpaPersonal, "s3cret", None),
            json!({ "id": "HomeNet", "method4": "auto", "method6": "auto",
                    "wireless": { "ssid": "HomeNet", "security": "wpa-psk",
                                  "password": "s3cret", "mode": "infrastructure" } })
        );
        assert_eq!(
            wifi_definition("Guest", WifiSecurity::None, "ignored", None)["wireless"],
            json!({ "ssid": "Guest", "security": "none", "mode": "infrastructure" })
        );
        // An existing connection keeps its other settings.
        let existing = json!({ "id": "HomeNet", "method4": "manual",
                               "addresses": ["10.0.0.5/24"],
                               "wireless": { "ssid": "HomeNet", "security": "none",
                                             "bssid": "00:11:22:33:44:55" } });
        let result = wifi_definition("HomeNet", WifiSecurity::WpaPersonal, "pw", Some(&existing));
        assert_eq!(result["method4"], "manual");
        assert_eq!(result["addresses"], json!(["10.0.0.5/24"]));
        assert_eq!(
            result["wireless"],
            json!({ "ssid": "HomeNet", "security": "wpa-psk", "password": "pw",
                    "mode": "infrastructure" })
        );
    }

    #[test]
    fn test_wifi_validation_and_preset() {
        assert_eq!(
            validate_wifi(WifiSecurity::WpaPersonal, ""),
            ["Enter the password of the network."]
        );
        assert!(validate_wifi(WifiSecurity::WpaPersonal, "pw").is_empty());
        assert!(validate_wifi(WifiSecurity::None, "").is_empty());
        assert_eq!(WifiSecurity::preset(true), WifiSecurity::WpaPersonal);
        assert_eq!(WifiSecurity::preset(false), WifiSecurity::None);
    }

    #[test]
    fn test_network_update() {
        let configured = json!({
            "connections": [
                { "id": "eth0", "method4": "auto" },
                { "id": "other", "method4": "disabled" }
            ]
        });
        let definition = json!({ "id": "eth0", "method4": "manual" });
        assert_eq!(
            network_update(Some(&configured), definition),
            json!({ "connections": [
                { "id": "eth0", "method4": "manual" },
                { "id": "other", "method4": "disabled" }
            ] })
        );
        let definition = json!({ "id": "HomeNet" });
        let result = network_update(Some(&configured), definition);
        assert_eq!(result["connections"].as_array().unwrap().len(), 3);
        assert_eq!(result["connections"][2]["id"], "HomeNet");
        // Nothing configured yet.
        assert_eq!(
            network_update(None, json!({ "id": "eth0" })),
            json!({ "connections": [{ "id": "eth0" }] })
        );
        assert_eq!(
            network_update(Some(&Value::Null), json!({ "id": "eth0" })),
            json!({ "connections": [{ "id": "eth0" }] })
        );
    }

    #[test]
    fn test_editable_definition() {
        let network = json!({
            "connections": [
                dhcp(),
                { "id": "bond0", "bond": { "mode": "active-backup",
                                           "ports": [{ "id": "eth1" }] } },
                { "id": "br0", "bridge": { "ports": [] } },
                { "id": "vlan10", "vlan": { "id": 10, "parent": "eth0" } }
            ]
        });
        assert_eq!(editable_definition(Some(&network), "eth0"), Ok(&dhcp()));
        assert!(editable_definition(Some(&network), "vlan10").is_ok());
        assert_eq!(
            editable_definition(Some(&network), "bond0"),
            Err(NotEditable::Controller)
        );
        assert_eq!(
            editable_definition(Some(&network), "br0"),
            Err(NotEditable::Controller)
        );
        // A port is nested in its controller.
        assert_eq!(
            editable_definition(Some(&network), "eth1"),
            Err(NotEditable::Unknown)
        );
        assert_eq!(editable_definition(None, "eth0"), Err(NotEditable::Unknown));
    }
}
