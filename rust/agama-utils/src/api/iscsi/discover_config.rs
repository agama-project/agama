// Copyright (c) [2026] SUSE LLC
//
// All Rights Reserved.
//
// This program is free software; you can redistribute it and/or modify it
// under the terms of the GNU General Public License as published by the Free
// Software Foundation; either version 2 of the License, or (at your option)
// any later version.
//f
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
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverConfig {
    pub address: String,
    pub port: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiator_username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiator_password: Option<String>,
}

impl fmt::Debug for DiscoverConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            address,
            port,
            username,
            password,
            initiator_username,
            initiator_password,
        } = self;

        f.debug_struct("DiscoverConfig")
            .field("address", address)
            .field("port", port)
            .field("username", username)
            .field("password", &password.as_ref().map(|_| "[FILTERED]"))
            .field("initiator_username", initiator_username)
            .field(
                "initiator_password",
                &initiator_password.as_ref().map(|_| "[FILTERED]"),
            )
            .finish()
    }
}

impl DiscoverConfig {
    pub fn new(address: &str, port: u32) -> Self {
        Self {
            address: String::from(address),
            port,
            username: None,
            password: None,
            initiator_username: None,
            initiator_password: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DiscoverConfig;

    #[test]
    fn test_discover_config_debug() {
        let config = DiscoverConfig {
            address: "192.168.1.1".to_string(),
            port: 3260,
            username: Some("user".to_string()),
            password: Some("secret1".to_string()),
            initiator_username: Some("init_user".to_string()),
            initiator_password: Some("secret2".to_string()),
        };

        let debug_output = format!("{:?}", config);
        assert!(debug_output.contains("password: Some(\"[FILTERED]\")"));
        assert!(debug_output.contains("initiator_password: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret1"));
        assert!(!debug_output.contains("secret2"));

        let empty_config = DiscoverConfig::new("192.168.1.1", 3260);
        let empty_debug = format!("{:?}", empty_config);
        assert!(empty_debug.contains("password: None"));
        assert!(empty_debug.contains("initiator_password: None"));
    }
}
