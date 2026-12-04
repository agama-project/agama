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
    /// Product, installation disk, authentication and location.
    QuickSetup,
    /// Language and keyboard.
    L10n,
    /// Network of the installer (read-only).
    Network,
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
/// 5. The language and keyboard, quick setup and network screens are kept while displayed (the
///    user leaves them).
/// 6. No product selected and no localization settings: language and keyboard screen.
/// 7. No product selected: quick setup.
/// 8. Product selected: the current idle screen if it is still valid, the overview otherwise.
///
/// * `status`: current installation status.
/// * `current`: screen currently displayed, if any.
/// * `l10n_configured`: whether the configuration has localization settings.
pub fn decide(
    status: &InstallationStatus,
    current: Option<ScreenKind>,
    l10n_configured: bool,
) -> Decision {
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

    if let Some(kind @ (ScreenKind::L10n | ScreenKind::QuickSetup | ScreenKind::Network)) = current
    {
        return Decision::Show(kind);
    }

    if !status.has_product() {
        if !l10n_configured {
            return Decision::Show(ScreenKind::L10n);
        }
        return Decision::Show(ScreenKind::QuickSetup);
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
        assert_eq!(
            decide(&busy_status(), None, true),
            show(ScreenKind::Monitor)
        );
        assert_eq!(
            decide(&busy_status(), Some(ScreenKind::Overview), true),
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
        assert_eq!(decide(&status, None, true), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_pending_question() {
        assert_eq!(
            decide(&question_status(), None, true),
            show(ScreenKind::Monitor)
        );
    }

    #[test]
    fn test_answered_question() {
        let mut status = idle_status();
        let mut question = yes_no_question(1);
        question.answer = Some(Answer::new("yes"));
        status.questions = vec![question];
        assert_eq!(decide(&status, None, true), show(ScreenKind::Overview));
    }

    #[test]
    fn test_finished_or_failed() {
        for stage in [Stage::Finished, Stage::Failed] {
            let mut status = idle_status();
            status.status.stage = stage;
            assert_eq!(
                decide(&status, Some(ScreenKind::Monitor), true),
                Decision::Exit
            );
        }
    }

    #[test]
    fn test_finished_but_busy() {
        let mut status = busy_status();
        status.status.stage = Stage::Finished;
        assert_eq!(decide(&status, None, true), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_installing_without_progress() {
        let mut status = idle_status();
        status.status.stage = Stage::Installing;
        assert_eq!(decide(&status, None, true), show(ScreenKind::Monitor));
    }

    #[test]
    fn test_no_product() {
        let mut status = idle_status();
        status.system_info.product_id = None;
        assert_eq!(decide(&status, None, true), show(ScreenKind::QuickSetup));
        assert_eq!(
            decide(&status, Some(ScreenKind::Overview), true),
            show(ScreenKind::QuickSetup)
        );
    }

    #[test]
    fn test_nothing_configured_yet() {
        let mut status = idle_status();
        status.system_info.product_id = None;
        assert_eq!(decide(&status, None, false), show(ScreenKind::L10n));
        assert_eq!(
            decide(&status, Some(ScreenKind::Monitor), false),
            show(ScreenKind::L10n)
        );
        // With a product, the localization settings do not matter.
        assert_eq!(
            decide(&idle_status(), None, false),
            show(ScreenKind::Overview)
        );
    }

    #[test]
    fn test_keep_l10n_screen_while_idle() {
        let mut no_product = idle_status();
        no_product.system_info.product_id = None;
        for status in [idle_status(), issues_status(), no_product] {
            assert_eq!(
                decide(&status, Some(ScreenKind::L10n), true),
                show(ScreenKind::L10n)
            );
        }
        assert_eq!(
            decide(&busy_status(), Some(ScreenKind::L10n), true),
            show(ScreenKind::Monitor)
        );
    }

    #[test]
    fn test_keep_quick_setup_while_idle() {
        let mut no_product = idle_status();
        no_product.system_info.product_id = None;
        for status in [idle_status(), issues_status(), no_product] {
            assert_eq!(
                decide(&status, Some(ScreenKind::QuickSetup), true),
                show(ScreenKind::QuickSetup)
            );
        }
        assert_eq!(
            decide(&busy_status(), Some(ScreenKind::QuickSetup), true),
            show(ScreenKind::Monitor)
        );
    }

    #[test]
    fn test_keep_network_screen_while_idle() {
        let mut no_product = idle_status();
        no_product.system_info.product_id = None;
        for status in [idle_status(), issues_status(), no_product] {
            assert_eq!(
                decide(&status, Some(ScreenKind::Network), false),
                show(ScreenKind::Network)
            );
        }
        assert_eq!(
            decide(&busy_status(), Some(ScreenKind::Network), true),
            show(ScreenKind::Monitor)
        );
    }

    #[test]
    fn test_product_selected() {
        assert_eq!(
            decide(&idle_status(), None, true),
            show(ScreenKind::Overview)
        );
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Monitor), true),
            show(ScreenKind::Overview)
        );
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Monitor), true),
            show(ScreenKind::Overview)
        );
    }

    #[test]
    fn test_keep_issues_screen_while_there_are_issues() {
        assert_eq!(
            decide(&issues_status(), Some(ScreenKind::Issues), true),
            show(ScreenKind::Issues)
        );
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Issues), true),
            show(ScreenKind::Overview)
        );
    }

    #[test]
    fn test_keep_install_screen_while_there_are_no_issues() {
        assert_eq!(
            decide(&idle_status(), Some(ScreenKind::Install), true),
            show(ScreenKind::Install)
        );
        assert_eq!(
            decide(&issues_status(), Some(ScreenKind::Install), true),
            show(ScreenKind::Overview)
        );
    }
}
