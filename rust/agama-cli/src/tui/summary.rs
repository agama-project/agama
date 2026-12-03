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

//! Sections of the overview summary.
//!
//! The content is based on the summaries of the web UI overview page.

use agama_lib::monitor::InstallationStatus;
use agama_utils::api::Scope;
use gettextrs::gettext;
use i18n_format::{i18n_format, i18n_nformat};

use super::data::{is_present, ScreenData};

/// A section of the overview summary.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub value: String,
    pub description: Option<String>,
    pub has_issues: bool,
}

impl Section {
    fn new(title: String, value: String, description: Option<String>) -> Self {
        Self {
            title,
            value,
            description,
            has_issues: false,
        }
    }

    fn with_issues(mut self, has_issues: bool) -> Self {
        self.has_issues = has_issues;
        self
    }
}

/// Builds the sections of the overview summary.
pub fn sections(status: &InstallationStatus, data: &ScreenData) -> Vec<Section> {
    let has_issues = |scopes: &[Scope]| status.issues.iter().any(|i| scopes.contains(&i.scope));

    let mut sections = vec![system(status, data), l10n(data, has_issues(&[Scope::L10n]))];
    if let Some(registration) = registration(status, data) {
        sections.push(registration.with_issues(has_issues(&[Scope::Product])));
    }
    sections.push(users(data).with_issues(has_issues(&[Scope::Users])));
    sections.push(network(data));
    sections.push(storage(data, has_issues(&[Scope::Storage, Scope::ZFCP])));
    sections.push(software(status, data, has_issues(&[Scope::Software])));
    sections
}

fn system(status: &InstallationStatus, data: &ScreenData) -> Section {
    let hostname = data
        .proposal
        .hostname
        .as_ref()
        .map(|h| {
            h.r#static
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or(h.hostname.clone())
        })
        .filter(|h| !h.is_empty())
        .unwrap_or(status.system_info.hostname.clone());

    let servers: Vec<&str> = data
        .config
        .ntp
        .as_ref()
        .map(|n| n.sources.iter().map(|s| s.address.as_str()).collect())
        .unwrap_or_default();

    let ntp = match servers.len() {
        // TRANSLATORS: shown when using the product default NTP servers
        0 => gettext("Default NTP"),
        // TRANSLATORS: {0} is the NTP server address
        1 => i18n_format!("Using {0} as NTP server", servers[0]),
        n => i18n_format!(
            // TRANSLATORS: {0} is the number of NTP servers, {1} is the first server address
            "Using {0} NTP servers, including {1}",
            n,
            servers[0]
        ),
    };

    Section::new(
        // TRANSLATORS: overview section title
        gettext("System"),
        // TRANSLATORS: system hostname in the overview, {0} is the hostname
        i18n_format!("Name {0}", hostname),
        Some(ntp),
    )
}

fn l10n(data: &ScreenData, has_issues: bool) -> Section {
    // TRANSLATORS: overview section title
    let title = gettext("Language and region");
    if has_issues {
        // TRANSLATORS: overview section value when its settings are not valid
        return Section::new(title, gettext("Invalid settings"), None).with_issues(true);
    }

    let Some(config) = &data.proposal.l10n else {
        return Section::new(title, gettext("Not configured yet"), None);
    };

    let locales = &data.system.l10n.locales;
    let value = match locales.iter().find(|l| l.id == config.locale) {
        Some(locale) => i18n_format!(
            // TRANSLATORS: {0} is the language name (e.g. "Spanish"), {1} is the territory
            // (e.g. "Spain")
            "{0} ({1})",
            &locale.language,
            &locale.territory
        ),
        None => config.locale.clone(),
    };

    let keymap = data
        .system
        .l10n
        .keymaps
        .iter()
        .find(|k| k.id == config.keymap)
        .map(|k| k.description.as_str())
        .unwrap_or(config.keymap.as_str());

    let description = i18n_format!(
        // TRANSLATORS: {0} is the keyboard layout name (e.g. "Spanish"), {1} is the time zone
        // (e.g. "Atlantic/Canary")
        "{0} keyboard - {1} timezone",
        keymap,
        &config.timezone
    );

    Section::new(title, value, Some(description))
}

