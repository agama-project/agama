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

//! Read-only data displayed by the idle screens.
//!
//! These types read only the fields the TUI needs. Every field is optional or has a default,
//! and unknown fields are ignored, so a newer server does not break the TUI (see
//! API-COMPATIBILITY-POLICY.md).

use std::collections::HashMap;

use agama_lib::http::BaseHTTPClient;
use serde::Deserialize;

/// Data used by the overview and install screens.
#[derive(Clone, Debug, Default)]
pub struct ScreenData {
    pub system: System,
    pub proposal: Proposal,
    pub config: ExtendedConfig,
    pub user_config: UserConfig,
}

impl ScreenData {
    /// Fetches the data from the server.
    pub async fn fetch(http_client: &BaseHTTPClient) -> anyhow::Result<Self> {
        let (system, proposal, config, user_config) = tokio::try_join!(
            http_client.get::<System>("/system"),
            http_client.get::<Proposal>("/proposal"),
            http_client.get::<ExtendedConfig>("/extended_config"),
            http_client.get::<UserConfig>("/config"),
        )?;
        Ok(Self {
            system,
            proposal,
            config,
            user_config,
        })
    }

    /// Storage actions of the current proposal.
    pub fn storage_actions(&self) -> &[StorageAction] {
        self.proposal
            .storage
            .as_ref()
            .map(|s| s.actions.as_slice())
            .unwrap_or_default()
    }

    /// Number of storage actions as displayed (see [StorageAction::lines]).
    pub fn storage_actions_count(&self) -> usize {
        self.storage_actions()
            .iter()
            .map(|a| a.lines().count())
            .sum()
    }

    /// Whether any storage action deletes data.
    ///
    /// It follows the same rule as the web UI: deleting a Btrfs subvolume does not count.
    pub fn has_destructive_actions(&self) -> bool {
        self.storage_actions().iter().any(|a| a.is_destructive())
    }

    /// Product currently selected, if known.
    pub fn product(&self, id: Option<&str>) -> Option<&Product> {
        let id = id?;
        self.system.products.iter().find(|p| p.id == id)
    }
}

