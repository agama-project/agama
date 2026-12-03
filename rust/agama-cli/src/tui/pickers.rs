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

//! Selection widgets: a multi-column grid and a filterable drop-down list.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, StatefulWidget, Widget},
};

use super::widgets::centered;

/// Space between the columns of the grid.
const COLUMN_GAP: u16 = 2;
/// Width of the marker in front of each grid item ("(*) ").
const MARKER_WIDTH: u16 = 4;

/// State of a [Grid].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridState {
    /// Index of the item under the cursor.
    pub selected: usize,
    /// First visible row.
    pub offset: usize,
    /// Number of columns, as computed by the last render.
    pub columns: usize,
}

impl GridState {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            offset: 0,
            columns: 1,
        }
    }

    /// Moves the cursor. Returns whether the key was handled.
    ///
    /// * `len`: number of items.
    pub fn handle_key(&mut self, key: &KeyEvent, len: usize) -> bool {
        if key.kind != KeyEventKind::Press || len == 0 {
            return false;
        }
        let columns = self.columns.max(1);
        let last = len - 1;
        let selected = self.selected.min(last);
        self.selected = match key.code {
            KeyCode::Right => (selected + 1).min(last),
            KeyCode::Left => selected.saturating_sub(1),
            KeyCode::Down if selected + columns <= last => selected + columns,
            KeyCode::Down => selected,
            KeyCode::Up => selected.checked_sub(columns).unwrap_or(selected),
            KeyCode::Home => 0,
            KeyCode::End => last,
            _ => return false,
        };
        true
    }
}

/// Number of columns and column width to lay out the items in the given width.
pub fn grid_layout(items: &[String], width: u16) -> (usize, u16) {
    let longest = items
        .iter()
        .map(|i| Line::from(i.as_str()).width() as u16)
        .max()
        .unwrap_or(0);
    let column_width = longest + MARKER_WIDTH;
    let columns = ((width + COLUMN_GAP) / (column_width + COLUMN_GAP)).max(1) as usize;
    (columns.min(items.len().max(1)), column_width)
}

/// Items laid out in several columns (row by row), scrollable by rows.
pub struct Grid<'a> {
    items: &'a [String],
    /// Item marked as the current value.
    current: Option<usize>,
    /// Whether the grid has the focus (the cursor is only displayed then).
    focused: bool,
}

impl<'a> Grid<'a> {
    pub fn new(items: &'a [String], current: Option<usize>, focused: bool) -> Self {
        Self {
            items,
            current,
            focused,
        }
    }
}

impl StatefulWidget for Grid<'_> {
    type State = GridState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut GridState) {
        if area.width == 0 || area.height == 0 || self.items.is_empty() {
            return;
        }
        let (columns, column_width) = grid_layout(self.items, area.width);
        state.columns = columns;
        state.selected = state.selected.min(self.items.len() - 1);

        let rows = self.items.len().div_ceil(columns);
        let visible = area.height as usize;
        let row = state.selected / columns;
        if row < state.offset {
            state.offset = row;
        } else if row >= state.offset + visible {
            state.offset = row + 1 - visible;
        }
        state.offset = state.offset.min(rows.saturating_sub(visible));

        for (line, row) in (state.offset..rows).take(visible).enumerate() {
            for column in 0..columns {
                let index = row * columns + column;
                let Some(item) = self.items.get(index) else {
                    break;
                };
                let marker = if Some(index) == self.current {
                    "(*)"
                } else {
                    "( )"
                };
                let mut style = Style::default();
                if index == state.selected && self.focused {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                let x = area.x + column as u16 * (column_width + COLUMN_GAP);
                let cell = Rect::new(
                    x,
                    area.y + line as u16,
                    column_width.min(area.right().saturating_sub(x)),
                    1,
                );
                Paragraph::new(Span::styled(format!("{marker} {item}"), style)).render(cell, buf);
            }
        }

        if rows > visible {
            let hint = match (state.offset > 0, state.offset + visible < rows) {
                (true, true) => "↑↓",
                (true, false) => "↑",
                (false, true) => "↓",
                (false, false) => "",
            };
            let x = area.right().saturating_sub(2);
            buf.set_string(x, area.y + area.height - 1, hint, Style::default());
        }
    }
}

