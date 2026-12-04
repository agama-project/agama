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

//! Helpers shared by the monitor and TUI tests.

use std::collections::HashMap;

use agama_lib::monitor::{InstallationStatus, SystemInfo};
use agama_utils::api::{
    self,
    issue::{Issue, IssueWithScope},
    progress::Progress,
    question::{Action, Question, QuestionField, QuestionSpec, SelectionOption},
    scope::Scope,
};
use ratatui::buffer::Buffer;

use super::{ProductInfo, Products};

/// Idle status with a selected product and no issues.
pub fn idle_status() -> InstallationStatus {
    InstallationStatus {
        status: api::status::Status::default(),
        issues: vec![],
        questions: vec![],
        system_info: SystemInfo {
            hostname: "agama".to_string(),
            ip: "192.168.122.10".to_string(),
            machine: "QEMU Standard PC".to_string(),
            product_id: Some("Tumbleweed".to_string()),
            product_mode: None,
        },
    }
}

/// Status with progress for the manager and the storage scopes.
pub fn busy_status() -> InstallationStatus {
    let mut status = idle_status();
    let mut manager = Progress::new(Scope::Manager, 3, "Configuring the system".to_string());
    manager.index = 1;
    let mut storage = Progress::new(Scope::Storage, 2, "Probing devices".to_string());
    storage.index = 1;
    status.status.progresses = vec![manager, storage];
    status
}

/// Idle status with two issues.
pub fn issues_status() -> InstallationStatus {
    let mut status = idle_status();
    status.issues = vec![
        IssueWithScope {
            scope: Scope::Storage,
            issue: Issue::new("proposal", "Cannot calculate a storage layout"),
        },
        IssueWithScope {
            scope: Scope::Users,
            issue: Issue::new("root", "No authentication method for root"),
        },
    ];
    status
}

/// A question with a selector field and two actions.
pub fn select_question(id: u32) -> Question {
    let mut spec = QuestionSpec::new("Choose", "Which device should be used?", "device");
    spec.field = QuestionField::Select {
        options: vec![
            SelectionOption::new("sda", "/dev/sda"),
            SelectionOption::new("sdb", "/dev/sdb"),
        ],
    };
    spec.actions = vec![Action::new("next", "Next"), Action::new("cancel", "Cancel")];
    spec.default_action = Some("next".to_string());
    Question::new(id, spec)
}

/// A question with only two actions.
pub fn yes_no_question(id: u32) -> Question {
    let mut spec = QuestionSpec::new("Confirm", "Do you want to continue?", "confirm");
    spec.actions = vec![Action::new("yes", "Yes"), Action::new("no", "No")];
    spec.default_action = Some("yes".to_string());
    Question::new(id, spec)
}

/// Status with a pending question.
pub fn question_status() -> InstallationStatus {
    let mut status = idle_status();
    status.questions = vec![select_question(1)];
    status
}

/// Products known by the tests.
pub fn products() -> Products {
    HashMap::from([(
        "Tumbleweed".to_string(),
        ProductInfo {
            name: "openSUSE Tumbleweed".to_string(),
            modes: HashMap::new(),
        },
    )])
}

/// Converts a buffer to one string per line, trimming trailing spaces.
pub fn buffer_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            let line: String = (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect();
            line.trim_end().to_string()
        })
        .collect()
}

/// Converts a buffer to a single string, trimming trailing spaces and empty trailing lines.
pub fn buffer_text(buffer: &Buffer) -> String {
    let lines = buffer_lines(buffer);
    lines.join("\n").trim_end().to_string()
}

/// Expected monitor rendering (70x20) for [idle_status].
pub const IDLE_SNAPSHOT: &str = "    Host: agama @ 192.168.122.10
   Model: QEMU Standard PC
 Product: openSUSE Tumbleweed
   Stage: Configuring
  Status: Idle

          Ready to start the installation.";

/// Expected monitor rendering (70x20) for [busy_status].
pub const BUSY_SNAPSHOT: &str = "    Host: agama @ 192.168.122.10
   Model: QEMU Standard PC
 Product: openSUSE Tumbleweed
   Stage: Configuring
  Status: Busy

          Step 1 of 3: Configuring the system

             ███████████████████████████

             1/2 Probing devices";

/// Expected monitor rendering (70x20) for [issues_status].
pub const ISSUES_SNAPSHOT: &str = "    Host: agama @ 192.168.122.10
   Model: QEMU Standard PC
 Product: openSUSE Tumbleweed
   Stage: Configuring
  Status: Idle

          Fix invalid settings before starting the installation:

          - Cannot calculate a storage layout
          - No authentication method for root";

/// Expected monitor rendering (70x20) for [question_status].
pub const QUESTION_SNAPSHOT: &str = "    Host: agama @ 192.168.122.10
   Model: QEMU Standard PC
 Product: openSUSE Tumbleweed
   Stage: Configuring
  Status: Waiting for user

          Which device should be used?

        > /dev/sda
          /dev/sdb

          [ Next ]
          [ Cancel ]";
