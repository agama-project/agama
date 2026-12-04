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

//! Values of the quick setup form and how they become settings for Agama.
//!
//! Everything here is pure: it builds the requests from the form values and the current
//! configuration, so it can be tested without a server.

use gettextrs::gettext;
use serde_json::{json, Map, Value};

use crate::tui::data::{Product, UserConfig};

/// What to do with the content of the installation disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExistingContent {
    /// Delete everything on the disk and use all of it.
    Delete,
    /// Shrink partitions as needed, deleting nothing.
    Resize,
}

/// How to log in to the installed system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authentication {
    /// Nothing set here.
    Later,
    /// An administrator user, with no root account.
    User,
    /// A root password, with no other user.
    Root,
}

/// Values of the quick setup form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    pub product: Option<String>,
    pub mode: Option<String>,
    pub accepted_licenses: Vec<String>,
    pub disk: Option<String>,
    pub existing: Option<ExistingContent>,
    /// Disks of a storage setup made elsewhere, which is kept (empty if none).
    pub custom_storage: Vec<String>,
    pub authentication: Option<Authentication>,
    /// Whether the accounts set elsewhere are kept as they are.
    pub keeps_accounts: bool,
    pub full_name: String,
    pub user_name: String,
    pub user_password: String,
    pub user_password_confirmation: String,
    pub root_password: String,
    pub root_password_confirmation: String,
    pub timezone: Option<String>,
}

impl Values {
    /// Whether a storage setup made elsewhere is kept.
    pub fn keeps_storage(&self) -> bool {
        !self.custom_storage.is_empty()
    }
}

/// Storage setup, as quick setup understands it.
#[derive(Clone, Debug, PartialEq)]
pub enum StorageSetup {
    /// One disk with the product's layout.
    Quick {
        disk: Option<String>,
        existing: Option<ExistingContent>,
    },
    /// Anything else, with the names of its disks.
    Custom(Vec<String>),
}

/// Entry for the existing content of the disk (the space policy).
fn existing_entry(existing: ExistingContent) -> Value {
    match existing {
        ExistingContent::Delete => json!({ "search": "*", "delete": true }),
        ExistingContent::Resize => json!({ "search": "*", "size": { "min": 0, "max": "current" } }),
    }
}

/// Recognizes the entry for the existing content, if the partition is one.
fn existing_of(partition: &Value) -> Option<ExistingContent> {
    let object = partition.as_object()?;
    if object.get("search") != Some(&json!("*")) {
        return None;
    }
    if object.len() == 2 && object.get("delete") == Some(&json!(true)) {
        return Some(ExistingContent::Delete);
    }
    if object.len() == 2 && object.get("size") == Some(&json!({ "min": 0, "max": "current" })) {
        return Some(ExistingContent::Resize);
    }
    None
}

fn is_generate(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.len() == 1 && o.contains_key("generate"))
}

/// Recognizes a storage config made by quick setup (or generated for the product).
///
/// It is one drive whose partitions are an optional entry for the existing content plus
/// `generate` entries, optionally with volume groups made only of `generate` entries (LVM).
/// Anything else is a custom setup.
pub fn recognize_storage(storage: &Value) -> StorageSetup {
    let custom = || StorageSetup::Custom(storage_disks(storage));
    let Some(object) = storage.as_object() else {
        return custom();
    };
    if object.keys().any(|k| k != "drives" && k != "volumeGroups") {
        return custom();
    }
    let drives = object.get("drives").and_then(Value::as_array);
    let Some([drive]) = drives.map(Vec::as_slice) else {
        return custom();
    };
    let Some(drive) = drive.as_object() else {
        return custom();
    };
    if drive
        .keys()
        .any(|k| k != "search" && k != "alias" && k != "partitions")
    {
        return custom();
    }
    let disk = match drive.get("search") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(_) => return custom(),
    };

    let mut existing = None;
    let partitions = drive
        .get("partitions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for partition in &partitions {
        if is_generate(partition) {
            continue;
        }
        match existing_of(partition) {
            Some(found) if existing.is_none() => existing = Some(found),
            _ => return custom(),
        }
    }

    let volume_groups = object
        .get("volumeGroups")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for group in &volume_groups {
        let Some(group) = group.as_object() else {
            return custom();
        };
        let only_generate = |key: &str| {
            group
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|items| items.iter().all(is_generate))
        };
        if group
            .keys()
            .any(|k| k != "name" && k != "physicalVolumes" && k != "logicalVolumes")
            || !only_generate("physicalVolumes")
            || !only_generate("logicalVolumes")
        {
            return custom();
        }
    }

    StorageSetup::Quick { disk, existing }
}

