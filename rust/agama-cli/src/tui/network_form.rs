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

//! Forms of the network screen: editing a connection and connecting to a Wi-Fi network.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use i18n_format::i18n_format;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use serde_json::Value;

use super::{
    inputs::{move_focus, scroll_to, RadioGroup, TextInput},
    network::method_label,
    network_config::{
        connection_values, validate, validate_wifi, ConnectionValues, IpValues, WifiSecurity,
        IP_MODES, WIFI_SECURITIES,
    },
    widgets::{action_for_key, Action},
};

/// Indentation of the inputs under each section title.
const INDENT: &str = "  ";
/// Maximum width of the text inputs.
const MAX_INPUT_WIDTH: usize = 40;

/// What the user did in a form.
#[derive(Clone, Debug, PartialEq)]
pub enum FormOutcome {
    None,
    /// The values are valid and must be sent.
    Accept,
    Cancel,
}

/// Fields of the connection form, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionField {
    Mode4,
    Addresses4,
    Gateway4,
    Mode6,
    Addresses6,
    Gateway6,
    Nameservers,
    SearchDomains,
}

/// Inputs of one IP version.
#[derive(Clone, Debug)]
struct IpInputs {
    mode: RadioGroup,
    /// Method in use when the form does not offer it (e.g., "linkLocal").
    other_method: Option<String>,
    addresses: TextInput,
    gateway: TextInput,
}

impl IpInputs {
    fn new(values: &IpValues, method: Option<&str>) -> Self {
        Self {
            mode: RadioGroup::new(
                values
                    .mode
                    .and_then(|m| IP_MODES.iter().position(|o| *o == m)),
            ),
            other_method: if values.mode.is_none() {
                method.map(String::from)
            } else {
                None
            },
            addresses: TextInput::new(&values.addresses),
            gateway: TextInput::new(&values.gateway),
        }
    }

    fn values(&self) -> IpValues {
        IpValues {
            mode: self.mode.selected.map(|i| IP_MODES[i]),
            addresses: self.addresses.value.clone(),
            gateway: self.gateway.value.clone(),
        }
    }

    fn has_manual_settings(&self) -> bool {
        self.mode
            .selected
            .is_some_and(|i| IP_MODES[i].has_manual_settings())
    }
}

/// Form to edit the IP settings of a connection.
#[derive(Clone, Debug)]
pub struct ConnectionForm {
    /// Identifier of the connection.
    pub id: String,
    ipv4: IpInputs,
    ipv6: IpInputs,
    nameservers: TextInput,
    search_domains: TextInput,
    focus: ConnectionField,
    offset: usize,
    /// Problems found when trying to accept.
    pub problems: Vec<String>,
}

impl ConnectionForm {
    /// Creates the form for a connection definition (from `/extended_config`).
    pub fn new(id: &str, definition: &Value) -> Self {
        let values = connection_values(definition);
        let method = |key: &str| definition.get(key).and_then(Value::as_str);
        Self {
            id: id.to_string(),
            ipv4: IpInputs::new(&values.ipv4, method("method4")),
            ipv6: IpInputs::new(&values.ipv6, method("method6")),
            nameservers: TextInput::new(&values.nameservers),
            search_domains: TextInput::new(&values.search_domains),
            focus: ConnectionField::Mode4,
            offset: 0,
            problems: vec![],
        }
    }

    /// Current values.
    pub fn values(&self) -> ConnectionValues {
        ConnectionValues {
            ipv4: self.ipv4.values(),
            ipv6: self.ipv6.values(),
            nameservers: self.nameservers.value.clone(),
            search_domains: self.search_domains.value.clone(),
        }
    }

    #[cfg(test)]
    pub fn focus(&self) -> ConnectionField {
        self.focus
    }

    /// Visible fields, in display order.
    pub fn fields(&self) -> Vec<ConnectionField> {
        use ConnectionField::*;
        let mut fields = vec![Mode4];
        if self.ipv4.has_manual_settings() {
            fields.extend([Addresses4, Gateway4]);
        }
        fields.push(Mode6);
        if self.ipv6.has_manual_settings() {
            fields.extend([Addresses6, Gateway6]);
        }
        fields.extend([Nameservers, SearchDomains]);
        fields
    }

