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

//! Issues found while applying the network configuration.
//!
//! Unlike the issues registered in `issue::Service`, they do not block the installation: they let
//! the user know that part of the configuration could not be applied, e.g. a connection that does
//! not come up.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Kind of issue, for clients to tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "network.IssueClass")]
pub enum NetworkIssueClass {
    /// The configuration is not valid, so the network keeps its previous state.
    ConfigRejected,
    /// The configuration could not be written, so the network keeps its previous state.
    ConfigNotApplied,
    /// A connection could not be removed.
    RemoveFailed,
    /// A connection could not be activated.
    ActivationFailed,
    /// A connection did not come up in time.
    ActivationTimeout,
    /// A connection could not be deactivated.
    DeactivationFailed,
}

/// An issue found while applying the network configuration.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "network.Issue")]
pub struct NetworkIssue {
    /// Kind of issue, for clients to tell them apart.
    pub class: NetworkIssueClass,
    /// Translated description of the issue.
    pub description: String,
    /// Technical details, e.g. the error reported by NetworkManager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// ID of the connection the issue is about, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// Name of the device the issue is about, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

// The details are free text coming from NetworkManager, so there is no way to be sure that they do
// not contain anything confidential (e.g., a password). They are kept out of the logs.
impl fmt::Debug for NetworkIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            class,
            description,
            details,
            connection,
            device,
        } = self;

        f.debug_struct("NetworkIssue")
            .field("class", class)
            .field("description", description)
            .field("details", &details.as_ref().map(|_| "[FILTERED]"))
            .field("connection", connection)
            .field("device", device)
            .finish()
    }
}

impl NetworkIssue {
    /// Returns an issue.
    ///
    /// * `class`: kind of issue.
    /// * `description`: translated description.
    pub fn new(class: NetworkIssueClass, description: String) -> Self {
        Self {
            class,
            description,
            details: None,
            connection: None,
            device: None,
        }
    }

    /// Sets the technical details.
    pub fn with_details(mut self, details: impl ToString) -> Self {
        self.details = Some(details.to_string());
        self
    }

    /// Sets the connection and, when it is bound to one, the device the issue is about.
    pub fn with_connection(mut self, id: &str, device: Option<&str>) -> Self {
        self.connection = Some(id.to_string());
        self.device = device.map(str::to_string);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_debug_filters_the_details() {
        let issue = NetworkIssue::new(NetworkIssueClass::ActivationFailed, "failed".to_string())
            .with_details("psk: s3cret")
            .with_connection("wifi", Some("wlan0"));

        let debug = format!("{issue:?}");
        assert!(!debug.contains("s3cret"));
        assert!(debug.contains("[FILTERED]"));
        assert!(debug.contains("wifi"));
    }

    #[test]
    fn test_debug_without_details() {
        let issue = NetworkIssue::new(NetworkIssueClass::ActivationFailed, "failed".to_string());

        assert!(format!("{issue:?}").contains("details: None"));
    }
}
