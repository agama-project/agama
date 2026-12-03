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

//! Widgets shared by the TUI screens.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState, StatefulWidget, Widget, Wrap,
    },
};

/// Actions the user can trigger from the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Issues,
    Configure,
    Quit,
    Back,
    Confirm,
    EditJson,
    QuickSetup,
    Language,
    /// Opens the network screen (configure menu).
    Network,
    /// Opens the network screen (footers).
    ConfigureNetwork,
    Continue,
    EditAgain,
    Discard,
    Dismiss,
    /// Opens the form to edit the selected network connection.
    EditConnection,
    /// Opens the form to connect to the selected Wi-Fi network (or connects from the form).
    Connect,
    /// Moves between the connections and the Wi-Fi networks.
    SwitchList,
    /// Accepts the values of a form.
    Accept,
    /// Closes a form without sending anything.
    Cancel,
}

impl Action {
    /// Label displayed in the footer.
    pub fn label(&self) -> String {
        match self {
            // TRANSLATORS: TUI action, starts the installation process
            Action::Install => gettext("Install"),
            // TRANSLATORS: TUI action, shows the list of issues
            Action::Issues => gettext("Issues"),
            // TRANSLATORS: TUI action, opens the configuration menu
            Action::Configure => gettext("Configure"),
            // TRANSLATORS: TUI action, exits the program
            Action::Quit => gettext("Quit"),
            // TRANSLATORS: TUI action, goes back to the previous screen
            Action::Back => gettext("Back"),
            // TRANSLATORS: TUI action, confirms starting the installation
            Action::Confirm => gettext("Confirm"),
            // TRANSLATORS: TUI action, opens the configuration in a text editor
            Action::EditJson => gettext("Edit JSON configuration"),
            // TRANSLATORS: TUI action, opens the quick setup screen
            Action::QuickSetup => gettext("Quick setup"),
            // TRANSLATORS: TUI action, opens the language and keyboard screen
            Action::Language => gettext("Language and keyboard"),
            // TRANSLATORS: TUI configure menu entry, opens the network screen
            Action::Network => gettext("Network"),
            // TRANSLATORS: TUI action, opens the network screen
            Action::ConfigureNetwork => gettext("Configure network"),
            // TRANSLATORS: TUI action, applies the language and keyboard and goes on
            Action::Continue => gettext("Continue"),
            // TRANSLATORS: TUI action, opens again the editor with the invalid configuration
            Action::EditAgain => gettext("Edit again"),
            // TRANSLATORS: TUI action, throws away the edited configuration
            Action::Discard => gettext("Discard"),
            // TRANSLATORS: TUI action, closes a message
            Action::Dismiss => gettext("Close"),
            // TRANSLATORS: TUI action, edits the selected network connection
            Action::EditConnection => gettext("Edit"),
            // TRANSLATORS: TUI action, connects to the selected Wi-Fi network
            Action::Connect => gettext("Connect"),
            // TRANSLATORS: TUI action, moves between the network connections and the Wi-Fi
            // networks
            Action::SwitchList => gettext("Switch"),
            // TRANSLATORS: TUI action, sends the values of a form
            Action::Accept => gettext("Accept"),
            // TRANSLATORS: TUI action, closes a form without changing anything
            Action::Cancel => gettext("Cancel"),
        }
    }

    /// Key that triggers the action.
    pub fn key(&self) -> KeyCode {
        match self {
            Action::Install => KeyCode::Char('i'),
            Action::Issues => KeyCode::Char('i'),
            Action::Configure => KeyCode::Char('c'),
            Action::Quit => KeyCode::Char('q'),
            Action::Back => KeyCode::Char('b'),
            Action::Confirm => KeyCode::Char('c'),
            Action::EditJson => KeyCode::Char('e'),
            Action::QuickSetup => KeyCode::Char('s'),
            Action::Language => KeyCode::Char('l'),
            Action::Network | Action::ConfigureNetwork => KeyCode::Char('n'),
            Action::Continue => KeyCode::Char('c'),
            Action::EditAgain => KeyCode::Char('e'),
            Action::Discard => KeyCode::Char('d'),
            Action::Dismiss => KeyCode::Enter,
            Action::EditConnection | Action::Connect | Action::Accept => KeyCode::Enter,
            Action::SwitchList => KeyCode::Tab,
            Action::Cancel => KeyCode::Esc,
        }
    }

    /// Label of the key that triggers the action.
    pub fn key_label(&self) -> String {
        match self.key() {
            KeyCode::Char(c) => c.to_ascii_uppercase().to_string(),
            // TRANSLATORS: name of the Enter key, shown in the TUI footer
            KeyCode::Enter => gettext("Enter"),
            // TRANSLATORS: name of the Tab key, shown in the TUI footer
            KeyCode::Tab => gettext("Tab"),
            // TRANSLATORS: name of the Escape key, shown in the TUI footer
            KeyCode::Esc => gettext("Esc"),
            _ => String::new(),
        }
    }
}