/// Names of the disks a storage config uses (for telling about it).
fn storage_disks(storage: &Value) -> Vec<String> {
    ["drives", "mdRaids"]
        .iter()
        .filter_map(|key| storage.get(key).and_then(Value::as_array))
        .flatten()
        .map(|device| match device.get("search") {
            Some(Value::String(name)) => name.clone(),
            _ => "?".to_string(),
        })
        .collect()
}

/// Places the storage config the product proposes on the given disk, with the given handling of
/// its content (see design decision 1). Returns `None` if the config has no drive.
pub fn rewrite_storage(storage: &Value, disk: &str, existing: ExistingContent) -> Option<Value> {
    let mut storage = storage.clone();
    let drive = storage
        .get_mut("drives")?
        .as_array_mut()?
        .first_mut()?
        .as_object_mut()?;
    drive.insert("search".to_string(), json!(disk));
    let partitions = drive
        .entry("partitions")
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
    partitions.retain(|p| existing_of(p).is_none());
    partitions.insert(0, existing_entry(existing));
    Some(storage)
}

/// Whether the account (`user` or `root` section) can be displayed and edited by quick setup.
///
/// Hashed passwords cannot be displayed and SSH keys are not handled by quick setup.
pub fn account_is_editable(account: &Value) -> bool {
    let present = |key: &str| match account.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(_) => true,
    };
    account.get("hashedPassword") != Some(&json!(true))
        && !present("sshPublicKeys")
        && !present("sshPublicKey")
}

/// Request to send the product, location and accounts (step A).
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigRequest {
    /// `PATCH /config` with the given update.
    Patch(Value),
    /// `PUT /config` with the given configuration (it replaces the current one).
    Put(Value),
}

/// Whether the values change the product already selected.
pub fn changes_product(values: &Values, current: &UserConfig) -> bool {
    let Some(product) = current.product.as_ref().and_then(|p| p.id.as_ref()) else {
        return false;
    };
    let mode = current.product.as_ref().and_then(|p| p.mode.as_ref());
    values.product.as_ref() != Some(product) || values.mode.as_ref() != mode
}

/// Accounts as chosen in the form.
fn chosen_accounts(values: &Values) -> Map<String, Value> {
    let mut accounts = Map::new();
    match values.authentication {
        Some(Authentication::User) => {
            accounts.insert(
                "user".to_string(),
                json!({
                    "fullName": values.full_name,
                    "userName": values.user_name,
                    "password": values.user_password,
                    "hashedPassword": false,
                }),
            );
        }
        Some(Authentication::Root) => {
            accounts.insert(
                "root".to_string(),
                json!({ "password": values.root_password, "hashedPassword": false }),
            );
        }
        Some(Authentication::Later) | None => {}
    }
    accounts
}

