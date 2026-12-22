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
use agama_lib::profile::{ProfileValidator, ValidationOutcome};
use serde_json::json;

async fn validator() -> ProfileValidator {
    common::build_test_validator("Config").await
}

async fn validate(profile: serde_json::Value) -> ValidationOutcome {
    validator()
        .await
        .validate_str(&profile.to_string())
        .unwrap()
}

#[tokio::test]
async fn test_valid_static_hostnames() {
    let fqdn_64 = format!("a.{}", "b".repeat(62));
    assert_eq!(fqdn_64.len(), 64);

    for name in ["agama", "my-host.example.com", "a", "", &fqdn_64] {
        let profile = json!({ "hostname": { "static": name } });
        let outcome = validate(profile).await;
        assert!(
            matches!(outcome, ValidationOutcome::Valid),
            "Expected valid static hostname '{name}', got: {outcome:?}"
        );
    }
}

#[tokio::test]
async fn test_invalid_static_hostnames() {
    let too_long = "a".repeat(65);
    let label_64 = "a".repeat(64);

    for name in [
        "agama abc",
        "-leading",
        "trailing-",
        "empty..label",
        "invalid_underscore",
        &too_long,
        &label_64,
    ] {
        let profile = json!({ "hostname": { "static": name } });
        let outcome = validate(profile).await;
        assert!(
            matches!(outcome, ValidationOutcome::NotValid(_)),
            "Expected invalid static hostname '{name}' to be rejected"
        );
    }
}

#[tokio::test]
async fn test_valid_transient_hostnames() {
    let fqdn_64 = format!("a.{}", "b".repeat(62));

    for name in ["agama", "my-host.example.com", "a", &fqdn_64] {
        let profile = json!({ "hostname": { "hostname": name } });
        let outcome = validate(profile).await;
        assert!(
            matches!(outcome, ValidationOutcome::Valid),
            "Expected valid transient hostname '{name}', got: {outcome:?}"
        );
    }
}

#[tokio::test]
async fn test_invalid_transient_hostnames() {
    let too_long = "a".repeat(65);

    for name in [
        "",
        "agama abc",
        "-leading",
        "trailing-",
        "empty..label",
        &too_long,
    ] {
        let profile = json!({ "hostname": { "hostname": name } });
        let outcome = validate(profile).await;
        assert!(
            matches!(outcome, ValidationOutcome::NotValid(_)),
            "Expected invalid transient hostname '{name}' to be rejected"
        );
    }
}