/// Finds the action triggered by a key among the available ones.
///
/// Letters are case-insensitive. `Esc` triggers [Action::Back], [Action::Discard] or
/// [Action::Dismiss] or [Action::Cancel] when available.
pub fn action_for_key(key: &KeyEvent, available: &[Action]) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    if key.code == KeyCode::Esc {
        return [
            Action::Back,
            Action::Discard,
            Action::Dismiss,
            Action::Cancel,
        ]
        .into_iter()
        .find(|a| available.contains(a));
    }

    let code = match key.code {
        KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
        other => other,
    };
    available.iter().copied().find(|a| a.key() == code)
}

/// Footer listing the available actions and their shortcuts.
pub struct Footer<'a> {
    actions: &'a [Action],
}

impl<'a> Footer<'a> {
    pub fn new(actions: &'a [Action]) -> Self {
        Self { actions }
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut spans = vec![];
        for action in self.actions {
            if !spans.is_empty() {
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(
                format!("[{}]", action.key_label()),
                Style::default().add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(format!(" {}", action.label())));
        }
        Paragraph::new(Line::from(spans))
            .wrap(Wrap { trim: true })
            .render(area, buf);
    }
}

/// Scroll position of a scrollable area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub offset: u16,
}

impl Scroll {
    /// Handles the scrolling keys. Returns whether the key was handled.
    ///
    /// The offset is clamped when rendering, as only then the size of the content is known.
    pub fn handle_key(&mut self, key: &KeyEvent, page: u16) -> bool {
        if key.kind != KeyEventKind::Press {
            return false;
        }
        let page = page.max(1);
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.offset = self.offset.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => self.offset = self.offset.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char(' ') => {
                self.offset = self.offset.saturating_add(page)
            }
            KeyCode::PageUp => self.offset = self.offset.saturating_sub(page),
            KeyCode::Home => self.offset = 0,
            KeyCode::End => self.offset = u16::MAX,
            _ => return false,
        }
        true
    }
}

/// Read-only text that can be scrolled when it does not fit.
pub struct ScrollableText<'a> {
    text: Text<'a>,
}

impl<'a> ScrollableText<'a> {
    pub fn new(lines: Vec<Line<'a>>) -> Self {
        Self {
            text: Text::from(lines),
        }
    }
}

impl StatefulWidget for ScrollableText<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        if area.width < 2 || area.height == 0 {
            return;
        }
        let text_area = Rect {
            width: area.width - 1,
            ..area
        };
        let paragraph = Paragraph::new(self.text).wrap(Wrap { trim: false });
        let content_height = paragraph.line_count(text_area.width) as u16;
        let max_offset = content_height.saturating_sub(area.height);
        state.offset = state.offset.min(max_offset);

        paragraph.scroll((state.offset, 0)).render(text_area, buf);

        if max_offset > 0 {
            let mut scrollbar = ScrollbarState::new(max_offset as usize + 1)
                .position(state.offset as usize)
                .viewport_content_length(area.height as usize);
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .render(area, buf, &mut scrollbar);
        }
    }
}

/// Returns a centered area of the given size (limited to the available space).
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let [area] = Layout::horizontal([Constraint::Length(width.min(area.width))])
        .flex(Flex::Center)
        .areas(area);
    let [area] = Layout::vertical([Constraint::Length(height.min(area.height))])
        .flex(Flex::Center)
        .areas(area);
    area
}

/// Popup with a title, a message and a list of actions.
pub struct Dialog<'a> {
    title: &'a str,
    message: &'a str,
    actions: &'a [Action],
}

impl<'a> Dialog<'a> {
    pub fn new(title: &'a str, message: &'a str, actions: &'a [Action]) -> Self {
        Self {
            title,
            message,
            actions,
        }
    }
}