    fn text_input(&mut self, field: ConnectionField) -> Option<&mut TextInput> {
        use ConnectionField::*;
        match field {
            Addresses4 => Some(&mut self.ipv4.addresses),
            Gateway4 => Some(&mut self.ipv4.gateway),
            Addresses6 => Some(&mut self.ipv6.addresses),
            Gateway6 => Some(&mut self.ipv6.gateway),
            Nameservers => Some(&mut self.nameservers),
            SearchDomains => Some(&mut self.search_domains),
            Mode4 | Mode6 => None,
        }
    }

    /// Footer actions.
    pub fn actions(&self) -> Vec<Action> {
        vec![Action::Accept, Action::Cancel]
    }

    pub fn handle_key(&mut self, key: &KeyEvent) -> FormOutcome {
        if key.kind != KeyEventKind::Press {
            return FormOutcome::None;
        }
        let fields = self.fields();
        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                self.focus = move_focus(&fields, self.focus, true);
                return FormOutcome::None;
            }
            KeyCode::BackTab | KeyCode::Up => {
                self.focus = move_focus(&fields, self.focus, false);
                return FormOutcome::None;
            }
            _ => {}
        }
        let handled = match self.focus {
            ConnectionField::Mode4 => self.ipv4.mode.handle_key(key, IP_MODES.len()),
            ConnectionField::Mode6 => self.ipv6.mode.handle_key(key, IP_MODES.len()),
            field => self.text_input(field).is_some_and(|i| i.handle_key(key)),
        };
        if handled {
            return FormOutcome::None;
        }
        match action_for_key(key, &self.actions()) {
            Some(Action::Accept) => {
                self.problems = validate(&self.values());
                if self.problems.is_empty() {
                    FormOutcome::Accept
                } else {
                    FormOutcome::None
                }
            }
            Some(Action::Cancel) => FormOutcome::Cancel,
            _ => FormOutcome::None,
        }
    }

    /// Header of the screen while the form is displayed.
    pub fn header(&self) -> String {
        // TRANSLATORS: header of the TUI connection form, {0} is the connection name
        i18n_format!("IP settings of the connection {0}.", &self.id)
    }

    fn lines(&self, width: usize) -> (Vec<Line<'static>>, Vec<Option<ConnectionField>>) {
        let mut form = FormLines::new(width);
        // TRANSLATORS: TUI connection form, label of the addresses input
        let addresses_label = gettext("Addresses");
        // TRANSLATORS: TUI connection form, label of the gateway input
        let gateway_label = gettext("Gateway");
        // TRANSLATORS: TUI connection form, label of the DNS servers input
        let servers_label = gettext("DNS servers");
        // TRANSLATORS: TUI connection form, label of the DNS search domains input
        let search_label = gettext("Search domains");
        let label_width = [
            &addresses_label,
            &gateway_label,
            &servers_label,
            &search_label,
        ]
        .iter()
        .map(|l| Line::from(l.as_str()).width())
        .max()
        .unwrap_or(0);
        let mode_labels: Vec<String> = IP_MODES.iter().map(|m| m.label()).collect();

        let sections = [
            (
                gettext("IPv4"),
                &self.ipv4,
                ConnectionField::Mode4,
                ConnectionField::Addresses4,
                ConnectionField::Gateway4,
            ),
            (
                gettext("IPv6"),
                &self.ipv6,
                ConnectionField::Mode6,
                ConnectionField::Addresses6,
                ConnectionField::Gateway6,
            ),
        ];
        for (title, inputs, mode_field, addresses_field, gateway_field) in sections {
            form.title(title);
            form.indented(
                inputs.mode.line(&mode_labels, self.focus == mode_field),
                Some(mode_field),
            );
            if let (None, Some(method)) = (inputs.mode.selected, &inputs.other_method) {
                form.note(
                    &i18n_format!(
                        // TRANSLATORS: TUI connection form, {0} is an IP method (e.g.,
                        // "Link-local")
                        "It uses {0}, which is kept unless another mode is chosen.",
                        method_label(Some(method), false)
                    ),
                    Some(mode_field),
                );
            }
            if inputs.has_manual_settings() {
                form.input(
                    &addresses_label,
                    label_width,
                    &inputs.addresses,
                    self.focus == addresses_field,
                    addresses_field,
                );
                form.input(
                    &gateway_label,
                    label_width,
                    &inputs.gateway,
                    self.focus == gateway_field,
                    gateway_field,
                );
            }
        }
        // TRANSLATORS: section of the TUI connection form (name servers)
        form.title(gettext("DNS"));
        form.input(
            &servers_label,
            label_width,
            &self.nameservers,
            self.focus == ConnectionField::Nameservers,
            ConnectionField::Nameservers,
        );
        form.input(
            &search_label,
            label_width,
            &self.search_domains,
            self.focus == ConnectionField::SearchDomains,
            ConnectionField::SearchDomains,
        );
        form.push(Line::default(), None);
        form.note(
            &gettext(
                // TRANSLATORS: hint in the TUI connection form
                "Separate several values with commas. Addresses without a prefix (e.g., /24) \
                 get the usual one.",
            ),
            None,
        );
        (form.lines, form.fields)
    }

    /// Renders the form and its problems.
    pub fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let fields = self.fields();
        if !fields.contains(&self.focus) {
            self.focus = move_focus(&fields, self.focus, true);
        }
        let (lines, line_fields) = self.lines(area.width as usize);
        let form_area = render_problems(&self.problems, area, buf);
        let rows: Vec<usize> = line_fields
            .iter()
            .enumerate()
            .filter(|(_, f)| **f == Some(self.focus))
            .map(|(i, _)| i)
            .collect();
        let height = form_area.height as usize;
        if let (Some(top), Some(bottom)) = (rows.first(), rows.last()) {
            self.offset = scroll_to(self.offset, *top, *bottom, height);
        }
        self.offset = self.offset.min(lines.len().saturating_sub(height));
        Paragraph::new(lines)
            .scroll((self.offset as u16, 0))
            .render(form_area, buf);
    }
}

