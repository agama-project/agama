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

//! Checks the hostname part of the profile schema, generated from the types of the API.

pub mod common;
use agama_lib::profile::ValidationOutcome;
use serde_json::json;

async fn assert_hostnames(field: &str, names: &[&str], valid: bool) {
    let validator = common::build_test_validator("Config").await;
    for name in names {
        let profile = json!({ "hostname": { field: name } }).to_string();
        let outcome = validator.validate_str(&profile).unwrap();
        assert_eq!(
            matches!(outcome, ValidationOutcome::Valid),
            valid,
            "{field} '{name}': expected valid={valid}, got {outcome:?}"
        );
    }
}

#[tokio::test]
async fn test_hostnames_valid_for_both_fields() {
    let fqdn_64 = format!("a.{}", "b".repeat(62));
    assert_eq!(fqdn_64.len(), 64);
    let names = ["agama", "my-host.example.com", "a", &fqdn_64];
    for field in ["static", "hostname"] {
        assert_hostnames(field, &names, true).await;
    }
}

#[tokio::test]
async fn test_hostnames_invalid_for_both_fields() {
    let too_long = "a".repeat(65);
    let label_64 = "a".repeat(64);
    let names = [
        "agama abc",
        "-leading",
        "trailing-",
        "empty..label",
        "invalid_underscore",
        &too_long,
        &label_64,
    ];
    for field in ["static", "hostname"] {
        assert_hostnames(field, &names, false).await;
    }
}

#[tokio::test]
async fn test_empty_hostname_handling() {
    assert_hostnames("static", &[""], true).await;
    assert_hostnames("hostname", &[""], false).await;
}
