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

//! Rendering of the quick setup screen.

use gettextrs::gettext;
use i18n_format::i18n_format;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, StatefulWidget, Widget, Wrap},
};

use super::{header, settings::ExistingContent, Field, QuickSetup, AUTHENTICATION, EXISTING};
use crate::tui::{
    data::ScreenData,
    inputs::{checkbox_line, scroll_to},
    pickers::{dropdown_line, DropdownPopup},
    screens::{layout, render_title},
    widgets::Footer,
};

/// Indentation of the controls under each section title.
const INDENT: &str = "  ";

/// Widget rendering the quick setup screen.
pub struct QuickSetupView<'a> {
    pub data: Option<&'a ScreenData>,
    pub data_error: Option<&'a str>,
    pub product_name: Option<String>,
}

/// Splits a text in lines of at most `width` columns (by words).
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(10);
    let mut lines = vec![];
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate_width = Line::from(format!("{line} {word}")).width();
        if !line.is_empty() && candidate_width > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Lines of the form, each one with the field it belongs to.
struct FormLines {
    lines: Vec<Line<'static>>,
    fields: Vec<Option<Field>>,
    width: usize,
}

impl FormLines {
    fn push(&mut self, line: Line<'static>, field: Option<Field>) {
        self.lines.push(line);
        self.fields.push(field);
    }

    fn title(&mut self, title: String) {
        if !self.lines.is_empty() {
            self.push(Line::default(), None);
        }
        self.push(
            Line::from(Span::styled(
                title,
                Style::default().add_modifier(Modifier::BOLD),
            )),
            None,
        );
    }

    fn indented(&mut self, mut line: Line<'static>, field: Option<Field>) {
        line.spans.insert(0, Span::raw(INDENT));
        self.push(line, field);
    }

    fn note(&mut self, text: &str, field: Option<Field>) {
        for part in wrap(text, self.width.saturating_sub(INDENT.len())) {
            self.indented(
                Line::from(Span::styled(
                    part,
                    Style::default().add_modifier(Modifier::DIM),
                )),
                field,
            );
        }
    }

    fn dropdown(&mut self, label: &str, focused: bool, field: Field) {
        let width = self.width.saturating_sub(INDENT.len()).min(50) as u16;
        self.indented(dropdown_line(label, width, focused), Some(field));
    }
}

