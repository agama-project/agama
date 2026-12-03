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

//! Idle screens: overview, issues, install and "no product selected".

use agama_lib::monitor::InstallationStatus;
use gettextrs::gettext;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, StatefulWidget, Widget, Wrap},
};

use super::{
    data::ScreenData,
    summary,
    widgets::{Action, Footer, Scroll, ScrollableText},
    workflow::ScreenKind,
};
use crate::monitor::ui::scope_to_string;

/// Actions available on an idle screen.
pub fn actions(kind: ScreenKind, status: &InstallationStatus) -> Vec<Action> {
    let has_issues = !status.issues.is_empty();
    match kind {
        ScreenKind::Overview if has_issues => vec![Action::Issues, Action::Configure, Action::Quit],
        ScreenKind::Overview => vec![Action::Install, Action::Configure, Action::Quit],
        ScreenKind::Issues => vec![Action::Back, Action::Configure, Action::Quit],
        ScreenKind::Install => vec![Action::Confirm, Action::Back],
        ScreenKind::NoProduct => vec![Action::EditJson, Action::Quit],
        ScreenKind::L10n => super::l10n::ACTIONS.to_vec(),
        ScreenKind::Monitor => vec![],
    }
}

/// Items of the configure menu.
pub fn configure_items() -> Vec<Action> {
    vec![Action::Language, Action::EditJson]
}

/// Header of the overview screen.
pub fn overview_header(status: &InstallationStatus, data: &ScreenData) -> String {
    if !status.issues.is_empty() {
        // TRANSLATORS: TUI overview header
        gettext("There are issues preventing installation.")
    } else if data.has_destructive_actions() {
        // TRANSLATORS: TUI overview header
        gettext("Installation can be started with potential data loss.")
    } else {
        // TRANSLATORS: TUI overview header
        gettext("Installation can be started with no expected data loss.")
    }
}

/// Data needed to render an idle screen.
pub struct IdleScreen<'a> {
    pub kind: ScreenKind,
    pub status: &'a InstallationStatus,
    pub data: Option<&'a ScreenData>,
    pub data_error: Option<&'a str>,
    pub product_name: Option<String>,
}

