// Copyright (c) [2025] SUSE LLC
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

use merge::Merge;
use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};

/// Schema for the static hostname field: a valid hostname (up to 64 characters),
/// an empty string (to clear the static hostname and fall back to transient mode),
/// or null.
fn static_hostname_schema(_gen: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "anyOf": [
            {
                "type": "string",
                "format": "hostname",
                "maxLength": 64
            },
            {
                "const": ""
            },
            {
                "type": "null"
            }
        ]
    })
}

/// Hostname config.
#[derive(Clone, Debug, Default, Merge, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "hostname.Config", title = "Hostname settings")]
pub struct Config {
    /// System static hostname.
    #[schemars(example = &"agama-host.example.com", schema_with = "static_hostname_schema")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(strategy = merge::option::overwrite_none)]
    pub r#static: Option<String>,
    /// System transient hostname.
    #[schemars(example = &"agama-host", length(max = 64), extend("format" = "hostname"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(alias = "transient")]
    #[merge(strategy = merge::option::overwrite_none)]
    pub hostname: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hostname_config_schema() {
        let schema = schemars::schema_for!(Config);
        let value = serde_json::to_value(&schema).unwrap();
        let props = &value["properties"];

        // Neither field should be required.
        assert!(value.get("required").is_none());

        // `static` allows a valid hostname (<= 64 chars), empty string, or null.
        let static_any_of = props["static"]["anyOf"]
            .as_array()
            .expect("static should have anyOf");
        assert!(static_any_of.iter().any(|s| {
            s["type"] == "string" && s["format"] == "hostname" && s["maxLength"] == 64
        }));
        assert!(static_any_of.iter().any(|s| s["const"] == ""));
        assert!(static_any_of.iter().any(|s| s["type"] == "null"));

        // `hostname` (transient) requires a valid hostname (<= 64 chars) when set.
        assert_eq!(props["hostname"]["format"], "hostname");
        assert_eq!(props["hostname"]["maxLength"], 64);
    }
}
