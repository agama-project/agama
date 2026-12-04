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

//! Editing the JSON configuration with an external editor.

use std::future::Future;

/// What happened after running the editor (before validating).
#[derive(Clone, Debug, PartialEq)]
pub enum EditorRun {
    /// The editor could not be started.
    CannotStart(String),
    /// The editor finished with an error code.
    Failed,
    /// The configuration was not modified.
    Unchanged,
    /// The configuration was modified.
    Changed(String),
}

/// Final result of editing the configuration.
#[derive(Clone, Debug, PartialEq)]
pub enum EditOutcome {
    /// The editor could not be started.
    CannotStart(String),
    /// The editor finished with an error code.
    Failed,
    /// The configuration was not modified.
    Unchanged,
    /// The edited configuration is not valid.
    Invalid { error: String, text: String },
    /// The edited configuration is valid.
    Valid(serde_json::Value),
}

/// Classifies the result of running the editor.
///
/// The configuration is considered unchanged when the edited text is JSON equal to the original
/// one, so changes in whitespace or key order are ignored.
///
/// * `original`: configuration before editing.
/// * `result`: result of running the editor (see [crate::config::edit_text]).
pub fn classify(original: &serde_json::Value, result: anyhow::Result<Option<String>>) -> EditorRun {
    match result {
        Err(error) => EditorRun::CannotStart(format!("{error:#}")),
        Ok(None) => EditorRun::Failed,
        Ok(Some(text)) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(value) if &value == original => EditorRun::Unchanged,
            _ => EditorRun::Changed(text),
        },
    }
}

/// Validates the edited configuration, if changed, and returns the final outcome.
///
/// * `run`: result of running the editor.
/// * `validate`: function to validate the text and convert it to JSON.
pub async fn finish<F, Fut>(run: EditorRun, validate: F) -> EditOutcome
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = anyhow::Result<serde_json::Value>>,
{
    match run {
        EditorRun::CannotStart(error) => EditOutcome::CannotStart(error),
        EditorRun::Failed => EditOutcome::Failed,
        EditorRun::Unchanged => EditOutcome::Unchanged,
        EditorRun::Changed(text) => match validate(text.clone()).await {
            Ok(value) => EditOutcome::Valid(value),
            Err(error) => EditOutcome::Invalid {
                error: format!("{error:#}"),
                text,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;
    use serde_json::json;

    fn original() -> serde_json::Value {
        json!({ "product": { "id": "Tumbleweed" }, "root": { "password": "x" } })
    }

    #[test]
    fn test_classify_cannot_start() {
        let run = classify(&original(), Err(anyhow!("No such file or directory")));
        assert_eq!(
            run,
            EditorRun::CannotStart("No such file or directory".to_string())
        );
    }

    #[test]
    fn test_classify_failed() {
        assert_eq!(classify(&original(), Ok(None)), EditorRun::Failed);
    }

    #[test]
    fn test_classify_unchanged_ignores_formatting() {
        let text = r#"{"root":{"password":"x"},   "product": {"id": "Tumbleweed"}}"#;
        assert_eq!(
            classify(&original(), Ok(Some(text.to_string()))),
            EditorRun::Unchanged
        );
    }

    #[test]
    fn test_classify_changed() {
        let text = r#"{"product": {"id": "SLES"}}"#;
        assert_eq!(
            classify(&original(), Ok(Some(text.to_string()))),
            EditorRun::Changed(text.to_string())
        );
    }

    #[test]
    fn test_classify_not_json_is_changed() {
        let text = "{ not json";
        assert_eq!(
            classify(&original(), Ok(Some(text.to_string()))),
            EditorRun::Changed(text.to_string())
        );
    }

    #[tokio::test]
    async fn test_finish_valid() {
        let run = EditorRun::Changed(r#"{"a": 1}"#.to_string());
        let outcome = finish(run, |text| async move { Ok(serde_json::from_str(&text)?) }).await;
        assert_eq!(outcome, EditOutcome::Valid(json!({ "a": 1 })));
    }

    #[tokio::test]
    async fn test_finish_invalid_keeps_text() {
        let run = EditorRun::Changed("{ not json".to_string());
        let outcome = finish(run, |_| async { Err(anyhow!("invalid profile")) }).await;
        assert_eq!(
            outcome,
            EditOutcome::Invalid {
                error: "invalid profile".to_string(),
                text: "{ not json".to_string()
            }
        );
    }

    #[tokio::test]
    async fn test_finish_does_not_validate_unchanged() {
        let outcome = finish(EditorRun::Unchanged, |_| async {
            panic!("should not validate")
        })
        .await;
        assert_eq!(outcome, EditOutcome::Unchanged);
    }
}