impl IdleScreen<'_> {
    fn header(&self) -> String {
        match self.kind {
            ScreenKind::Overview => match self.data {
                Some(data) => overview_header(self.status, data),
                None if !self.status.issues.is_empty() => {
                    gettext("There are issues preventing installation.")
                }
                None => String::new(),
            },
            ScreenKind::Issues => gettext(
                // TRANSLATORS: TUI issues screen header
                "The following issues must be fixed in order to install the new system.",
            ),
            ScreenKind::Install => gettext(
                // TRANSLATORS: TUI install screen header
                "Confirming starts the installation immediately with the defined settings.",
            ),
            // TRANSLATORS: TUI header when no product is selected
            ScreenKind::NoProduct => gettext("No product is selected yet."),
            // Rendered by their own widgets.
            ScreenKind::Monitor | ScreenKind::L10n => String::new(),
        }
    }

    fn content(&self) -> Vec<Line<'static>> {
        match self.kind {
            ScreenKind::Overview => self.overview_content(),
            ScreenKind::Issues => self.issues_content(),
            ScreenKind::Install => self.install_content(),
            ScreenKind::NoProduct => no_product_content(),
            ScreenKind::Monitor | ScreenKind::L10n => vec![],
        }
    }

    fn missing_data(&self) -> Option<Vec<Line<'static>>> {
        if self.data.is_some() {
            return None;
        }
        let line = match self.data_error {
            Some(error) => Line::from(format!(
                "{} {}",
                // TRANSLATORS: TUI error message, followed by the technical details
                gettext("Could not read the installation settings:"),
                error
            )),
            // TRANSLATORS: TUI message shown while reading data from the server
            None => Line::from(gettext("Loading...")),
        };
        Some(vec![line])
    }

    fn overview_content(&self) -> Vec<Line<'static>> {
        if let Some(lines) = self.missing_data() {
            return lines;
        }
        let data = self.data.unwrap();
        let mut lines = vec![];
        for section in summary::sections(self.status, data) {
            let mut title = vec![Span::styled(
                section.title,
                Style::default().add_modifier(Modifier::BOLD),
            )];
            if section.has_issues {
                title.push(Span::styled(
                    // TRANSLATORS: marker next to an overview section with issues
                    format!(" ({})", gettext("issues")),
                    Style::default().fg(Color::Red),
                ));
            }
            lines.push(Line::from(title));
            lines.push(Line::from(format!("  {}", section.value)));
            if let Some(description) = section.description {
                lines.push(Line::from(Span::styled(
                    format!("  {}", description),
                    Style::default().add_modifier(Modifier::DIM),
                )));
            }
            lines.push(Line::default());
        }
        lines
    }

    fn issues_content(&self) -> Vec<Line<'static>> {
        let mut lines = vec![];
        for issue in &self.status.issues {
            lines.push(Line::from(vec![
                Span::raw("- "),
                Span::raw(issue.issue.description.clone()),
                Span::styled(
                    format!(" ({})", scope_to_string(&issue.scope)),
                    Style::default().add_modifier(Modifier::DIM),
                ),
            ]));
            if let Some(details) = &issue.issue.details {
                for detail in details.lines() {
                    lines.push(Line::from(Span::styled(
                        format!("  {}", detail),
                        Style::default().add_modifier(Modifier::DIM),
                    )));
                }
            }
        }
        lines
    }

    fn install_content(&self) -> Vec<Line<'static>> {
        if let Some(lines) = self.missing_data() {
            return lines;
        }
        let data = self.data.unwrap();
        let mut lines = vec![
            Line::from(Span::styled(
                // TRANSLATORS: title of the list of storage actions in the TUI install screen
                gettext("The following actions will be performed during installation."),
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Line::default(),
        ];
        let actions = data.storage_actions();
        if actions.is_empty() {
            // TRANSLATORS: TUI install screen, there are no storage actions
            lines.push(Line::from(gettext("No storage actions.")));
        }
        for action in actions {
            for text in action.lines() {
                if action.is_destructive() {
                    lines.push(Line::from(Span::styled(
                        format!("! {}", text),
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    )));
                } else {
                    lines.push(Line::from(format!("- {}", text)));
                }
            }
        }
        lines
    }
}

fn no_product_content() -> Vec<Line<'static>> {
    vec![
        Line::from(gettext(
            // TRANSLATORS: TUI explanation when no product is selected
            "A product must be selected before configuring the installation.",
        )),
        Line::default(),
        Line::from(gettext(
            // TRANSLATORS: TUI explanation when no product is selected
            "Edit the JSON configuration to choose one, or load a profile with \"agama config load\".",
        )),
    ]
}

/// Common layout of the full-screen TUI.
pub struct ScreenLayout {
    pub title: Rect,
    pub header: Rect,
    pub content: Rect,
    pub footer: Rect,
}

/// Splits the screen in title, header, content and footer.
pub fn layout(area: Rect, header: &str) -> ScreenLayout {
    let inner = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        ..area
    };
    let header_height = if header.is_empty() {
        0
    } else {
        Paragraph::new(header)
            .wrap(Wrap { trim: true })
            .line_count(inner.width.max(1)) as u16
    };
    let [title, _, header_area, _, content, _, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(header_height),
        Constraint::Length(if header_height > 0 { 1 } else { 0 }),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    ScreenLayout {
        title,
        header: header_area,
        content,
        footer,
    }
}

/// Renders the title bar.
pub fn render_title(product_name: Option<&str>, area: Rect, buf: &mut Buffer) {
    let mut spans = vec![Span::styled(
        "Agama",
        Style::default().add_modifier(Modifier::BOLD),
    )];
    if let Some(name) = product_name {
        spans.push(Span::raw(format!(" - {}", name)));
    }
    Paragraph::new(Line::from(spans)).render(area, buf);
}