/// Fields of the Wi-Fi form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiField {
    Security,
    Password,
}

/// Form to connect to a Wi-Fi network.
#[derive(Clone, Debug)]
pub struct WifiForm {
    pub ssid: String,
    security: RadioGroup,
    password: TextInput,
    focus: WifiField,
    /// Problems found when trying to connect.
    pub problems: Vec<String>,
}

impl WifiForm {
    /// * `protected`: whether the network offers WPA or WPA2.
    pub fn new(ssid: &str, protected: bool) -> Self {
        let preset = WifiSecurity::preset(protected);
        Self {
            ssid: ssid.to_string(),
            security: RadioGroup::new(WIFI_SECURITIES.iter().position(|s| *s == preset)),
            password: TextInput::default(),
            focus: if protected {
                WifiField::Password
            } else {
                WifiField::Security
            },
            problems: vec![],
        }
    }

    pub fn security(&self) -> WifiSecurity {
        self.security
            .selected
            .map(|i| WIFI_SECURITIES[i])
            .unwrap_or(WifiSecurity::None)
    }

    pub fn password(&self) -> &str {
        &self.password.value
    }

    #[cfg(test)]
    pub fn focus(&self) -> WifiField {
        self.focus
    }

    fn fields(&self) -> Vec<WifiField> {
        if self.security() == WifiSecurity::WpaPersonal {
            vec![WifiField::Security, WifiField::Password]
        } else {
            vec![WifiField::Security]
        }
    }

    /// Footer actions.
    pub fn actions(&self) -> Vec<Action> {
        vec![Action::Connect, Action::Cancel]
    }

