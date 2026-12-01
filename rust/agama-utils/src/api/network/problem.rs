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

//! Problems found while applying the network configuration.
//!
//! Unlike Agama issues, they do not block the installation: they let the user know that part of
//! the configuration could not be applied, e.g. a connection that does not come up.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How serious a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "network.ProblemSeverity")]
pub enum ProblemSeverity {
    /// Part of the configuration could not be applied.
    Error,
    /// The configuration was applied, but something may not work as expected.
    Warning,
}

/// Kind of problem, for clients to tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "network.ProblemClass")]
pub enum ProblemClass {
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

/// A problem found while applying the network configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "network.Problem")]
pub struct Problem {
    /// How serious the problem is.
    pub severity: ProblemSeverity,
    /// Kind of problem, for clients to tell them apart.
    pub class: ProblemClass,
    /// Translated description of the problem.
    pub description: String,
    /// Technical details, e.g. the error reported by NetworkManager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// ID of the connection the problem is about, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// Name of the device the problem is about, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

impl Problem {
    /// Returns an error problem.
    ///
    /// * `class`: kind of problem.
    /// * `description`: translated description.
    pub fn error(class: ProblemClass, description: String) -> Self {
        Self {
            severity: ProblemSeverity::Error,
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

    /// Sets the connection and, when it is bound to one, the device the problem is about.
    pub fn with_connection(mut self, id: &str, device: Option<&str>) -> Self {
        self.connection = Some(id.to_string());
        self.device = device.map(str::to_string);
        self
    }
}