/// `/system` (only the relevant parts).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct System {
    pub products: Vec<Product>,
    pub l10n: L10nSystem,
    pub software: SoftwareSystem,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Product {
    pub id: String,
    pub name: String,
    pub registration: bool,
    pub desktop_selection: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct L10nSystem {
    pub locales: Vec<Locale>,
    pub keymaps: Vec<Keymap>,
    /// Locale of the installer (e.g., "en_US.UTF-8").
    pub locale: String,
    /// Keymap of the installer (e.g., "us").
    pub keymap: String,
}

impl L10nSystem {
    /// Whether the list of locales of the system to install contains the given one.
    pub fn has_locale(&self, id: &str) -> bool {
        self.locales.iter().any(|l| l.id == id)
    }

    /// Description of the given keymap, or its id if it is unknown.
    pub fn keymap_description<'a>(&'a self, id: &'a str) -> &'a str {
        self.keymaps
            .iter()
            .find(|k| k.id == id)
            .map(|k| k.description.as_str())
            .unwrap_or(id)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Locale {
    pub id: String,
    pub language: String,
    pub territory: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Keymap {
    pub id: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SoftwareSystem {
    pub patterns: Vec<Pattern>,
    pub registration: Option<Registration>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub name: String,
    pub summary: String,
    pub desktop: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Registration {
    pub code: Option<String>,
}

/// `/proposal` (only the relevant parts).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Proposal {
    pub hostname: Option<HostnameProposal>,
    pub l10n: Option<L10nProposal>,
    pub network: NetworkProposal,
    pub software: Option<SoftwareProposal>,
    pub storage: Option<StorageProposal>,
    pub users: Option<Users>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct HostnameProposal {
    #[serde(alias = "transient")]
    pub hostname: String,
    pub r#static: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct L10nProposal {
    pub locale: String,
    pub keymap: String,
    pub timezone: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NetworkProposal {
    pub connections: Vec<Connection>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub id: String,
    pub method4: Option<String>,
    pub method6: Option<String>,
    pub addresses: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SoftwareProposal {
    /// Used space in KiB.
    pub used_space: Option<u64>,
    /// Patterns and the reason why they are (not) selected ("user", "auto", "none", ...).
    pub patterns: HashMap<String, String>,
}

impl SoftwareProposal {
    /// Whether the given pattern is selected (by the user or automatically).
    pub fn is_selected(&self, name: &str) -> bool {
        matches!(
            self.patterns.get(name).map(String::as_str),
            Some("user") | Some("auto")
        )
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StorageProposal {
    pub actions: Vec<StorageAction>,
}

/// Storage action of the proposal.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct StorageAction {
    pub device: u64,
    pub text: String,
    pub subvol: bool,
    pub delete: bool,
    pub resize: bool,
}

impl StorageAction {
    /// Whether the action deletes data.
    pub fn is_destructive(&self) -> bool {
        self.delete && !self.subvol
    }

    /// Lines of the action text.
    ///
    /// Some actions (e.g., deleting a logical volume) are reported as several actions joined by
    /// a line break, so each line is displayed as a separate action (as the web UI does).
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.lines().filter(|l| !l.trim().is_empty())
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Users {
    pub root: Option<RootUser>,
    pub user: Option<FirstUser>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RootUser {
    pub password: Option<serde_json::Value>,
    pub ssh_public_keys: Option<serde_json::Value>,
    pub ssh_public_key: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FirstUser {
    pub user_name: Option<String>,
    pub full_name: Option<String>,
    pub password: Option<serde_json::Value>,
    pub ssh_public_keys: Option<serde_json::Value>,
    pub ssh_public_key: Option<serde_json::Value>,
}

/// `/extended_config` (only the relevant parts).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ExtendedConfig {
    pub ntp: Option<Ntp>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ntp {
    pub sources: Vec<NtpSource>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NtpSource {
    pub address: String,
}

/// `/config`: the configuration set by the user (only the relevant parts).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    #[serde(alias = "localization")]
    pub l10n: Option<serde_json::Value>,
}

impl UserConfig {
    /// Fetches the configuration from the server.
    pub async fn fetch(http_client: &BaseHTTPClient) -> anyhow::Result<Self> {
        Ok(http_client.get::<UserConfig>("/config").await?)
    }

    /// Whether the user configured the localization (even with no values).
    pub fn has_l10n(&self) -> bool {
        matches!(self.l10n, Some(serde_json::Value::Object(_)))
    }
}

/// Whether a JSON value holds something (non-null, non-empty string or list).
pub fn is_present(value: &Option<serde_json::Value>) -> bool {
    match value {
        None | Some(serde_json::Value::Null) => false,
        Some(serde_json::Value::String(s)) => !s.is_empty(),
        Some(serde_json::Value::Array(a)) => !a.is_empty(),
        Some(serde_json::Value::Object(o)) => o
            .get("password")
            .and_then(|p| p.as_str())
            .map(|p| !p.is_empty())
            .unwrap_or(!o.is_empty()),
        Some(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_system_with_unknown_and_missing_fields() {
        let system: System = serde_json::from_value(json!({
            "products": [
                { "id": "SLES", "name": "SLES", "registration": true, "newField": 1 },
                { "id": "Tumbleweed", "name": "openSUSE Tumbleweed" }
            ],
            "l10n": {
                "locales": [{ "id": "es_ES.UTF-8", "language": "Spanish", "territory": "Spain" }],
                "keymaps": [{ "id": "es", "description": "Spanish" }],
                "timezones": []
            },
            "licenses": [],
            "somethingNew": { "a": 1 }
        }))
        .unwrap();

        assert_eq!(system.products.len(), 2);
        assert!(system.products[0].registration);
        assert!(!system.products[1].registration);
        assert_eq!(system.l10n.locales[0].language, "Spanish");
        assert!(system.software.patterns.is_empty());
        assert!(system.software.registration.is_none());
    }

    #[test]
    fn test_proposal() {
        let proposal: Proposal = serde_json::from_value(json!({
            "hostname": { "transient": "localhost" },
            "l10n": { "locale": "en_US.UTF-8", "keymap": "us", "timezone": "Europe/Berlin" },
            "network": {
                "connections": [
                    { "id": "eth0", "method4": "auto", "interface": "eth0" },
                    { "id": "eth1", "method4": "manual", "addresses": ["192.168.1.2/24"] }
                ],
                "state": {}
            },
            "access": {},
            "software": { "usedSpace": 5000000, "patterns": { "gnome": "user", "kde": "none" } },
            "storage": {
                "actions": [
                    { "device": 1, "text": "Delete partition /dev/sda1", "delete": true },
                    { "device": 2, "text": "Delete subvolume @/home", "delete": true, "subvol": true },
                    { "device": 3, "text": "Create partition /dev/sda2" }
                ],
                "devices": []
            },
            "users": { "root": { "password": { "password": "x", "hashedPassword": false } } }
        }))
        .unwrap();

        assert_eq!(proposal.hostname.unwrap().hostname, "localhost");
        assert_eq!(proposal.network.connections.len(), 2);
        assert_eq!(
            proposal.network.connections[1].addresses,
            ["192.168.1.2/24"]
        );
        let software = proposal.software.unwrap();
        assert!(software.is_selected("gnome"));
        assert!(!software.is_selected("kde"));
        assert!(!software.is_selected("unknown"));
        let actions = proposal.storage.unwrap().actions;
        assert!(actions[0].is_destructive());
        assert!(!actions[1].is_destructive());
        assert!(!actions[2].is_destructive());
        assert!(is_present(&proposal.users.unwrap().root.unwrap().password));
    }

    #[test]
    fn test_empty_proposal() {
        let proposal: Proposal = serde_json::from_value(json!({})).unwrap();
        assert!(proposal.storage.is_none());
        assert!(proposal.network.connections.is_empty());
    }

    #[test]
    fn test_destructive_actions() {
        let mut data = ScreenData::default();
        assert!(!data.has_destructive_actions());

        data.proposal.storage = Some(StorageProposal {
            actions: vec![StorageAction {
                text: "Delete subvolume".to_string(),
                delete: true,
                subvol: true,
                ..Default::default()
            }],
        });
        assert!(!data.has_destructive_actions());

        data.proposal
            .storage
            .as_mut()
            .unwrap()
            .actions
            .push(StorageAction {
                text: "Delete partition".to_string(),
                delete: true,
                ..Default::default()
            });
        assert!(data.has_destructive_actions());
    }

    #[test]
    fn test_storage_action_lines() {
        let mut data = ScreenData::default();
        data.proposal.storage = Some(StorageProposal {
            actions: vec![
                StorageAction {
                    text: "Delete logical volume /dev/system/root\nDelete logical volume /dev/system/swap\n"
                        .to_string(),
                    delete: true,
                    ..Default::default()
                },
                StorageAction {
                    text: "Create partition /dev/sda1".to_string(),
                    ..Default::default()
                },
            ],
        });
        let lines: Vec<_> = data.storage_actions()[0].lines().collect();
        assert_eq!(
            lines,
            [
                "Delete logical volume /dev/system/root",
                "Delete logical volume /dev/system/swap"
            ]
        );
        assert_eq!(data.storage_actions_count(), 3);
    }

    #[test]
    fn test_l10n_system() {
        let system: System = serde_json::from_value(json!({
            "l10n": {
                "locales": [{ "id": "es_ES.UTF-8", "language": "Spanish", "territory": "Spain" }],
                "keymaps": [{ "id": "es", "description": "Spanish" }],
                "locale": "en_US.UTF-8",
                "keymap": "us"
            }
        }))
        .unwrap();
        assert_eq!(system.l10n.locale, "en_US.UTF-8");
        assert_eq!(system.l10n.keymap, "us");
        assert!(system.l10n.has_locale("es_ES.UTF-8"));
        assert!(!system.l10n.has_locale("de_DE.UTF-8"));
        assert_eq!(system.l10n.keymap_description("es"), "Spanish");
        assert_eq!(system.l10n.keymap_description("cz"), "cz");

        let empty: System = serde_json::from_value(json!({ "l10n": {} })).unwrap();
        assert!(empty.l10n.locale.is_empty());
    }

    #[test]
    fn test_user_config_l10n() {
        let config: UserConfig =
            serde_json::from_value(json!({ "product": { "id": "Tumbleweed" } })).unwrap();
        assert!(!config.has_l10n());
        let config: UserConfig = serde_json::from_value(json!({ "l10n": {} })).unwrap();
        assert!(config.has_l10n());
        let config: UserConfig =
            serde_json::from_value(json!({ "l10n": { "locale": "es_ES.UTF-8" } })).unwrap();
        assert!(config.has_l10n());
        let config: UserConfig = serde_json::from_value(json!({ "l10n": null })).unwrap();
        assert!(!config.has_l10n());
    }

    #[test]
    fn test_is_present() {
        assert!(!is_present(&None));
        assert!(!is_present(&Some(json!(null))));
        assert!(!is_present(&Some(json!(""))));
        assert!(!is_present(&Some(json!([]))));
        assert!(!is_present(&Some(json!({ "password": "" }))));
        assert!(is_present(&Some(json!("secret"))));
        assert!(is_present(&Some(json!(["ssh-rsa AAA"]))));
        assert!(is_present(&Some(json!({ "password": "x" }))));
    }
}