    pub fn handle_key(&mut self, key: &KeyEvent) -> FormOutcome {
        if key.kind != KeyEventKind::Press {
            return FormOutcome::None;
        }
        let fields = self.fields();
        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                self.focus = move_focus(&fields, self.focus, true);
                return FormOutcome::None;
            }
            KeyCode::BackTab | KeyCode::Up => {
                self.focus = move_focus(&fields, self.focus, false);
                return FormOutcome::None;
            }
            _ => {}
        }
        let handled = match self.focus {
            WifiField::Security => self.security.handle_key(key, WIFI_SECURITIES.len()),
            WifiField::Password => self.password.handle_key(key),
        };
        if handled {
            if !self.fields().contains(&self.focus) {
                self.focus = WifiField::Security;
            }
            return FormOutcome::None;
        }
        match action_for_key(key, &self.actions()) {
            Some(Action::Connect) => {
                self.problems = validate_wifi(self.security(), self.password());
                if self.problems.is_empty() {
                    FormOutcome::Accept
                } else {
                    FormOutcome::None
                }
            }
            Some(Action::Cancel) => FormOutcome::Cancel,
            _ => FormOutcome::None,
        }
    }

    /// Header of the screen while the form is displayed.
    pub fn header(&self) -> String {
        // TRANSLATORS: header of the TUI Wi-Fi form, {0} is the network name
        i18n_format!("Connect to the Wi-Fi network {0}.", &self.ssid)
    }

    pub fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let mut form: FormLines<WifiField> = FormLines::new(area.width as usize);
        // TRANSLATORS: TUI Wi-Fi form, label of the security options
        let security_label = gettext("Security");
        // TRANSLATORS: TUI Wi-Fi form, label of the password input
        let password_label = gettext("Password");
        let label_width = [&security_label, &password_label]
            .iter()
            .map(|l| Line::from(l.as_str()).width())
            .max()
            .unwrap_or(0);
        let labels: Vec<String> = WIFI_SECURITIES.iter().map(|s| s.label()).collect();
        let mut line = self
            .security
            .line(&labels, self.focus == WifiField::Security);
        line.spans.insert(
            0,
            Span::raw(format!("{} ", pad(&security_label, label_width))),
        );
        form.push(line, None);
        if self.security() == WifiSecurity::WpaPersonal {
            let width = input_width(form.width, label_width);
            let mut line = self
                .password
                .line(width, true, self.focus == WifiField::Password);
            line.spans.insert(
                0,
                Span::raw(format!("{} ", pad(&password_label, label_width))),
            );
            form.push(line, None);
        } else {
            form.push(Line::default(), None);
            form.warning(
                // TRANSLATORS: TUI Wi-Fi form, warning for a network without encryption
                &gettext("Not protected network"),
                // TRANSLATORS: TUI Wi-Fi form, warning for a network without encryption
                &gettext(
                    "You will connect to a public network without encryption. Your data may \
                     not be secure.",
                ),
            );
        }
        let form_area = render_problems(&self.problems, area, buf);
        Paragraph::new(form.lines).render(form_area, buf);
    }
}

fn pad(text: &str, width: usize) -> String {
    let len = Line::from(text).width();
    format!("{}{}", text, " ".repeat(width.saturating_sub(len)))
}

fn input_width(width: usize, label_width: usize) -> usize {
    width
        .saturating_sub(INDENT.len() + label_width + 3)
        .clamp(10, MAX_INPUT_WIDTH)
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

/// Renders the problems at the bottom of the area; returns the area left for the form.
fn render_problems(problems: &[String], area: Rect, buf: &mut Buffer) -> Rect {
    let lines: Vec<Line> = problems
        .iter()
        .flat_map(|problem| wrap(problem, area.width as usize))
        .map(|part| Line::from(Span::styled(part, Style::default().fg(Color::Red))))
        .collect();
    let height = if lines.is_empty() {
        0
    } else {
        lines.len() as u16 + 1
    };
    let [form_area, _, problems_area] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height.min(1)),
        Constraint::Length(height.saturating_sub(1)),
    ])
    .areas(area);
    Paragraph::new(lines).render(problems_area, buf);
    form_area
}

/// Lines of a form, each one with the field it belongs to (to scroll to the focused one).
struct FormLines<F> {
    lines: Vec<Line<'static>>,
    fields: Vec<Option<F>>,
    width: usize,
}