fn registration(status: &InstallationStatus, data: &ScreenData) -> Option<Section> {
    let product = data.product(status.system_info.product_id.as_deref())?;
    if !product.registration {
        return None;
    }

    // TRANSLATORS: overview section title
    let title = gettext("Registration");
    let section = match &data.system.software.registration {
        Some(registration) => {
            let description = match registration.code.as_deref() {
                Some(code) if !code.is_empty() => {
                    let start = code.len().saturating_sub(4);
                    i18n_format!(
                        // TRANSLATORS: {0} is replaced with the last 4 digits of the registration
                        // code
                        "Using code ending in {0}",
                        &code[start..]
                    )
                }
                // TRANSLATORS: registration summary in the overview
                _ => gettext("Registered without a code"),
            };
            // TRANSLATORS: registration summary in the overview
            Section::new(title, gettext("Registered"), Some(description))
        }
        // TRANSLATORS: registration summary in the overview
        None => Section::new(title, gettext("Not registered yet"), None),
    };
    Some(section)
}

fn users(data: &ScreenData) -> Section {
    // TRANSLATORS: overview section title for the users authentication
    let title = gettext("Authentication");
    let users = data.proposal.users.clone().unwrap_or_default();

    let root_password = users
        .root
        .as_ref()
        .map(|r| is_present(&r.password))
        .unwrap_or(false);
    let root_ssh = users
        .root
        .as_ref()
        .map(|r| is_present(&r.ssh_public_keys) || is_present(&r.ssh_public_key))
        .unwrap_or(false);
    let has_root = root_password || root_ssh;

    let user_name = users.user.as_ref().and_then(|u| {
        let complete = u.user_name.as_deref().is_some_and(|n| !n.is_empty())
            && u.full_name.as_deref().is_some_and(|n| !n.is_empty())
            && is_present(&u.password);
        complete.then(|| u.user_name.clone().unwrap_or_default())
    });
    let user_ssh = users
        .user
        .as_ref()
        .map(|u| is_present(&u.ssh_public_keys) || is_present(&u.ssh_public_key))
        .unwrap_or(false);

    let value = match (&user_name, has_root) {
        // TRANSLATORS: shown when no user accounts are configured yet
        (None, false) => gettext("Not configured yet"),
        // TRANSLATORS: {0} is either "root" or a username like 'jdoe'
        (None, true) => i18n_format!("Using {0} account", "root"),
        // TRANSLATORS: {0} is either "root" or a username like 'jdoe'
        (Some(name), false) => i18n_format!("Using {0} account", name),
        // TRANSLATORS: {0} is a username like 'jdoe', {1} is "root"
        (Some(name), true) => i18n_format!("Using {0} and {1} accounts", name, "root"),
    };

    let user_ssh = user_name.is_some() && user_ssh;
    let description = match (&user_name, has_root) {
        (None, false) => None,
        // TRANSLATORS: both user accounts have SSH public keys configured
        _ if root_ssh && user_ssh => Some(gettext("Public key provided for both")),
        // TRANSLATORS: SSH public key is configured for a single account
        (Some(_), false) if user_ssh => Some(gettext("Public key provided")),
        (Some(name), true) if user_ssh => {
            // TRANSLATORS: {0} is either "root" or a username like 'jdoe'
            Some(i18n_format!("Public key provided for {0}", name))
        }
        (None, true) if root_ssh => Some(gettext("Public key provided")),
        (Some(_), true) if root_ssh => {
            // TRANSLATORS: {0} is either "root" or a username like 'jdoe'
            Some(i18n_format!("Public key provided for {0}", "root"))
        }
        (None, true) => Some(gettext(
            // TRANSLATORS: warning when the root account has no SSH public key configured
            "No public key provided, SSH login might be restricted",
        )),
        _ => None,
    };

    Section::new(title, value, description)
}

