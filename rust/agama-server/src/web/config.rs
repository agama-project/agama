// Copyright (c) [2024] SUSE LLC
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

//! Handles Agama web server configuration.
//!
//! The configuration can be written in YAML or JSON formats, although we plan to choose just one
//! of them in the future. It is read from the following locations:
//!
//! * `/usr/etc/agama.d/server.{json/yaml}`
//! * `/etc/agama.d/server.{json/yaml}`
//! * `etc/agama.d/server.{json/yaml}`
//!
//! All the settings are merged into a single configuration. The values in the latter locations
//! take precedence.

use std::fmt;

use config::{Config, ConfigError, File};
use rand::distr::{Alphanumeric, SampleString};
use serde::Deserialize;

/// Web service configuration.
#[derive(Clone, Deserialize)]
pub struct ServiceConfig {
    /// Key to sign the JSON Web Tokens.
    pub jwt_secret: String,
    /// Dedicated token for MCP server authentication.
    #[serde(default)]
    pub mcp_token: Option<String>,
}

impl fmt::Debug for ServiceConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            jwt_secret: _,
            mcp_token,
        } = self;

        f.debug_struct("ServiceConfig")
            .field("jwt_secret", &"[FILTERED]")
            .field("mcp_token", &mcp_token.as_ref().map(|_| "[FILTERED]"))
            .finish()
    }
}

impl fmt::Debug for ServiceConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { jwt_secret: _ } = self;

        f.debug_struct("ServiceConfig")
            .field("jwt_secret", &"[FILTERED]")
            .finish()
    }
}

impl ServiceConfig {
    pub fn load() -> Result<Self, ConfigError> {
        const JWT_SECRET_SIZE: usize = 30;
        let jwt_secret: String = Alphanumeric.sample_string(&mut rand::rng(), JWT_SECRET_SIZE);

        let config = Config::builder()
            .set_default("jwt_secret", jwt_secret)?
            .add_source(File::with_name("/usr/etc/agama.d/server").required(false))
            .add_source(File::with_name("/etc/agama.d/server").required(false))
            .add_source(File::with_name("etc/agama.d/server").required(false))
            .build()?;
        config.try_deserialize()
    }
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            jwt_secret: "".to_string(),
            mcp_token: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ServiceConfig;

    #[test]
    fn test_service_config_debug() {
        let config = ServiceConfig {
            jwt_secret: "secret_jwt_key".to_string(),
            mcp_token: Some("secret_mcp_token".to_string()),
        };
        let debug_output = format!("{:?}", config);
        assert!(debug_output.contains("jwt_secret: \"[FILTERED]\""));
        assert!(debug_output.contains("mcp_token: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret_jwt_key"));
        assert!(!debug_output.contains("secret_mcp_token"));

        let empty_config = ServiceConfig::default();
        let empty_debug = format!("{:?}", empty_config);
        assert!(empty_debug.contains("mcp_token: None"));
    }
}