impl<F> FormLines<F> {
    fn new(width: usize) -> Self {
        Self {
            lines: vec![],
            fields: vec![],
            width,
        }
    }

    fn push(&mut self, line: Line<'static>, field: Option<F>) {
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

    fn indented(&mut self, mut line: Line<'static>, field: Option<F>) {
        line.spans.insert(0, Span::raw(INDENT));
        self.push(line, field);
    }

    fn note(&mut self, text: &str, field: Option<F>)
    where
        F: Copy,
    {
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

    fn warning(&mut self, title: &str, text: &str) {
        self.push(
            Line::from(Span::styled(
                title.to_string(),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )),
            None,
        );
        for part in wrap(text, self.width) {
            self.push(Line::from(part), None);
        }
    }

    fn input(
        &mut self,
        label: &str,
        label_width: usize,
        input: &TextInput,
        focused: bool,
        field: F,
    ) {
        let mut line = input.line(input_width(self.width, label_width), false, focused);
        line.spans
            .insert(0, Span::raw(format!("{} ", pad(label, label_width))));
        self.indented(line, Some(field));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::buffer_lines;
    use crate::tui::network_config::IpMode;
    use crossterm::event::KeyModifiers;
    use serde_json::json;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn type_text(form: &mut ConnectionForm, text: &str) {
        for c in text.chars() {
            form.handle_key(&key(KeyCode::Char(c)));
        }
    }

    fn dhcp() -> Value {
        json!({ "id": "eth0", "method4": "auto", "method6": "auto" })
    }

    fn render_connection(form: &mut ConnectionForm, height: u16) -> Vec<String> {
        let area = Rect::new(0, 0, 76, height);
        let mut buf = Buffer::empty(area);
        form.render(area, &mut buf);
        buffer_lines(&buf)
    }

    fn render_wifi(form: &mut WifiForm) -> Vec<String> {
        let area = Rect::new(0, 0, 76, 12);
        let mut buf = Buffer::empty(area);
        form.render(area, &mut buf);
        buffer_lines(&buf)
    }

    #[test]
    fn test_connection_form_with_dhcp() {
        let mut form = ConnectionForm::new("eth0", &dhcp());
        let text = render_connection(&mut form, 20).join("\n");
        assert!(text.contains("(*) Automatic  ( ) Automatic + manual  ( ) Manual  ( ) Disabled"));
        assert!(!text.contains("Addresses      ["));
        assert!(text.contains("DNS servers    ["));
        assert!(text.contains("Search domains ["));
        assert_eq!(
            form.fields(),
            [
                ConnectionField::Mode4,
                ConnectionField::Mode6,
                ConnectionField::Nameservers,
                ConnectionField::SearchDomains
            ]
        );
        assert_eq!(form.header(), "IP settings of the connection eth0.");
        assert_eq!(form.values(), connection_values(&dhcp()));
    }

    #[test]
    fn test_connection_form_static_address() {
        let mut form = ConnectionForm::new("eth0", &dhcp());
        // Manual: two steps to the right.
        form.handle_key(&key(KeyCode::Right));
        form.handle_key(&key(KeyCode::Right));
        form.handle_key(&key(KeyCode::Tab));
        assert_eq!(form.focus(), ConnectionField::Addresses4);
        type_text(&mut form, "192.168.1.10/24");
        form.handle_key(&key(KeyCode::Tab));
        type_text(&mut form, "192.168.1.1");
        let text = render_connection(&mut form, 20).join("\n");
        assert!(text.contains("( ) Automatic + manual  (*) Manual"));
        assert!(text.contains("Addresses      [192.168.1.10/24"));
        assert!(text.contains("Gateway        [192.168.1.1"));
        assert_eq!(form.handle_key(&key(KeyCode::Enter)), FormOutcome::Accept);
        let values = form.values();
        assert_eq!(values.ipv4.mode, Some(IpMode::Manual));
        assert_eq!(values.ipv4.addresses, "192.168.1.10/24");
        assert_eq!(values.ipv4.gateway, "192.168.1.1");
    }

    #[test]
    fn test_connection_form_problems() {
        let mut form = ConnectionForm::new("eth0", &dhcp());
        form.handle_key(&key(KeyCode::Right));
        form.handle_key(&key(KeyCode::Right));
        form.handle_key(&key(KeyCode::Tab));
        type_text(&mut form, "192.168.1.300");
        assert_eq!(form.handle_key(&key(KeyCode::Enter)), FormOutcome::None);
        assert_eq!(form.problems, ["Invalid IPv4 address: 192.168.1.300"]);
        let lines = render_connection(&mut form, 20);
        assert!(lines[19].contains("Invalid IPv4 address: 192.168.1.300"));
    }

    #[test]
    fn test_connection_form_letters_are_typed_and_esc_cancels() {
        let mut form = ConnectionForm::new("eth0", &dhcp());
        form.handle_key(&key(KeyCode::Tab));
        form.handle_key(&key(KeyCode::Tab));
        assert_eq!(form.focus(), ConnectionField::Nameservers);
        type_text(&mut form, "bq");
        assert_eq!(form.values().nameservers, "bq");
        assert_eq!(form.handle_key(&key(KeyCode::Esc)), FormOutcome::Cancel);
    }

    #[test]
    fn test_connection_form_scrolls_to_the_focus() {
        let definition = json!({ "id": "lan", "method4": "manual", "method6": "manual",
                                 "addresses": ["10.0.0.5/24", "fd00::5/64"] });
        let mut form = ConnectionForm::new("lan", &definition);
        for _ in 0..7 {
            form.handle_key(&key(KeyCode::Down));
        }
        assert_eq!(form.focus(), ConnectionField::SearchDomains);
        let text = render_connection(&mut form, 6).join("\n");
        assert!(text.contains("Search domains"));
        assert!(!text.contains("IPv4"));
    }

    #[test]
    fn test_connection_form_with_a_method_it_does_not_offer() {
        let definition = json!({ "id": "x", "method6": "linkLocal" });
        let mut form = ConnectionForm::new("x", &definition);
        let text = render_connection(&mut form, 20).join("\n");
        assert!(text.contains("It uses Link-local, which is kept unless another mode is chosen."));
        assert_eq!(form.values().ipv6.mode, None);
    }

    #[test]
    fn test_wifi_form_protected() {
        let mut form = WifiForm::new("HomeNet", true);
        assert_eq!(form.focus(), WifiField::Password);
        assert_eq!(form.header(), "Connect to the Wi-Fi network HomeNet.");
        assert_eq!(form.handle_key(&key(KeyCode::Enter)), FormOutcome::None);
        assert_eq!(form.problems, ["Enter the password of the network."]);
        for c in "s3cret".chars() {
            form.handle_key(&key(KeyCode::Char(c)));
        }
        let lines = render_wifi(&mut form);
        assert!(lines[0].contains("Security ( ) None  (*) WPA & WPA2 Personal"));
        assert!(lines[1].contains("Password [******"));
        assert!(!lines.join("\n").contains("s3cret"));
        assert_eq!(form.handle_key(&key(KeyCode::Enter)), FormOutcome::Accept);
        assert_eq!(form.security(), WifiSecurity::WpaPersonal);
        assert_eq!(form.password(), "s3cret");
    }

    #[test]
    fn test_wifi_form_without_protection() {
        let mut form = WifiForm::new("Guest", false);
        assert_eq!(form.focus(), WifiField::Security);
        let text = render_wifi(&mut form).join("\n");
        assert!(text.contains("(*) None"));
        assert!(text.contains("Not protected network"));
        assert!(text.contains("be secure."));
        assert!(!text.contains("Password"));
        assert_eq!(form.handle_key(&key(KeyCode::Enter)), FormOutcome::Accept);
        // Choosing WPA shows the password input.
        form.handle_key(&key(KeyCode::Right));
        form.handle_key(&key(KeyCode::Tab));
        assert_eq!(form.focus(), WifiField::Password);
        assert_eq!(form.handle_key(&key(KeyCode::Esc)), FormOutcome::Cancel);
    }
}