impl StatefulWidget for IdleScreen<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Scroll) {
        let header = self.header();
        let layout = layout(area, &header);
        render_title(self.product_name.as_deref(), layout.title, buf);

        Paragraph::new(Span::styled(
            header,
            Style::default().add_modifier(Modifier::BOLD),
        ))
        .wrap(Wrap { trim: true })
        .render(layout.header, buf);

        ScrollableText::new(self.content()).render(layout.content, buf, scroll);
        Footer::new(&actions(self.kind, self.status)).render(layout.footer, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::*;
    use crate::tui::data::{StorageAction, StorageProposal};

    fn data(actions: Vec<StorageAction>) -> ScreenData {
        let mut data = ScreenData::default();
        data.proposal.storage = Some(StorageProposal { actions });
        data
    }

    fn render(screen: IdleScreen, width: u16, height: u16) -> Vec<String> {
        let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
        let mut scroll = Scroll::default();
        screen.render(buf.area, &mut buf, &mut scroll);
        buffer_lines(&buf)
    }

    #[test]
    fn test_overview_actions() {
        assert_eq!(
            actions(ScreenKind::Overview, &idle_status()),
            [Action::Install, Action::Configure, Action::Quit]
        );
        assert_eq!(
            actions(ScreenKind::Overview, &issues_status()),
            [Action::Issues, Action::Configure, Action::Quit]
        );
    }

    #[test]
    fn test_other_actions() {
        assert_eq!(
            actions(ScreenKind::Issues, &issues_status()),
            [Action::Back, Action::Configure, Action::Quit]
        );
        assert_eq!(
            actions(ScreenKind::Install, &idle_status()),
            [Action::Confirm, Action::Back]
        );
        assert_eq!(
            actions(ScreenKind::NoProduct, &idle_status()),
            [Action::EditJson, Action::Quit]
        );
    }

    #[test]
    fn test_overview_headers() {
        let safe = data(vec![StorageAction {
            text: "Create partition".to_string(),
            ..Default::default()
        }]);
        let destructive = data(vec![StorageAction {
            text: "Delete partition".to_string(),
            delete: true,
            ..Default::default()
        }]);
        assert_eq!(
            overview_header(&idle_status(), &safe),
            "Installation can be started with no expected data loss."
        );
        assert_eq!(
            overview_header(&idle_status(), &destructive),
            "Installation can be started with potential data loss."
        );
        assert_eq!(
            overview_header(&issues_status(), &destructive),
            "There are issues preventing installation."
        );
    }

    #[test]
    fn test_render_overview_80x24() {
        let status = idle_status();
        let data = data(vec![]);
        let lines = render(
            IdleScreen {
                kind: ScreenKind::Overview,
                status: &status,
                data: Some(&data),
                data_error: None,
                product_name: Some("openSUSE Tumbleweed".to_string()),
            },
            80,
            24,
        );
        assert_eq!(lines[0], " Agama - openSUSE Tumbleweed");
        assert_eq!(
            lines[2],
            " Installation can be started with no expected data loss."
        );
        assert!(lines[4].starts_with(" System "));
        assert!(lines[5].starts_with("   Name agama "));
        assert_eq!(lines[23], " [I] Install  [C] Configure  [Q] Quit");
        // The summary does not fit, so there is a scrollbar on the right.
        assert!(lines[4..22].iter().all(|l| l.chars().count() == 79));
    }

    #[test]
    fn test_render_overview_large() {
        let status = idle_status();
        let data = data(vec![]);
        let lines = render(
            IdleScreen {
                kind: ScreenKind::Overview,
                status: &status,
                data: Some(&data),
                data_error: None,
                product_name: None,
            },
            120,
            40,
        );
        let text = lines.join("\n");
        for title in [
            "System",
            "Language and region",
            "Authentication",
            "Network",
            "Storage",
            "Software",
        ] {
            assert!(text.contains(title), "missing {title}");
        }
        assert_eq!(lines[39], " [I] Install  [C] Configure  [Q] Quit");
    }

    #[test]
    fn test_render_overview_loading_and_error() {
        let status = idle_status();
        let lines = render(
            IdleScreen {
                kind: ScreenKind::Overview,
                status: &status,
                data: None,
                data_error: None,
                product_name: None,
            },
            80,
            24,
        );
        assert!(lines.iter().any(|l| l.trim() == "Loading..."));

        let lines = render(
            IdleScreen {
                kind: ScreenKind::Overview,
                status: &status,
                data: None,
                data_error: Some("connection refused"),
                product_name: None,
            },
            80,
            24,
        );
        assert!(lines.iter().any(|l| l.contains("connection refused")));
    }

    #[test]
    fn test_render_issues() {
        let status = issues_status();
        let lines = render(
            IdleScreen {
                kind: ScreenKind::Issues,
                status: &status,
                data: None,
                data_error: None,
                product_name: None,
            },
            80,
            24,
        );
        assert_eq!(
            lines[2],
            " The following issues must be fixed in order to install the new system."
        );
        assert_eq!(lines[4], " - Cannot calculate a storage layout (Storage)");
        assert_eq!(lines[5], " - No authentication method for root (Users)");
        assert_eq!(lines[23], " [B] Back  [C] Configure  [Q] Quit");
    }

    #[test]
    fn test_render_install() {
        let status = idle_status();
        let data = data(vec![
            StorageAction {
                text: "Delete partition /dev/sda1".to_string(),
                delete: true,
                ..Default::default()
            },
            StorageAction {
                text: "Create partition /dev/sda1".to_string(),
                ..Default::default()
            },
        ]);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
        IdleScreen {
            kind: ScreenKind::Install,
            status: &status,
            data: Some(&data),
            data_error: None,
            product_name: None,
        }
        .render(buf.area, &mut buf, &mut Scroll::default());
        let lines = buffer_lines(&buf);
        assert_eq!(
            lines[2],
            " Confirming starts the installation immediately with the defined settings."
        );
        assert_eq!(
            lines[4],
            " The following actions will be performed during installation."
        );
        assert_eq!(lines[6], " ! Delete partition /dev/sda1");
        assert_eq!(lines[7], " - Create partition /dev/sda1");
        assert_eq!(buf[(1, 6)].fg, Color::Red);
        assert_eq!(buf[(1, 7)].fg, Color::Reset);
        assert_eq!(lines[23], " [C] Confirm  [B] Back");
    }

    #[test]
    fn test_render_install_multiline_actions() {
        let status = idle_status();
        let data = data(vec![
            StorageAction {
                text: "Delete volume group system".to_string(),
                delete: true,
                ..Default::default()
            },
            StorageAction {
                text:
                    "Delete logical volume /dev/system/root\nDelete logical volume /dev/system/swap"
                        .to_string(),
                delete: true,
                ..Default::default()
            },
            StorageAction {
                text: "Create partition /dev/sda1".to_string(),
                ..Default::default()
            },
        ]);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
        IdleScreen {
            kind: ScreenKind::Install,
            status: &status,
            data: Some(&data),
            data_error: None,
            product_name: None,
        }
        .render(buf.area, &mut buf, &mut Scroll::default());
        let lines = buffer_lines(&buf);
        assert_eq!(lines[6], " ! Delete volume group system");
        assert_eq!(lines[7], " ! Delete logical volume /dev/system/root");
        assert_eq!(lines[8], " ! Delete logical volume /dev/system/swap");
        assert_eq!(lines[9], " - Create partition /dev/sda1");
        assert_eq!(buf[(1, 8)].fg, Color::Red);
    }

    #[test]
    fn test_render_no_product() {
        let mut status = idle_status();
        status.system_info.product_id = None;
        let lines = render(
            IdleScreen {
                kind: ScreenKind::NoProduct,
                status: &status,
                data: None,
                data_error: None,
                product_name: None,
            },
            80,
            24,
        );
        assert_eq!(lines[2], " No product is selected yet.");
        let text = lines
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("load a profile with \"agama config load\""));
        assert_eq!(lines[23], " [E] Edit JSON configuration  [Q] Quit");
    }
}