impl QuickSetup {
    fn form_lines(&self, data: &ScreenData, width: usize) -> FormLines {
        let mut form = FormLines {
            lines: vec![],
            fields: vec![],
            width,
        };
        let focused = |field: Field| self.focus == field && !self.dropdown.open;
        // TRANSLATORS: placeholder of an empty selector in the TUI quick setup
        let choose = gettext("Choose...");

        // Product.
        // TRANSLATORS: section of the TUI quick setup
        form.title(gettext("Product"));
        let product = self.selected_product(data);
        let label = product.map(|p| p.name.clone()).unwrap_or(choose.clone());
        form.dropdown(&label, self.focus == Field::Product, Field::Product);
        if let Some(product) = product {
            if !product.description.is_empty() {
                form.note(&product.description, Some(Field::Product));
            }
            if !product.modes.is_empty() {
                let labels: Vec<String> = product.modes.iter().map(|m| m.name.clone()).collect();
                form.indented(
                    self.mode.line(&labels, focused(Field::Mode)),
                    Some(Field::Mode),
                );
            }
            for (index, id) in product.licenses.iter().enumerate() {
                let name = data
                    .system
                    .licenses
                    .iter()
                    .find(|l| &l.id == id)
                    .map(|l| l.name.clone())
                    .unwrap_or(id.clone());
                let field = Field::License(index);
                // TRANSLATORS: TUI quick setup, {0} is the license name
                let label = i18n_format!("I accept the {0} (Enter to read it)", &name);
                form.indented(
                    checkbox_line(&label, self.accepted_licenses.contains(id), focused(field)),
                    Some(field),
                );
            }
        }

        // Installation disk.
        // TRANSLATORS: section of the TUI quick setup
        form.title(gettext("Installation disk"));
        if !self.custom_storage.is_empty() {
            let disks: Vec<&str> = self
                .custom_storage
                .iter()
                .map(|d| d.strip_prefix("/dev/").unwrap_or(d))
                .collect();
            // TRANSLATORS: TUI quick setup, {0} is a list of disks (e.g., "sda, sdb")
            let text = i18n_format!("Custom setup on {0} is kept.", disks.join(", "));
            form.note(&text, None);
        } else {
            let disk = self.selected_disk(data);
            let label = disk.map(|d| d.label()).unwrap_or(choose.clone());
            form.dropdown(&label, self.focus == Field::Disk, Field::Disk);
            if let Some(disk) = disk {
                let name = disk.short_name().to_string();
                if disk.is_empty() {
                    // TRANSLATORS: TUI quick setup, {0} is a disk name
                    form.note(
                        &i18n_format!("{0} is empty, all of it is used.", &name),
                        None,
                    );
                } else {
                    let labels = vec![
                        // TRANSLATORS: TUI quick setup, what to do with the disk content
                        gettext("Use the whole disk"),
                        // TRANSLATORS: TUI quick setup, what to do with the disk content
                        gettext("Keep existing data"),
                    ];
                    form.indented(
                        self.existing.line(&labels, focused(Field::Existing)),
                        Some(Field::Existing),
                    );
                    let systems = disk.systems();
                    let text = match self.existing.selected.map(|i| EXISTING[i]) {
                        Some(ExistingContent::Delete) if systems.is_empty() => {
                            // TRANSLATORS: TUI quick setup, {0} is a disk name
                            i18n_format!("Everything on {0} will be deleted.", &name)
                        }
                        Some(ExistingContent::Delete) => i18n_format!(
                            // TRANSLATORS: TUI quick setup, {0} is a disk name and {1} a list
                            // of systems (e.g., "Windows 11")
                            "Everything on {0} will be deleted, including {1}.",
                            &name,
                            systems.join(", ")
                        ),
                        Some(ExistingContent::Resize) => i18n_format!(
                            // TRANSLATORS: TUI quick setup, {0} is a disk name
                            "Partitions on {0} are shrunk as needed to make room; nothing is deleted.",
                            &name
                        ),
                        None => String::new(),
                    };
                    if !text.is_empty() {
                        form.note(&text, Some(Field::Existing));
                    }
                }
            }
        }

        // Authentication.
        // TRANSLATORS: section of the TUI quick setup
        form.title(gettext("Authentication"));
        if self.keeps_accounts {
            // TRANSLATORS: TUI quick setup, accounts set elsewhere (e.g., with hashed passwords)
            form.note(&gettext("The accounts already configured are kept."), None);
        } else {
            let labels = vec![
                // TRANSLATORS: TUI quick setup, authentication option
                gettext("Configure it later"),
                // TRANSLATORS: TUI quick setup, authentication option
                gettext("Administrator user"),
                // TRANSLATORS: TUI quick setup, authentication option
                gettext("Root password"),
            ];
            form.indented(
                self.authentication
                    .line(&labels, focused(Field::Authentication)),
                Some(Field::Authentication),
            );
            let inputs: Vec<(Field, String, &crate::tui::inputs::TextInput, bool)> =
                match self.authentication.selected.map(|i| AUTHENTICATION[i]) {
                    Some(super::Authentication::User) => vec![
                        // TRANSLATORS: TUI quick setup input label
                        (
                            Field::FullName,
                            gettext("Full name"),
                            &self.full_name,
                            false,
                        ),
                        // TRANSLATORS: TUI quick setup input label
                        (Field::UserName, gettext("Username"), &self.user_name, false),
                        // TRANSLATORS: TUI quick setup input label
                        (
                            Field::UserPassword,
                            gettext("Password"),
                            &self.user_password,
                            true,
                        ),
                        (
                            Field::UserPasswordConfirmation,
                            // TRANSLATORS: TUI quick setup input label
                            gettext("Confirm password"),
                            &self.user_password_confirmation,
                            true,
                        ),
                    ],
                    Some(super::Authentication::Root) => vec![
                        (
                            Field::RootPassword,
                            gettext("Password"),
                            &self.root_password,
                            true,
                        ),
                        (
                            Field::RootPasswordConfirmation,
                            gettext("Confirm password"),
                            &self.root_password_confirmation,
                            true,
                        ),
                    ],
                    Some(super::Authentication::Later) => {
                        form.note(
                            // TRANSLATORS: TUI quick setup, "Configure it later" chosen
                            &gettext("The authentication must be set up before installing."),
                            Some(Field::Authentication),
                        );
                        vec![]
                    }
                    None => vec![],
                };
            let label_width = inputs
                .iter()
                .map(|(_, label, _, _)| Line::from(label.as_str()).width())
                .max()
                .unwrap_or(0);
            let input_width = width
                .saturating_sub(INDENT.len() + label_width + 4)
                .clamp(10, 40);
            for (field, label, input, masked) in inputs {
                let pad = label_width - Line::from(label.as_str()).width();
                let mut line = input.line(input_width, masked, focused(field));
                line.spans
                    .insert(0, Span::raw(format!("{label}{} ", " ".repeat(pad))));
                form.indented(line, Some(field));
            }
        }

        // Location.
        // TRANSLATORS: section of the TUI quick setup (the time zone)
        form.title(gettext("Location"));
        let label = self
            .timezone
            .as_ref()
            .map(|id| {
                data.system
                    .l10n
                    .timezones
                    .iter()
                    .find(|t| &t.id == id)
                    .map(|t| t.label())
                    .unwrap_or(id.clone())
            })
            .unwrap_or(choose);
        form.dropdown(&label, self.focus == Field::Timezone, Field::Timezone);

        form
    }