/// Item of a [Dropdown].
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub label: String,
}

/// State of a [Dropdown].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropdownState {
    /// Whether the list is open.
    pub open: bool,
    /// Text typed to filter the list.
    pub filter: String,
    /// Index of the selected item among the filtered ones.
    pub selected: usize,
    /// First visible item among the filtered ones.
    pub offset: usize,
}

/// Result of a key press on a [Dropdown].
#[derive(Clone, Debug, PartialEq)]
pub enum DropdownOutcome {
    /// The key was not handled.
    Ignored,
    /// The key was handled, nothing was picked.
    Handled,
    /// An item was picked.
    Picked(String),
}

/// Items matching the filter (case-insensitive, on the label and the id).
pub fn filter_items<'a>(items: &'a [Item], filter: &str) -> Vec<&'a Item> {
    let filter = filter.to_lowercase();
    items
        .iter()
        .filter(|i| {
            filter.is_empty()
                || i.label.to_lowercase().contains(&filter)
                || i.id.to_lowercase().contains(&filter)
        })
        .collect()
}

impl DropdownState {
    /// Handles a key.
    ///
    /// * `items`: all the items.
    /// * `current`: id of the current value (selected when opening the list).
    pub fn handle_key(&mut self, key: &KeyEvent, items: &[Item], current: &str) -> DropdownOutcome {
        if key.kind != KeyEventKind::Press {
            return DropdownOutcome::Ignored;
        }
        if !self.open {
            return match key.code {
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Down => {
                    self.open = true;
                    self.filter.clear();
                    self.selected = items.iter().position(|i| i.id == current).unwrap_or(0);
                    self.offset = 0;
                    DropdownOutcome::Handled
                }
                _ => DropdownOutcome::Ignored,
            };
        }

        let filtered = filter_items(items, &self.filter);
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Enter => {
                if let Some(item) = filtered.get(self.selected) {
                    self.open = false;
                    return DropdownOutcome::Picked(item.id.clone());
                }
            }
            KeyCode::Down => {
                self.selected = (self.selected + 1).min(filtered.len().saturating_sub(1))
            }
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(filtered.len().saturating_sub(1))
            }
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::Backspace => {
                self.filter.pop();
                self.selected = 0;
            }
            KeyCode::Char(c) => {
                self.filter.push(c);
                self.selected = 0;
            }
            _ => {}
        }
        DropdownOutcome::Handled
    }
}

/// One-line field displaying the current value of a drop-down list.
pub struct DropdownField<'a> {
    label: &'a str,
    focused: bool,
    read_only: bool,
}

impl<'a> DropdownField<'a> {
    pub fn new(label: &'a str, focused: bool, read_only: bool) -> Self {
        Self {
            label,
            focused,
            read_only,
        }
    }
}

/// Line of a drop-down field: "[label        v]", at least 30 columns wide (limited by `width`).
pub fn dropdown_line(label: &str, width: u16, focused: bool) -> Line<'static> {
    let width = (Line::from(label).width() as u16 + 4).max(30).min(width);
    let text = format!(
        "[{:<pad$} v]",
        label,
        pad = (width as usize).saturating_sub(4)
    );
    let mut style = Style::default();
    if focused {
        style = style.add_modifier(Modifier::REVERSED);
    }
    Line::from(Span::styled(text, style))
}

impl Widget for DropdownField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.read_only {
            Paragraph::new(self.label).render(area, buf);
            return;
        }
        Paragraph::new(dropdown_line(self.label, area.width, self.focused)).render(area, buf);
    }
}

/// Popup with the filtered items of a drop-down list.
pub struct DropdownPopup<'a> {
    title: &'a str,
    items: &'a [Item],
}

impl<'a> DropdownPopup<'a> {
    pub fn new(title: &'a str, items: &'a [Item]) -> Self {
        Self { title, items }
    }
}