/// Builds the request for the product, the location and the accounts (step A).
///
/// * Changing the product resets the configuration: `PUT` with the product, the localization
///   (the language and keyboard picked before plus the time zone) and the accounts.
/// * Replacing accounts set before also needs `PUT` (a patch would keep the other account): the
///   current configuration with the new accounts and time zone.
/// * Otherwise, `PATCH` with what is set or changed.
pub fn config_request(values: &Values, current: &UserConfig) -> ConfigRequest {
    let resets = changes_product(values, current);
    let sets_product = resets
        || current
            .product
            .as_ref()
            .and_then(|p| p.id.as_ref())
            .is_none();
    let current_accounts = |key: &str| current.raw.get(key).filter(|v| !v.is_null()).cloned();

    let accounts = if values.keeps_accounts {
        let mut kept = Map::new();
        for key in ["user", "root"] {
            if let Some(account) = current_accounts(key) {
                kept.insert(key.to_string(), account);
            }
        }
        kept
    } else {
        chosen_accounts(values)
    };

    let mut l10n = current
        .l10n
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(timezone) = &values.timezone {
        l10n.insert("timezone".to_string(), json!(timezone));
    }

    let product = values.product.as_ref().map(|id| {
        let mut product = json!({ "id": id });
        if let Some(mode) = &values.mode {
            product["mode"] = json!(mode);
        }
        product
    });

    if resets {
        let mut config = Map::new();
        if let Some(product) = product {
            config.insert("product".to_string(), product);
        }
        config.insert("l10n".to_string(), Value::Object(l10n));
        config.extend(accounts);
        return ConfigRequest::Put(Value::Object(config));
    }

    let had_accounts = current_accounts("user").is_some() || current_accounts("root").is_some();
    let replaces_accounts = !values.keeps_accounts
        && had_accounts
        && ["user", "root"]
            .iter()
            .any(|key| accounts.get(*key).cloned() != current_accounts(key));
    if replaces_accounts {
        let mut config = current.raw.as_object().cloned().unwrap_or_default();
        config.remove("user");
        config.remove("root");
        if sets_product {
            if let Some(product) = product {
                config.insert("product".to_string(), product);
            }
        }
        config.insert("l10n".to_string(), Value::Object(l10n));
        config.extend(accounts);
        return ConfigRequest::Put(Value::Object(config));
    }

    let mut update = Map::new();
    if sets_product {
        if let Some(product) = product {
            update.insert("product".to_string(), product);
        }
    }
    if let Some(timezone) = &values.timezone {
        update.insert("l10n".to_string(), json!({ "timezone": timezone }));
    }
    if !values.keeps_accounts {
        update.extend(accounts);
    }
    ConfigRequest::Patch(Value::Object(update))
}

/// Whether the storage must be sent after the configuration (step B).
///
/// * `initial`: values the form started with.
/// * `current`: configuration when the form was opened.
pub fn sends_storage(values: &Values, initial: &Values, current: &UserConfig) -> bool {
    if values.disk.is_none() {
        return false;
    }
    let new_installation = current
        .product
        .as_ref()
        .and_then(|p| p.id.as_ref())
        .is_none();
    if changes_product(values, current) || new_installation {
        return true;
    }
    !values.keeps_storage() && (values.disk != initial.disk || values.existing != initial.existing)
}

/// Checks the values. Returns the problems to fix, as sentences, or an empty list.
///
/// * `product`: the picked product, if any.
/// * `disk_is_empty`: whether the picked disk holds nothing (no content choice needed).
pub fn validate(values: &Values, product: Option<&Product>, disk_is_empty: bool) -> Vec<String> {
    let mut problems = vec![];
    match product {
        None => {
            // TRANSLATORS: TUI quick setup, no product picked yet
            problems.push(gettext("Choose the product."))
        }
        Some(product) => {
            if !product.modes.is_empty() && values.mode.is_none() {
                // TRANSLATORS: TUI quick setup, the product offers several modes
                problems.push(gettext("Choose the mode of the product."));
            }
        }
    }

    if !values.keeps_storage() {
        if values.disk.is_none() {
            // TRANSLATORS: TUI quick setup message
            problems.push(gettext("Choose the installation disk."));
        } else if !disk_is_empty && values.existing.is_none() {
            problems.push(gettext(
                // TRANSLATORS: TUI quick setup message
                "Choose what to do with the content of the installation disk.",
            ));
        }
    }

    if !values.keeps_accounts {
        match values.authentication {
            // TRANSLATORS: TUI quick setup message
            None => problems.push(gettext("Choose how to log in.")),
            Some(Authentication::Later) => {}
            Some(Authentication::User) => {
                if values.full_name.trim().is_empty() || values.user_name.trim().is_empty() {
                    // TRANSLATORS: TUI quick setup message
                    problems.push(gettext("Enter the full name and the username."));
                }
                password_problems(
                    &values.user_password,
                    &values.user_password_confirmation,
                    &mut problems,
                );
            }
            Some(Authentication::Root) => password_problems(
                &values.root_password,
                &values.root_password_confirmation,
                &mut problems,
            ),
        }
    }

    if values.timezone.is_none() {
        // TRANSLATORS: TUI quick setup message
        problems.push(gettext("Choose the location."));
    }

    // Accepting the license comes last, once everything else is set (as the web UI does).
    if problems.is_empty() {
        if let Some(product) = product {
            if product
                .licenses
                .iter()
                .any(|l| !values.accepted_licenses.contains(l))
            {
                // TRANSLATORS: TUI quick setup message
                problems.push(gettext("Accept the license to continue."));
            }
        }
    }
    problems
}

