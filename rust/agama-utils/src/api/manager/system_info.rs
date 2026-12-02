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

use super::License;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Global information of the system where the installer is running.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "manager.SystemInfo")]
pub struct SystemInfo {
    /// List of known products.
    pub products: Vec<Product>,
    /// List of available licenses (in the current system language).
    pub licenses: Vec<License>,
    /// Hardware information
    pub hardware: HardwareInfo,
}

/// Represents a software product
#[derive(Clone, Default, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    /// Product ID (eg., "SLES", "Tumbleweed", etc.)
    pub id: String,
    /// Product name (e.g., "openSUSE Tumbleweed")
    pub name: String,
    /// Product description (translated to the current UI language)
    pub description: String,
    /// Product icon (e.g., "default.svg")
    pub icon: String,
    /// Registration requirement
    pub registration: bool,
    /// License IDs (a product may require accepting more than one).
    #[serde(default)]
    pub licenses: Vec<String>,
    /// Desktop selection mode
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_selection: Option<DesktopSelection>,
    /// Product modes (names and descriptions are translated to the current UI language)
    #[serde(default)]
    pub modes: Vec<ProductMode>,
}

/// Desktop selection mode for a product
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DesktopSelection {
    Optional,
    Suggested,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProductMode {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// Represents the hardware information of the underlying system.
#[derive(Clone, Default, Debug, Serialize, Deserialize, JsonSchema)]
pub struct HardwareInfo {
    /// CPU description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    /// Memory size (in bytes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<u64>,
    /// Computer model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
