// Copyright (c) [2025-2026] SUSE LLC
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

use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;
use serde_with::skip_serializing_none;

/// Software-related information of the system where the installer
/// is running.
#[skip_serializing_none]
#[derive(Clone, Debug, Default, Serialize, JsonSchema)]
pub struct SystemInfo {
    /// List of known patterns.
    pub patterns: Vec<Pattern>,
    /// Registration information
    pub registration: Option<RegistrationInfo>,
}

/// Repository specification.
#[derive(Clone, Debug, PartialEq)]
pub struct Repository {
    /// Repository alias. It has to be unique.
    pub alias: String,
    /// Repository name
    pub name: String,
    /// Repository URL (raw format without expanded variables)
    pub url: String,
    /// Whether the repository is enabled
    pub enabled: bool,
    /// Whether the repository is predefined (offline base repo, DUD repositories, etc.)
    pub predefined: bool,
    /// Whether autorefresh is enabled for this repository
    pub autorefresh: bool,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Pattern {
    /// Pattern name (eg., "aaa_base", "gnome")
    pub name: String,
    /// Pattern category (e.g., "Production")
    pub category: String,
    /// Pattern description
    pub description: String,
    /// Pattern summary
    pub summary: String,
    /// Pattern order
    pub order: String,
    /// Whether the pattern is selected by default
    pub preselected: bool,
    /// Whether the pattern represents a desktop (e.g., gnome).
    pub desktop: bool,
}

#[skip_serializing_none]
#[derive(Clone, Default, Serialize, JsonSchema)]
pub struct RegistrationInfo {
    /// Registration code.
    pub code: Option<String>,
    /// Registration e-mail.
    pub email: Option<String>,
    /// URL of the registration server.
    pub url: Option<url::Url>,
    /// Available add-ons.
    pub addons: Vec<AddonInfo>,
}

impl fmt::Debug for RegistrationInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            code,
            email,
            url,
            addons,
        } = self;

        f.debug_struct("RegistrationInfo")
            .field("code", &code.as_ref().map(|_| "[FILTERED]"))
            .field("email", email)
            .field("url", url)
            .field("addons", addons)
            .finish()
    }
}

/// Addon registration
#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddonInfo {
    /// Addon identifier
    pub id: String,
    /// Version of the addon
    pub version: String,
    /// User visible name
    pub label: String,
    /// Whether the addon is mirrored on the RMT server, on SCC it is always `true`
    pub available: bool,
    /// Whether a registration code is required for registering the addon
    pub free: bool,
    /// Whether the addon is recommended for the users
    pub recommended: bool,
    /// Short description of the addon (translated)
    pub description: String,
    /// Release status of the addon, e.g. "beta"
    pub release: String,
    /// Whether the addon is registered
    pub registration: AddonRegistration,
}

#[derive(Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[serde(tag = "status")]
pub enum AddonRegistration {
    Registered { code: Option<String> },
    NotRegistered,
}

impl fmt::Debug for AddonRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registered { code } => f
                .debug_struct("Registered")
                .field("code", &code.as_ref().map(|_| "[FILTERED]"))
                .finish(),
            Self::NotRegistered => write!(f, "NotRegistered"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AddonInfo, AddonRegistration, RegistrationInfo};

    #[test]
    fn test_registration_info_debug() {
        let state = RegistrationInfo {
            code: Some("secret_code".to_string()),
            email: Some("me@example.org".to_string()),
            url: None,
            addons: vec![AddonInfo {
                id: "sle-ha".to_string(),
                version: "16.0".to_string(),
                label: "HA".to_string(),
                available: true,
                free: false,
                recommended: false,
                description: "HA".to_string(),
                release: "beta".to_string(),
                registration: AddonRegistration::Registered {
                    code: Some("secret_addon_code".to_string()),
                },
            }],
        };

        let debug_output = format!("{:?}", state);
        assert!(debug_output.contains("code: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret_code"));
        assert!(!debug_output.contains("secret_addon_code"));

        let state_no_code = RegistrationInfo {
            code: None,
            email: None,
            url: None,
            addons: vec![],
        };
        let debug_output_no_code = format!("{:?}", state_no_code);
        assert!(debug_output_no_code.contains("code: None"));
    }

    #[test]
    fn test_addon_registration_debug() {
        let reg = AddonRegistration::Registered {
            code: Some("secret_addon_code".to_string()),
        };
        let debug_output = format!("{:?}", reg);
        assert!(debug_output.contains("code: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret_addon_code"));

        let reg_no_code = AddonRegistration::Registered { code: None };
        let debug_output_no_code = format!("{:?}", reg_no_code);
        assert!(debug_output_no_code.contains("code: None"));

        let not_reg = AddonRegistration::NotRegistered;
        assert_eq!(format!("{:?}", not_reg), "NotRegistered");
    }
}
