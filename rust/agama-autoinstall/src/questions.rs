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

//! This module offers a mechanism to ask questions to users.

use agama_lib::{
    http::BaseHTTPClient, profile::UnsupportedElement,
    questions::http_client::HTTPClient as QuestionsHTTPClient,
};
use agama_utils::api::question::QuestionSpec;
use agama_utils::api::ProblemDetails;
use gettextrs::gettext;

pub struct UserQuestions {
    questions: QuestionsHTTPClient,
}

impl UserQuestions {
    pub fn new(client: BaseHTTPClient) -> Self {
        Self {
            questions: QuestionsHTTPClient::new(client),
        }
    }

    /// Asks the user whether to retry loading the profile or the script.
    pub async fn should_retry(
        &self,
        title: &str,
        text: &str,
        error: &str,
        url: &str,
    ) -> anyhow::Result<Option<String>> {
        let localized_retry = gettextrs::gettext("Reload configuration");
        let localized_manual = gettextrs::gettext("Skip and configure manually");
        let question = QuestionSpec::new(title, text, "autoinstallError")
            .with_actions(&[
                ("Retry", localized_retry.as_str()),
                ("Manual", localized_manual.as_str()),
            ])
            .as_string()
            .with_default_action("Manual")
            .with_data(&[("error", error), ("originalValue", url)]);

        let question = self.questions.create_question(&question).await?;
        let answer = self.questions.get_answer(question.id).await?;
        if answer.action == "Manual" {
            Ok(None)
        } else {
            Ok(Some(answer.value.unwrap_or(url.to_string())))
        }
    }

    /// Asks the user whether to continue despite unsupported AutoYaST elements.
    ///
    /// Returns `true` if the user chose to continue.
    pub async fn ask_unsupported_elements(
        &self,
        elements: &[UnsupportedElement],
    ) -> anyhow::Result<bool> {
        let keys: Vec<&str> = elements.iter().map(|e| e.key.as_str()).collect();
        let text = format!(
            "{} {}.",
            gettextrs::gettext("Found unsupported elements in the AutoYaST profile:"),
            keys.join(", ")
        );

        let unsupported: Vec<&str> = elements
            .iter()
            .filter(|e| e.support == "no")
            .map(|e| e.key.as_str())
            .collect();
        let planned: Vec<&str> = elements
            .iter()
            .filter(|e| e.support == "planned")
            .map(|e| e.key.as_str())
            .collect();

        let localized_load = gettextrs::gettext("Load the profile");
        let localized_skip = gettextrs::gettext("Skip");
        let question = QuestionSpec::new(
            &gettext("Unsupported AutoYaST elements"),
            &text,
            "autoyastUnsupported",
        )
        .with_actions(&[
            ("Continue", localized_load.as_str()),
            ("Abort", localized_skip.as_str()),
        ])
        .with_default_action("Continue")
        .with_data(&[
            ("planned", planned.join(",").as_str()),
            ("unsupported", unsupported.join(",").as_str()),
        ]);

        let question = self.questions.create_question(&question).await?;
        let answer = self.questions.get_answer(question.id).await?;
        Ok(answer.action == "Continue")
    }

    /// Reports that autoinstallation could not start. No further actions required, just
    /// information.
    ///
    /// Returns Ok()
    pub async fn autoinstall_start_failed(&self, problem: &ProblemDetails) -> anyhow::Result<()> {
        let question_text = gettextrs::gettext("Failed to start auto-installation");

        let (details, issues_json) = match problem {
            ProblemDetails::PendingIssues { detail, issues, .. } => {
                let mut lines = Vec::new();

                for issue in issues {
                    if let Some(d) = &issue.details {
                        lines.push(format!("• {}: {}", issue.description, d));
                    } else {
                        lines.push(format!("• {}", issue.description));
                    }
                }

                let text = if lines.is_empty() {
                    detail.clone()
                } else {
                    format!("{}\n\n{}", detail, lines.join("\n"))
                };

                let json = serde_json::to_string(issues).unwrap_or_default();

                (text, json)
            }
            _ => (problem.details(), String::new()),
        };

        let question_spec =
            QuestionSpec::new("AutoinstallNotStarted", &question_text, "autoinstallError")
                .with_data(&[
                    ("details", &details),
                    ("error", &details),
                    ("issues", &issues_json),
                ])
                .with_action_ids(&["Ok"])
                .with_default_action("Ok");

        let question = self.questions.create_question(&question_spec).await?;
        let _answer = self.questions.get_answer(question.id).await?;

        Ok(())
    }
}