fn network(data: &ScreenData) -> Section {
    // TRANSLATORS: overview section title
    let title = gettext("Network");
    let connections = &data.proposal.network.connections;
    if connections.is_empty() {
        // TRANSLATORS: network summary when no network has been configured
        return Section::new(title, gettext("Not configured"), None);
    }

    let is_manual = |method: &Option<String>| method.as_deref() == Some("manual");
    let manual = connections
        .iter()
        .filter(|c| is_manual(&c.method4) || is_manual(&c.method6))
        .count();
    let ips: Vec<String> = connections
        .iter()
        .flat_map(|c| c.addresses.iter())
        .map(|a| a.split('/').next().unwrap_or(a).to_string())
        .collect();

    let value = if manual == 0 {
        // TRANSLATORS: network summary when using automatic configuration (DHCP)
        gettext("Auto")
    } else if manual == connections.len() {
        // TRANSLATORS: network summary when using manual/static IP configuration
        gettext("Manual")
    } else {
        // TRANSLATORS: network summary when using both automatic (DHCP) and manual configuration
        gettext("Auto and manual")
    };

    let ip_list = match ips.len() {
        0 => None,
        1 => Some(ips[0].clone()),
        // TRANSLATORS: two IP addresses, e.g. "192.168.1.1 and 192.168.1.2"
        2 => Some(i18n_format!("{0} and {1}", &ips[0], &ips[1])),
        n => Some(i18n_format!(
            // TRANSLATORS: {0} is an IP address, {1} is the number of remaining addresses
            "{0} and {1} others",
            &ips[0],
            n - 1
        )),
    };

    let count = connections.len();
    let description = match ip_list {
        Some(ips) if count > 1 => Some(i18n_format!(
            // TRANSLATORS: {0} is the number of connections, {1} is a list of IP addresses
            "Using {0} connections with {1}",
            count,
            ips
        )),
        Some(ips) => Some(ips),
        None => Some(i18n_nformat!(
            // TRANSLATORS: {0} is replaced by the number of connections
            "Configured with {0} connection",
            "Configured with {0} connections",
            count as u32,
            count
        )),
    };

    Section::new(title, value, description)
}

fn storage(data: &ScreenData, has_issues: bool) -> Section {
    // TRANSLATORS: overview section title
    let title = gettext("Storage");
    if has_issues {
        // TRANSLATORS: overview section value when its settings are not valid
        return Section::new(title, gettext("Invalid settings"), None).with_issues(true);
    }

    let actions = data.storage_actions();
    if actions.is_empty() {
        return Section::new(
            title,
            // TRANSLATORS: storage summary in the overview
            gettext("Failed to calculate a storage layout"),
            None,
        );
    }

    let value = if data.has_destructive_actions() {
        // TRANSLATORS: storage summary in the overview
        gettext("Potential data loss")
    } else {
        // TRANSLATORS: storage summary in the overview
        gettext("No data loss is expected")
    };
    let count = data.storage_actions_count();
    let description = i18n_nformat!(
        // TRANSLATORS: {0} is the number of storage actions
        "{0} action will be performed",
        "{0} actions will be performed",
        count as u32,
        count
    );
    Section::new(title, value, Some(description))
}