fn password_problems(password: &str, confirmation: &str, problems: &mut Vec<String>) {
    if password.is_empty() {
        // TRANSLATORS: TUI quick setup message
        problems.push(gettext("Enter a password."));
    } else if password != confirmation {
        // TRANSLATORS: TUI quick setup message
        problems.push(gettext("The passwords do not match."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::data::ProductMode;

    fn plain_storage() -> Value {
        json!({ "drives": [{
            "search": "/dev/vda",
            "partitions": [{ "search": "*", "delete": true }, { "generate": "default" }]
        }] })
    }

    fn lvm_storage() -> Value {
        json!({
            "drives": [{ "alias": "system-target", "search": "/dev/vda", "partitions": [] }],
            "volumeGroups": [{
                "name": "system",
                "physicalVolumes": [{ "generate": ["system-target"] }],
                "logicalVolumes": [{ "generate": "default" }]
            }]
        })
    }

    #[test]
    fn test_rewrite_plain_storage() {
        let storage =
            rewrite_storage(&plain_storage(), "/dev/sdb", ExistingContent::Resize).unwrap();
        assert_eq!(
            storage,
            json!({ "drives": [{
                "search": "/dev/sdb",
                "partitions": [
                    { "search": "*", "size": { "min": 0, "max": "current" } },
                    { "generate": "default" }
                ]
            }] })
        );
    }

    #[test]
    fn test_rewrite_lvm_storage_inserts_existing_entry() {
        let storage = rewrite_storage(&lvm_storage(), "/dev/sdb", ExistingContent::Delete).unwrap();
        assert_eq!(storage["drives"][0]["search"], "/dev/sdb");
        assert_eq!(
            storage["drives"][0]["partitions"],
            json!([{ "search": "*", "delete": true }])
        );
        assert_eq!(storage["volumeGroups"], lvm_storage()["volumeGroups"]);
    }

    #[test]
    fn test_rewrite_without_drive() {
        assert!(rewrite_storage(&json!({}), "/dev/sda", ExistingContent::Delete).is_none());
    }

    #[test]
    fn test_recognize_storage() {
        assert_eq!(
            recognize_storage(&plain_storage()),
            StorageSetup::Quick {
                disk: Some("/dev/vda".to_string()),
                existing: Some(ExistingContent::Delete)
            }
        );
        assert_eq!(
            recognize_storage(&lvm_storage()),
            StorageSetup::Quick {
                disk: Some("/dev/vda".to_string()),
                existing: None
            }
        );
        let resized = rewrite_storage(&lvm_storage(), "/dev/sdb", ExistingContent::Resize).unwrap();
        assert_eq!(
            recognize_storage(&resized),
            StorageSetup::Quick {
                disk: Some("/dev/sdb".to_string()),
                existing: Some(ExistingContent::Resize)
            }
        );
    }

    #[test]
    fn test_recognize_custom_storage() {
        let two_disks = json!({ "drives": [
            { "search": "/dev/sda", "partitions": [{ "generate": "default" }] },
            { "search": "/dev/sdb" }
        ] });
        assert_eq!(
            recognize_storage(&two_disks),
            StorageSetup::Custom(vec!["/dev/sda".to_string(), "/dev/sdb".to_string()])
        );
        let raid = json!({ "mdRaids": [{ "search": "/dev/md0" }] });
        assert_eq!(
            recognize_storage(&raid),
            StorageSetup::Custom(vec!["/dev/md0".to_string()])
        );
        let extra = json!({ "drives": [{
            "search": "/dev/sda",
            "partitions": [{ "generate": "default" }, { "filesystem": { "path": "/home" } }]
        }] });
        assert!(matches!(recognize_storage(&extra), StorageSetup::Custom(_)));
    }

    fn values() -> Values {
        Values {
            product: Some("Tumbleweed".to_string()),
            disk: Some("/dev/sda".to_string()),
            existing: Some(ExistingContent::Delete),
            authentication: Some(Authentication::Root),
            root_password: "secret".to_string(),
            root_password_confirmation: "secret".to_string(),
            timezone: Some("Europe/Berlin".to_string()),
            ..Default::default()
        }
    }

    fn config(raw: Value) -> UserConfig {
        UserConfig::from_value(raw)
    }

    #[test]
    fn test_request_new_installation() {
        let current = config(json!({ "l10n": { "locale": "es_ES.UTF-8" } }));
        assert_eq!(
            config_request(&values(), &current),
            ConfigRequest::Patch(json!({
                "product": { "id": "Tumbleweed" },
                "l10n": { "timezone": "Europe/Berlin" },
                "root": { "password": "secret", "hashedPassword": false }
            }))
        );

        let mut user = values();
        user.mode = Some("standard".to_string());
        user.authentication = Some(Authentication::User);
        user.full_name = "Jane Doe".to_string();
        user.user_name = "jane".to_string();
        user.user_password = "pw".to_string();
        assert_eq!(
            config_request(&user, &current),
            ConfigRequest::Patch(json!({
                "product": { "id": "Tumbleweed", "mode": "standard" },
                "l10n": { "timezone": "Europe/Berlin" },
                "user": { "fullName": "Jane Doe", "userName": "jane", "password": "pw",
                          "hashedPassword": false }
            }))
        );

        let mut later = values();
        later.authentication = Some(Authentication::Later);
        let ConfigRequest::Patch(update) = config_request(&later, &current) else {
            panic!("expected a patch");
        };
        assert!(update.get("root").is_none() && update.get("user").is_none());
    }

    #[test]
    fn test_request_reopened_without_product_change() {
        let current = config(json!({
            "product": { "id": "Tumbleweed" },
            "root": { "password": "secret", "hashedPassword": false }
        }));
        // Same accounts: a patch without the product.
        assert_eq!(
            config_request(&values(), &current),
            ConfigRequest::Patch(json!({
                "l10n": { "timezone": "Europe/Berlin" },
                "root": { "password": "secret", "hashedPassword": false }
            }))
        );

        // Kept accounts are not sent.
        let mut kept = values();
        kept.keeps_accounts = true;
        assert_eq!(
            config_request(&kept, &current),
            ConfigRequest::Patch(json!({ "l10n": { "timezone": "Europe/Berlin" } }))
        );
    }

    #[test]
    fn test_request_replacing_accounts() {
        let current = config(json!({
            "product": { "id": "Tumbleweed" },
            "l10n": { "locale": "es_ES.UTF-8" },
            "user": { "fullName": "Jane", "userName": "jane", "password": "pw" },
            "network": { "connections": [] }
        }));
        assert_eq!(
            config_request(&values(), &current),
            ConfigRequest::Put(json!({
                "product": { "id": "Tumbleweed" },
                "l10n": { "locale": "es_ES.UTF-8", "timezone": "Europe/Berlin" },
                "network": { "connections": [] },
                "root": { "password": "secret", "hashedPassword": false }
            }))
        );
    }

    #[test]
    fn test_request_product_change() {
        let current = config(json!({
            "product": { "id": "SLES" },
            "l10n": { "locale": "es_ES.UTF-8", "keymap": "es" },
            "root": { "password": "$6$x", "hashedPassword": true },
            "storage": { "drives": [] }
        }));
        let mut changed = values();
        changed.keeps_accounts = true;
        assert!(changes_product(&changed, &current));
        assert_eq!(
            config_request(&changed, &current),
            ConfigRequest::Put(json!({
                "product": { "id": "Tumbleweed" },
                "l10n": { "locale": "es_ES.UTF-8", "keymap": "es", "timezone": "Europe/Berlin" },
                "root": { "password": "$6$x", "hashedPassword": true }
            }))
        );
    }

    #[test]
    fn test_sends_storage() {
        let new = config(json!({}));
        assert!(sends_storage(&values(), &values(), &new));

        let reopened = config(json!({ "product": { "id": "Tumbleweed" } }));
        assert!(!sends_storage(&values(), &values(), &reopened));
        let mut resized = values();
        resized.existing = Some(ExistingContent::Resize);
        assert!(sends_storage(&resized, &values(), &reopened));

        let mut custom = values();
        custom.custom_storage = vec!["/dev/sda".to_string()];
        custom.disk = None;
        assert!(!sends_storage(&custom, &custom, &reopened));
    }

    #[test]
    fn test_account_is_editable() {
        assert!(account_is_editable(&json!({ "password": "x" })));
        assert!(account_is_editable(
            &json!({ "password": "x", "hashedPassword": false })
        ));
        assert!(!account_is_editable(
            &json!({ "password": "$6$", "hashedPassword": true })
        ));
        assert!(!account_is_editable(
            &json!({ "password": "x", "sshPublicKeys": ["ssh-rsa"] })
        ));
        assert!(account_is_editable(
            &json!({ "password": "x", "sshPublicKeys": [] })
        ));
    }

    fn product(modes: bool, licenses: bool) -> Product {
        Product {
            id: "Tumbleweed".to_string(),
            modes: if modes {
                vec![ProductMode {
                    id: "standard".to_string(),
                    ..Default::default()
                }]
            } else {
                vec![]
            },
            licenses: if licenses {
                vec!["license".to_string()]
            } else {
                vec![]
            },
            ..Default::default()
        }
    }

    #[test]
    fn test_validate_missing_values() {
        let empty = Values {
            timezone: Some("UTC".to_string()),
            ..Default::default()
        };
        assert_eq!(
            validate(&empty, None, false),
            [
                "Choose the product.",
                "Choose the installation disk.",
                "Choose how to log in."
            ]
        );
        let mut no_choice = values();
        no_choice.existing = None;
        assert_eq!(
            validate(&no_choice, Some(&product(true, false)), false),
            [
                "Choose the mode of the product.",
                "Choose what to do with the content of the installation disk."
            ]
        );
        // An empty disk needs no choice.
        assert!(validate(&no_choice, Some(&product(false, false)), true).is_empty());
    }

    #[test]
    fn test_validate_license_and_passwords() {
        let product = product(false, true);
        assert_eq!(
            validate(&values(), Some(&product), false),
            ["Accept the license to continue."]
        );
        let mut accepted = values();
        accepted.accepted_licenses = vec!["license".to_string()];
        assert!(validate(&accepted, Some(&product), false).is_empty());

        let mut mismatch = accepted.clone();
        mismatch.root_password_confirmation = "other".to_string();
        assert_eq!(
            validate(&mismatch, Some(&product), false),
            ["The passwords do not match."]
        );

        let mut user = accepted.clone();
        user.authentication = Some(Authentication::User);
        assert_eq!(
            validate(&user, Some(&product), false),
            ["Enter the full name and the username.", "Enter a password."]
        );
    }

    #[test]
    fn test_validate_kept_settings() {
        let kept = Values {
            product: Some("Tumbleweed".to_string()),
            custom_storage: vec!["/dev/sda".to_string()],
            keeps_accounts: true,
            timezone: Some("UTC".to_string()),
            ..Default::default()
        };
        assert!(validate(&kept, Some(&product(false, false)), false).is_empty());
    }
}