impl Widget for Dialog<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = area.width.saturating_sub(4).min(70);
        let inner_width = width.saturating_sub(4).max(1);
        let message = Paragraph::new(self.message).wrap(Wrap { trim: false });
        let message_height = (message.line_count(inner_width) as u16).min(area.height / 2);
        let height = message_height + 5;
        let popup = centered(area, width, height);

        Clear.render(popup, buf);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(Span::styled(
                format!(" {} ", self.title),
                Style::default().add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(popup);
        block.render(popup, buf);

        let inner = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        let [message_area, _, footer_area] = Layout::vertical([
            Constraint::Length(message_height),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(inner);
        message.render(message_area, buf);
        Footer::new(self.actions).render(footer_area, buf);
    }
}

/// Popup menu.
pub struct Menu<'a> {
    title: &'a str,
    items: &'a [Action],
    selected: usize,
}

impl<'a> Menu<'a> {
    pub fn new(title: &'a str, items: &'a [Action], selected: usize) -> Self {
        Self {
            title,
            items,
            selected,
        }
    }
}

impl Widget for Menu<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let lines: Vec<Line> = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let text = format!(" {} [{}] ", item.label(), item.key_label());
                if index == self.selected {
                    Line::from(Span::styled(
                        text,
                        Style::default().add_modifier(Modifier::REVERSED),
                    ))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        // TRANSLATORS: hint at the bottom of a TUI menu
        let hint = gettext("Esc to close");
        let content_width = lines
            .iter()
            .map(|l| l.width())
            .chain([self.title.chars().count() + 2, hint.chars().count()])
            .max()
            .unwrap_or(10) as u16;
        let popup = centered(area, content_width + 4, lines.len() as u16 + 4);

        Clear.render(popup, buf);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(format!(" {} ", self.title));
        let inner = block.inner(popup);
        block.render(popup, buf);

        let inner = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        let [items_area, _, hint_area] = Layout::vertical([
            Constraint::Length(lines.len() as u16),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        Paragraph::new(lines).render(items_area, buf);
        Paragraph::new(Span::styled(
            hint,
            Style::default().add_modifier(Modifier::DIM),
        ))
        .render(hint_area, buf);
    }
}

/// Popup with a title and a long text that can be scrolled.
pub struct TextPopup<'a> {
    title: &'a str,
    text: &'a str,
}

impl<'a> TextPopup<'a> {
    pub fn new(title: &'a str, text: &'a str) -> Self {
        Self { title, text }
    }
}

impl StatefulWidget for TextPopup<'_> {
    type State = Scroll;

    fn render(self, area: Rect, buf: &mut Buffer, scroll: &mut Scroll) {
        let popup = centered(
            area,
            area.width.saturating_sub(4).min(90),
            area.height.saturating_sub(2),
        );
        Clear.render(popup, buf);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(Span::styled(
                format!(" {} ", self.title),
                Style::default().add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(popup);
        block.render(popup, buf);
        let inner = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        let [text_area, _, hint_area] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        let lines: Vec<Line> = self.text.lines().map(Line::from).collect();
        ScrollableText::new(lines).render(text_area, buf, scroll);
        Paragraph::new(Span::styled(
            // TRANSLATORS: hint at the bottom of a TUI popup with a long text
            gettext("Arrows to scroll, Esc to close"),
            Style::default().add_modifier(Modifier::DIM),
        ))
        .render(hint_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::buffer_lines;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn test_action_for_key() {
        let available = [Action::Install, Action::Configure, Action::Quit];
        assert_eq!(
            action_for_key(&key(KeyCode::Char('i')), &available),
            Some(Action::Install)
        );
        assert_eq!(
            action_for_key(&key(KeyCode::Char('Q')), &available),
            Some(Action::Quit)
        );
        assert_eq!(action_for_key(&key(KeyCode::Char('b')), &available), None);
        assert_eq!(action_for_key(&key(KeyCode::Esc), &available), None);
    }

    #[test]
    fn test_esc_goes_back() {
        let available = [Action::Back, Action::Configure, Action::Quit];
        assert_eq!(
            action_for_key(&key(KeyCode::Esc), &available),
            Some(Action::Back)
        );
    }

    #[test]
    fn test_footer() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 1));
        Footer::new(&[Action::Issues, Action::Configure, Action::Quit]).render(buf.area, &mut buf);
        assert_eq!(buffer_lines(&buf)[0], "[I] Issues  [C] Configure  [Q] Quit");
    }

    #[test]
    fn test_scrollable_text_clamps_offset() {
        let lines: Vec<Line> = (0..10).map(|i| Line::from(format!("line {i}"))).collect();
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 4));
        let mut scroll = Scroll { offset: 100 };
        ScrollableText::new(lines).render(buf.area, &mut buf, &mut scroll);
        assert_eq!(scroll.offset, 6);
        assert!(buffer_lines(&buf)[3].starts_with("line 9"));
    }

    #[test]
    fn test_text_popup() {
        let text = (0..30)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 12));
        let mut scroll = Scroll { offset: 100 };
        TextPopup::new("License", &text).render(buf.area, &mut buf, &mut scroll);
        let lines = buffer_lines(&buf);
        assert!(lines[1].contains(" License "));
        assert!(lines.iter().any(|l| l.contains("line 29")));
        assert!(lines.iter().any(|l| l.contains("Esc to close")));
    }

    #[test]
    fn test_scroll_keys() {
        let mut scroll = Scroll::default();
        assert!(scroll.handle_key(&key(KeyCode::Down), 5));
        assert_eq!(scroll.offset, 1);
        assert!(scroll.handle_key(&key(KeyCode::PageDown), 5));
        assert_eq!(scroll.offset, 6);
        assert!(scroll.handle_key(&key(KeyCode::Home), 5));
        assert_eq!(scroll.offset, 0);
        assert!(!scroll.handle_key(&key(KeyCode::Char('x')), 5));
    }
}