fn software(status: &InstallationStatus, data: &ScreenData, has_issues: bool) -> Section {
    // TRANSLATORS: overview section title
    let title = gettext("Software");
    if has_issues {
        // TRANSLATORS: software summary in the overview
        return Section::new(title, gettext("Invalid software selection"), None).with_issues(true);
    }

    let Some(proposal) = &data.proposal.software else {
        return Section::new(title, gettext("Default selection"), None);
    };

    let patterns: Vec<_> = data
        .system
        .software
        .patterns
        .iter()
        .filter(|p| proposal.is_selected(&p.name))
        .collect();
    let desktops: Vec<_> = patterns.iter().filter(|p| p.desktop).collect();
    let available_desktops = data.system.software.patterns.iter().any(|p| p.desktop);
    let desktop_suggested = data
        .product(status.system_info.product_id.as_deref())
        .is_some_and(|p| p.desktop_selection.as_deref() == Some("suggested"));
    let desktop_missing = desktop_suggested && available_desktops && desktops.is_empty();

    let value = if desktop_missing {
        // TRANSLATORS: shown in the software summary when no desktop is selected
        gettext("No desktop selected")
    } else if desktops.len() == 1 {
        desktops[0].summary.clone()
    } else if desktops.len() > 1 {
        i18n_nformat!(
            // TRANSLATORS: {0} is the number of selected desktops
            "{0} desktop selected",
            "{0} desktops selected",
            desktops.len() as u32,
            desktops.len()
        )
    } else if patterns.is_empty() {
        // TRANSLATORS: shown when nothing was picked on top of the default selection
        gettext("Default selection")
    } else {
        i18n_nformat!(
            // TRANSLATORS: {0} is the number of patterns selected on top of the default selection
            "Using {0} additional pattern",
            "Using {0} additional patterns",
            patterns.len() as u32,
            patterns.len()
        )
    };

    let description = proposal.used_space.filter(|s| *s > 0).map(|kib| {
        // TRANSLATORS: total installation size, {0} is a disk size (e.g. "5.95 GiB")
        i18n_format!("Requires {0}", format_size(kib * 1024))
    });

    Section::new(title, value, description)
}

