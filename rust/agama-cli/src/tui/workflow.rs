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

//! Decides which screen the TUI displays from Agama's state.

use agama_lib::monitor::InstallationStatus;
use agama_utils::api::status::Stage;

/// Screens of the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenKind {
    /// Progress and questions.
    Monitor,
    /// Summary of the configuration.
    Overview,
    /// List of issues.
    Issues,
    /// Storage actions and installation confirmation.
    Install,
    /// No product has been selected yet.
    NoProduct,
}

/// What the TUI must do according to Agama's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Display the given screen.
    Show(ScreenKind),
    /// Exit the TUI and print the status report.
    Exit,
}

/// Decides what to display.
///
/// The rules are checked in order:
///
/// 1. Running tasks or progresses: monitor.
/// 2. Pending questions: monitor.
/// 3. Installation finished or failed: exit.
/// 4. Any stage other than configuring (e.g., installing): monitor.
/// 5. No product selected: "no product" screen.
/// 6. Product selected: the current idle screen if it is still valid, the overview otherwise.
///
/// * `status`: current installation status.
/// * `current`: screen currently displayed, if any.
pub fn decide(status: &InstallationStatus, current: Option<ScreenKind>) -> Decision {
    if !status.is_idle() {
        return Decision::Show(ScreenKind::Monitor);
    }

    if status.questions.iter().any(|q| q.answer.is_none()) {
        return Decision::Show(ScreenKind::Monitor);
    }

    match status.status.stage {
        Stage::Finished | Stage::Failed => return Decision::Exit,
        Stage::Configuring => {}
        Stage::Installing | Stage::Unknown => return Decision::Show(ScreenKind::Monitor),
    }

    if !status.has_product() {
        return Decision::Show(ScreenKind::NoProduct);
    }

    let has_issues = !status.issues.is_empty();
    let screen = match current {
        Some(ScreenKind::Issues) if has_issues => ScreenKind::Issues,
        Some(ScreenKind::Install) if !has_issues => ScreenKind::Install,
        _ => ScreenKind::Overview,
    };
    Decision::Show(screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::*;
    use agama_utils::api::{question::Answer, scope::Scope, status::Task};

    fn show(kind: ScreenKind) -> Decision {
        Decision::Show(kind)
    }

    #[test]
    fn test_busy_with_progress() {
        assert_eq!(decide(&busy_status(), None), show(ScreenKind::Monitor));
        assert_eq!(
            decide(&busy_status(), Some(ScreenKind::Overview)),
            show(ScreenKind::Monitor)
        );
    }

    #[test]
    fn test_busy_with_tasks() {
        let mut status = idle_status();
        status.status.tasks = vec![Task {
            id: 1,
            name: "storage_config".to_string(),
            description: "Probing".to_string(),
            scope: Scope::Storage,
        }];
        assert_eq!(decide(&status, None), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_pending_question() {
        assert_eq!(decide(&question_status(), None), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_answered_question() {
        let mut status = idle_status();
        let mut question = yes_no_question(1);
        question.answer = Some(Answer::new("yes"));
        status.questions = vec![question];
        assert_eq!(decide(&status, None), show(ScreenKind::Overview));
    }

    #[test]
    fn test_finished_or_failed() {
        for stage in [Stage::Finished, Stage::Failed] {
            let mut status = idle_status();
            status.status.stage = stage;
            assert_eq!(decide(&status, Some(ScreenKind::Monitor)), Decision::Exit);
        }
    }

    #[test]
    fn test_finished_but_busy() {
        let mut status = busy_status();
        status.status.stage = Stage::Finished;
        assert_eq!(decide(&status, None), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_installing_without_progress() {
        let mut status = idle_status();
        status.status.stage = Stage::Installing;
        assert_eq!(decide(&status, None), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_no_product() {
        let mut status = idle_status();
        status.system_info.product_id = None;
        assert_eq!(decide(&status, None), show(ScreenKind::NoProduct));
        assert_eq!(
            decide(&status, Some(ScreenKind::Overview)),
            show(ScreenKind::NoProduct)
        );
    }

    #[test]
    fn test_product_selected() {
        assert_eq!(decide(&idle_status(), None), show(ScreenKind::Overview));
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Monitor)),
            show(ScreenKind::Overview)
        );
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::NoProduct)),
            show(ScreenKind::Overview)
        );
    }

    #[test]
    fn test_keep_issues_screen_while_there_are_issues() {
        assert_eq!(
            decide(&issues_status(), Some(ScreenKind::Issues)),
            show(ScreenKind::Issues)
        );
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Issues)),
            show(ScreenKind::Overview)
        );
    }

    #[test]
    fn test_keep_install_screen_while_there_are_no_issues() {
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Install)),
            show(ScreenKind::Install)
        );
        assert_eq!(
            decide(&issues_status(), Some(ScreenKind::Install)),
            show(ScreenKind::Overview)
        );
    }
}
