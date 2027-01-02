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

//! Checks that the profiles in `share/examples` are valid according to the profile schema.
//!
//! The schema is validated with format checking enabled, so this also guards against
//! `format` keywords rejecting real-world profiles.

pub mod common;
use agama_lib::profile::ValidationOutcome;
use std::path::{Path, PathBuf};

/// Examples that are not profiles (or are not expected to be valid), relative to
/// `share/examples`.
const SKIPPED: &[&str] = &[
    // Intentionally invalid, used as a negative test.
    "profile_tw_invalid.json",
    // Not a full configuration.
    "storage/model.json",
];

fn examples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../share/examples")
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    fn visit(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, found);
            } else if path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
    }

    let mut found = vec![];
    visit(dir, &mut found);
    found.sort();
    found
}

#[tokio::test]
async fn test_examples_are_valid() {
    let validator = common::build_test_validator("Config").await;
    let dir = examples_dir();
    let files = json_files(&dir);
    assert!(!files.is_empty(), "no examples found in {dir:?}");

    let failures: Vec<String> = files
        .iter()
        .filter(|f| {
            let relative = f.strip_prefix(&dir).unwrap();
            !SKIPPED.iter().any(|s| relative == Path::new(s))
        })
        .filter_map(|f| match validator.validate_file(f) {
            Ok(ValidationOutcome::Valid) => None,
            other => Some(format!(
                "{}: {other:?}",
                f.strip_prefix(&dir).unwrap().display()
            )),
        })
        .collect();

    assert!(
        failures.is_empty(),
        "invalid examples:\n{}",
        failures.join("\n")
    );
}