/// Formats a size in bytes using binary units (e.g., "5.95 GiB").
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        let formatted = format!("{:.2}", size);
        let formatted = formatted.trim_end_matches('0').trim_end_matches('.');
        format!("{} {}", formatted, UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::*;
    use crate::tui::data::*;
    use serde_json::json;

    fn data() -> ScreenData {
        ScreenData {
            system: serde_json::from_value(json!({
                "products": [
                    { "id": "Tumbleweed", "name": "openSUSE Tumbleweed" },
                    { "id": "SLES", "name": "SLES", "registration": true }
                ],
                "l10n": {
                    "locales": [{ "id": "es_ES.UTF-8", "language": "Spanish", "territory": "Spain" }],
                    "keymaps": [{ "id": "es", "description": "Spanish" }]
                },
                "software": {
                    "patterns": [
                        { "name": "gnome", "summary": "GNOME Desktop Environment", "desktop": true },
                        { "name": "devel", "summary": "Development", "desktop": false }
                    ]
                }
            }))
            .unwrap(),
            proposal: serde_json::from_value(json!({
                "hostname": { "hostname": "agama" },
                "l10n": { "locale": "es_ES.UTF-8", "keymap": "es", "timezone": "Atlantic/Canary" },
                "network": { "connections": [{ "id": "eth0", "method4": "auto" }] },
                "software": { "usedSpace": 6239027, "patterns": { "gnome": "user" } },
                "storage": { "actions": [{ "device": 1, "text": "Create partition" }] },
                "users": { "root": { "password": { "password": "x" } } }
            }))
            .unwrap(),
            config: ExtendedConfig::default(),
            user_config: UserConfig::default(),
        }
    }

    fn find<'a>(sections: &'a [Section], title: &str) -> &'a Section {
        sections.iter().find(|s| s.title == title).unwrap()
    }

    #[test]
    fn test_sections_without_registration() {
        let sections = sections(&idle_status(), &data());
        let titles: Vec<_> = sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "System",
                "Language and region",
                "Authentication",
                "Network",
                "Storage",
                "Software"
            ]
        );
    }

    #[test]
    fn test_sections_with_registration() {
        let mut status = idle_status();
        status.system_info.product_id = Some("SLES".to_string());
        let sections = sections(&status, &data());
        let registration = find(&sections, "Registration");
        assert_eq!(registration.value, "Not registered yet");
        assert_eq!(sections[2].title, "Registration");
    }

    #[test]
    fn test_registered_with_code() {
        let mut status = idle_status();
        status.system_info.product_id = Some("SLES".to_string());
        let mut data = data();
        data.system.software.registration = Some(Registration {
            code: Some("ABCD-1234".to_string()),
        });
        let sections = sections(&status, &data);
        let registration = find(&sections, "Registration");
        assert_eq!(registration.value, "Registered");
        assert_eq!(
            registration.description.as_deref(),
            Some("Using code ending in 1234")
        );
    }

    #[test]
    fn test_section_contents() {
        let sections = sections(&idle_status(), &data());
        let system = find(&sections, "System");
        assert_eq!(system.value, "Name agama");
        assert_eq!(system.description.as_deref(), Some("Default NTP"));

        let l10n = find(&sections, "Language and region");
        assert_eq!(l10n.value, "Spanish (Spain)");
        assert_eq!(
            l10n.description.as_deref(),
            Some("Spanish keyboard - Atlantic/Canary timezone")
        );

        let users = find(&sections, "Authentication");
        assert_eq!(users.value, "Using root account");
        assert_eq!(
            users.description.as_deref(),
            Some("No public key provided, SSH login might be restricted")
        );

        let network = find(&sections, "Network");
        assert_eq!(network.value, "Auto");

        let storage = find(&sections, "Storage");
        assert_eq!(storage.value, "No data loss is expected");

        let software = find(&sections, "Software");
        assert_eq!(software.value, "GNOME Desktop Environment");
        assert_eq!(software.description.as_deref(), Some("Requires 5.95 GiB"));
    }

    #[test]
    fn test_sections_with_issues() {
        let sections = sections(&issues_status(), &data());
        let storage = find(&sections, "Storage");
        assert!(storage.has_issues);
        assert_eq!(storage.value, "Invalid settings");
        assert!(find(&sections, "Authentication").has_issues);
        assert!(!find(&sections, "Network").has_issues);
    }

    #[test]
    fn test_storage_data_loss() {
        let mut data = data();
        data.proposal.storage = Some(StorageProposal {
            actions: vec![StorageAction {
                text: "Delete partition /dev/sda1".to_string(),
                delete: true,
                ..Default::default()
            }],
        });
        let sections = sections(&idle_status(), &data);
        assert_eq!(find(&sections, "Storage").value, "Potential data loss");

        // Actions joined by a line break are counted separately.
        data.proposal.storage = Some(StorageProposal {
            actions: vec![StorageAction {
                text:
                    "Delete logical volume /dev/system/root\nDelete logical volume /dev/system/swap"
                        .to_string(),
                delete: true,
                ..Default::default()
            }],
        });
        let sections = super::sections(&idle_status(), &data);
        assert_eq!(
            find(&sections, "Storage").description.as_deref(),
            Some("2 actions will be performed")
        );

        data.proposal.storage = None;
        let sections = super::sections(&idle_status(), &data);
        assert_eq!(
            find(&sections, "Storage").value,
            "Failed to calculate a storage layout"
        );
    }

    #[test]
    fn test_network_manual() {
        let mut data = data();
        data.proposal.network.connections = vec![
            Connection {
                id: "eth0".to_string(),
                method4: Some("manual".to_string()),
                addresses: vec!["192.168.1.2/24".to_string()],
                ..Default::default()
            },
            Connection {
                id: "eth1".to_string(),
                method4: Some("auto".to_string()),
                ..Default::default()
            },
        ];
        let sections = sections(&idle_status(), &data);
        let network = find(&sections, "Network");
        assert_eq!(network.value, "Auto and manual");
        assert_eq!(
            network.description.as_deref(),
            Some("Using 2 connections with 192.168.1.2")
        );
    }

    #[test]
    fn test_users_with_first_user() {
        let mut data = data();
        data.proposal.users = Some(
            serde_json::from_value(json!({
                "user": {
                    "userName": "jdoe", "fullName": "John Doe", "password": { "password": "x" },
                    "sshPublicKeys": ["ssh-rsa AAA"]
                }
            }))
            .unwrap(),
        );
        let sections = sections(&idle_status(), &data);
        let users = find(&sections, "Authentication");
        assert_eq!(users.value, "Using jdoe account");
        assert_eq!(users.description.as_deref(), Some("Public key provided"));
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1 KiB");
        assert_eq!(format_size(6_388_763_648), "5.95 GiB");
        assert_eq!(format_size(1_610_612_736), "1.5 GiB");
    }
}