    /// Lines telling what must be fixed to continue.
    fn problem_lines(&self, width: usize) -> Vec<Line<'static>> {
        self.problems
            .iter()
            .flat_map(|problem| wrap(problem, width))
            .map(|part| Line::from(Span::styled(part, Style::default().fg(Color::Red))))
            .collect()
    }

    /// Renders the form in the given area, scrolled to the focused field.
    fn render_form(&mut self, data: &ScreenData, area: Rect, buf: &mut Buffer) {
        let fields = self.fields(data);
        if !fields.contains(&self.focus) {
            self.focus = super::move_focus(&fields, self.focus, true);
        }
        let form = self.form_lines(data, area.width as usize);
        let rows: Vec<usize> = form
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| **f == Some(self.focus))
            .map(|(i, _)| i)
            .collect();
        let height = area.height as usize;
        if let (Some(top), Some(bottom)) = (rows.first(), rows.last()) {
            self.offset = scroll_to(self.offset, *top, *bottom, height);
        }
        self.offset = self.offset.min(form.lines.len().saturating_sub(height));
        Paragraph::new(form.lines)
            .scroll((self.offset as u16, 0))
            .render(area, buf);
    }
}

impl StatefulWidget for QuickSetupView<'_> {
    type State = Option<QuickSetup>;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Option<QuickSetup>) {
        let reopened = state.as_ref().is_some_and(|s| s.reopened);
        let header = header(reopened);
        let screen = layout(area, &header);
        render_title(self.product_name.as_deref(), screen.title, buf);
        Paragraph::new(Span::styled(
            header,
            Style::default().add_modifier(Modifier::BOLD),
        ))
        .wrap(Wrap { trim: true })
        .render(screen.header, buf);

        let (Some(data), Some(state)) = (self.data, state.as_mut()) else {
            let text = match self.data_error {
                Some(error) => format!(
                    "{} {}",
                    gettext("Could not read the installation settings:"),
                    error
                ),
                None => gettext("Loading..."),
            };
            Paragraph::new(text).render(screen.content, buf);
            return;
        };

        // The problems stay in view, below the form.
        let problems = state.problem_lines(screen.content.width as usize);
        let problems_height = if problems.is_empty() {
            0
        } else {
            problems.len() as u16 + 1
        };
        let [form_area, problems_area] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(problems_height)])
                .areas(screen.content);
        state.render_form(data, form_area, buf);
        Paragraph::new(problems).render(
            Rect {
                y: problems_area.y + 1,
                height: problems_area.height.saturating_sub(1),
                ..problems_area
            },
            buf,
        );
        Footer::new(&state.actions()).render(screen.footer, buf);

        if state.dropdown.open {
            let items = state.dropdown_items(state.focus, data);
            let title = match state.focus {
                Field::Product => gettext("Product"),
                Field::Disk => gettext("Installation disk"),
                _ => gettext("Location"),
            };
            DropdownPopup::new(&title, &items).render(area, buf, &mut state.dropdown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap() {
        assert_eq!(
            wrap(
                "Everything on sda will be deleted, including Windows 11.",
                20
            ),
            [
                "Everything on sda",
                "will be deleted,",
                "including Windows",
                "11."
            ]
        );
        assert_eq!(wrap("short", 20), ["short"]);
    }
}
