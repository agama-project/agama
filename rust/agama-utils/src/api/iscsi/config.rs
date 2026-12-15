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

use std::fmt;

use merge::Merge;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "iscsi.Config")]
pub struct Config(pub Value);

fn mask_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut new_map = serde_json::Map::new();
            for (k, v) in map {
                if k.to_ascii_lowercase().contains("password") {
                    if v.is_null() || v.as_str().is_some_and(|s| s.is_empty()) {
                        new_map.insert(k.clone(), v.clone());
                    } else {
                        new_map.insert(k.clone(), Value::String("[FILTERED]".to_string()));
                    }
                } else {
                    new_map.insert(k.clone(), mask_value(v));
                }
            }
            Value::Object(new_map)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(mask_value).collect()),
        other => other.clone(),
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(value) = self;
        f.debug_tuple("Config").field(&mask_value(value)).finish()
    }
}

impl Default for Config {
    fn default() -> Self {
        Config(Value::Object(serde_json::Map::new()))
    }
}

impl Merge for Config {
    // Merge by using "ignore" strategy, that is, lhs takes precedence over rhs.
    // Note that the new config is used as lhs, for example: new_config.merge(old_config). This
    // implies we want to keep the current values of lhs and only the missing values are taken from
    // rhs.
    fn merge(&mut self, rhs: Self) {
        let lhs_value = &mut self.0;
        let rhs_value = rhs.0;

        let Value::Object(lhs_object) = lhs_value else {
            return;
        };

        let Value::Object(rhs_object) = rhs_value else {
            return;
        };

        for (k, v) in rhs_object {
            lhs_object.entry(k).or_insert(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_from_empty() {
        let original: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini.test",
                "targets": [
                    { "name": "target.test" }
                 ]
            }
            "#,
        )
        .unwrap();

        let mut config: Config = serde_json::from_str(r#"{}"#).unwrap();

        config.merge(original.clone());
        assert_eq!(config, original);
    }

    #[test]
    fn test_merge_initiator() {
        let original: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini.test",
                "targets": [
                    { "name": "target1.test" }
                 ]
            }
            "#,
        )
        .unwrap();

        let mut config: Config = serde_json::from_str(
            r#"
            {
                "targets": [
                    { "name": "target2.test" }
                 ]
            }
            "#,
        )
        .unwrap();

        let result: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini.test",
                "targets": [
                    { "name": "target2.test" }
                ]
            }
            "#,
        )
        .unwrap();

        config.merge(original);
        assert_eq!(config, result);
    }

    #[test]
    fn test_merge_targets() {
        let original: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini1.test",
                "targets": [
                    { "name": "target1.test" }
                 ]
            }
            "#,
        )
        .unwrap();

        let mut config: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini2.test"
            }
            "#,
        )
        .unwrap();

        let result: Config = serde_json::from_str(
            r#"
            {
                "initiator": "ini2.test",
                "targets": [
                    { "name": "target1.test" }
                ]
            }
            "#,
        )
        .unwrap();

        config.merge(original);
        assert_eq!(config, result);
    }

    #[test]
    fn test_iscsi_config_debug() {
        let json_str = r#"{
            "targets": [
                {
                    "name": "iqn.2023.com.example:target",
                    "authByTarget": {
                        "username": "user1",
                        "password": "target_secret_password",
                        "reversePassword": "reverse_secret_password"
                    },
                    "authByInitiator": {
                        "username": "init1",
                        "password": "initiator_secret_password"
                    }
                },
                {
                    "name": "iqn.2023.com.example:target2",
                    "authByTarget": {
                        "username": "user2",
                        "password": "",
                        "reversePassword": null
                    }
                }
            ]
        }"#;
        let config: Config = serde_json::from_str(json_str).unwrap();
        let debug_output = format!("{:?}", config);
        assert!(debug_output.contains("\"password\": String(\"[FILTERED]\")"));
        assert!(debug_output.contains("\"reversePassword\": String(\"[FILTERED]\")"));
        assert!(debug_output.contains("\"password\": String(\"\")"));
        assert!(debug_output.contains("\"reversePassword\": Null"));
        assert!(!debug_output.contains("target_secret_password"));
        assert!(!debug_output.contains("reverse_secret_password"));
        assert!(!debug_output.contains("initiator_secret_password"));
    }
}