impl StatefulWidget for DropdownPopup<'_> {
    type State = DropdownState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DropdownState) {
        let filtered = filter_items(self.items, &state.filter);
        let width = area.width.saturating_sub(4).min(60);
        let height = area.height.saturating_sub(2).min(20);
        let popup = centered(area, width, height);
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
        let [filter_area, _, list_area, hint_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(inner);

        // TRANSLATORS: label of the text typed to filter a list in the TUI
        let filter_label = gettext("Filter:");
        Paragraph::new(Line::from(vec![
            Span::styled(filter_label, Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(format!(" {}_", state.filter)),
        ]))
        .render(filter_area, buf);

        state.selected = state.selected.min(filtered.len().saturating_sub(1));
        let visible = list_area.height as usize;
        if state.selected < state.offset {
            state.offset = state.selected;
        } else if visible > 0 && state.selected >= state.offset + visible {
            state.offset = state.selected + 1 - visible;
        }

        if filtered.is_empty() {
            Paragraph::new(Span::styled(
                // TRANSLATORS: TUI message when no item matches the typed filter
                gettext("No matches."),
                Style::default().add_modifier(Modifier::DIM),
            ))
            .render(list_area, buf);
        }
        let lines: Vec<Line> = filtered
            .iter()
            .enumerate()
            .skip(state.offset)
            .take(visible)
            .map(|(index, item)| {
                let style = if index == state.selected {
                    Style::default().add_modifier(Modifier::REVERSED)
                } else {
                    Style::default()
                };
                Line::from(Span::styled(item.label.clone(), style))
            })
            .collect();
        Paragraph::new(lines).render(list_area, buf);

        Paragraph::new(Span::styled(
            // TRANSLATORS: hint at the bottom of a TUI list
            gettext("Type to filter, Enter to select, Esc to cancel"),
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

    fn names() -> Vec<String> {
        [
            "Català",
            "Deutsch",
            "English",
            "Español",
            "Français",
            "Italiano",
            "日本語",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    fn render_grid(state: &mut GridState, width: u16, height: u16) -> Vec<String> {
        let items = names();
        let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
        Grid::new(&items, Some(2), true).render(buf.area, &mut buf, state);
        buffer_lines(&buf)
    }

    #[test]
    fn test_grid_layout_widths() {
        let items = names();
        // The longest name is 8 columns wide ("Italiano"), so each column takes 12 + 2.
        assert_eq!(grid_layout(&items, 80), (5, 12));
        assert_eq!(grid_layout(&items, 26), (2, 12));
        assert_eq!(grid_layout(&items, 10), (1, 12));
        assert_eq!(grid_layout(&items[..2], 80).0, 2);
    }

    #[test]
    fn test_grid_render() {
        let mut state = GridState::new(2);
        let lines = render_grid(&mut state, 42, 3);
        assert_eq!(state.columns, 3);
        assert_eq!(lines[0], "( ) Català    ( ) Deutsch   (*) English");
        assert_eq!(lines[1], "( ) Español   ( ) Français  ( ) Italiano");
        assert!(lines[2].starts_with("( ) 日"));
    }

    #[test]
    fn test_grid_navigation() {
        let mut state = GridState::new(0);
        state.columns = 3;
        let len = names().len();
        assert!(state.handle_key(&key(KeyCode::Right), len));
        assert_eq!(state.selected, 1);
        assert!(state.handle_key(&key(KeyCode::Down), len));
        assert_eq!(state.selected, 4);
        // No item below: stays.
        assert!(state.handle_key(&key(KeyCode::Down), len));
        assert_eq!(state.selected, 4);
        assert!(state.handle_key(&key(KeyCode::Up), len));
        assert_eq!(state.selected, 1);
        assert!(state.handle_key(&key(KeyCode::Up), len));
        assert_eq!(state.selected, 1);
        assert!(state.handle_key(&key(KeyCode::End), len));
        assert_eq!(state.selected, 6);
        assert!(state.handle_key(&key(KeyCode::Left), len));
        assert_eq!(state.selected, 5);
        assert!(!state.handle_key(&key(KeyCode::Char('x')), len));
    }

    #[test]
    fn test_grid_scrolls_to_selection() {
        let mut state = GridState::new(6);
        // One column, two rows visible.
        let lines = render_grid(&mut state, 14, 2);
        assert_eq!(state.offset, 5);
        assert!(lines[1].starts_with("( ) 日"));
        assert!(lines[1].ends_with('↑'));

        state.selected = 0;
        let lines = render_grid(&mut state, 14, 2);
        assert_eq!(state.offset, 0);
        assert!(lines[0].starts_with("( ) Català"));
        assert!(lines[1].ends_with('↓'));
    }

    fn keymaps() -> Vec<Item> {
        [
            ("us", "English (US)"),
            ("es", "Spanish"),
            ("latam", "Spanish (Latin American)"),
            ("de", "German"),
        ]
        .iter()
        .map(|(id, label)| Item {
            id: id.to_string(),
            label: label.to_string(),
        })
        .collect()
    }

    #[test]
    fn test_filter_items() {
        let items = keymaps();
        let ids = |filter: &str| -> Vec<String> {
            filter_items(&items, filter)
                .iter()
                .map(|i| i.id.clone())
                .collect()
        };
        assert_eq!(ids("span"), ["es", "latam"]);
        assert_eq!(ids("SPAN"), ["es", "latam"]);
        assert_eq!(ids("de"), ["de"]);
        assert_eq!(ids("").len(), 4);
        assert!(ids("xyz").is_empty());
    }

    #[test]
    fn test_dropdown_pick() {
        let items = keymaps();
        let mut state = DropdownState::default();
        assert_eq!(
            state.handle_key(&key(KeyCode::Char('s')), &items, "es"),
            DropdownOutcome::Ignored
        );
        assert_eq!(
            state.handle_key(&key(KeyCode::Enter), &items, "es"),
            DropdownOutcome::Handled
        );
        assert!(state.open);
        assert_eq!(state.selected, 1);

        for c in "span".chars() {
            state.handle_key(&key(KeyCode::Char(c)), &items, "es");
        }
        assert_eq!(state.filter, "span");
        state.handle_key(&key(KeyCode::Down), &items, "es");
        assert_eq!(
            state.handle_key(&key(KeyCode::Enter), &items, "es"),
            DropdownOutcome::Picked("latam".to_string())
        );
        assert!(!state.open);
    }

    #[test]
    fn test_dropdown_cancel() {
        let items = keymaps();
        let mut state = DropdownState::default();
        state.handle_key(&key(KeyCode::Enter), &items, "us");
        state.handle_key(&key(KeyCode::Char('x')), &items, "us");
        state.handle_key(&key(KeyCode::Backspace), &items, "us");
        assert_eq!(state.filter, "");
        assert_eq!(
            state.handle_key(&key(KeyCode::Esc), &items, "us"),
            DropdownOutcome::Handled
        );
        assert!(!state.open);
    }

    #[test]
    fn test_dropdown_render() {
        let items = keymaps();
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
        DropdownField::new("Spanish", false, false).render(buf.area, &mut buf);
        assert_eq!(
            buffer_lines(&buf)[0].trim_end(),
            format!("[Spanish{} v]", " ".repeat(19))
        );

        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
        DropdownField::new("Spanish", false, true).render(buf.area, &mut buf);
        assert_eq!(buffer_lines(&buf)[0].trim_end(), "Spanish");

        let mut state = DropdownState {
            open: true,
            filter: "span".to_string(),
            ..Default::default()
        };
        let mut buf = Buffer::empty(Rect::new(0, 0, 50, 12));
        DropdownPopup::new("Keyboard", &items).render(buf.area, &mut buf, &mut state);
        let text = buffer_lines(&buf).join("\n");
        assert!(text.contains("Filter: span_"));
        assert!(text.contains("Spanish (Latin American)"));
        assert!(!text.contains("German"));
    }
}
