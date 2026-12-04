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

//! Form inputs: text (optionally masked), radio groups and checkboxes, plus the focus and
//! scrolling helpers of a form.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

/// Character displayed instead of each character of a masked input.
const MASK: char = '*';

/// State of a one-line text input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInput {
    pub value: String,
    /// Cursor position, in characters.
    cursor: usize,
}

impl TextInput {
    pub fn new(value: &str) -> Self {
        Self {
            value: value.to_string(),
            cursor: value.chars().count(),
        }
    }

    /// Edits the value. Returns whether the key was handled.
    pub fn handle_key(&mut self, key: &KeyEvent) -> bool {
        if key.kind != KeyEventKind::Press {
            return false;
        }
        let len = self.value.chars().count();
        self.cursor = self.cursor.min(len);
        match key.code {
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                let index = self.byte_index(self.cursor);
                self.value.insert(index, c);
                self.cursor += 1;
            }
            KeyCode::Backspace if self.cursor > 0 => {
                let index = self.byte_index(self.cursor - 1);
                self.value.remove(index);
                self.cursor -= 1;
            }
            KeyCode::Delete if self.cursor < len => {
                let index = self.byte_index(self.cursor);
                self.value.remove(index);
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(len),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = len,
            KeyCode::Backspace | KeyCode::Delete => {}
            _ => return false,
        }
        true
    }

    fn byte_index(&self, chars: usize) -> usize {
        self.value
            .char_indices()
            .nth(chars)
            .map(|(i, _)| i)
            .unwrap_or(self.value.len())
    }

    /// Renders the input as "[value    ]" with the given inner width.
    ///
    /// * `masked`: displays `*` instead of the characters.
    /// * `focused`: highlights the input and shows the cursor.
    pub fn line(&self, width: usize, masked: bool, focused: bool) -> Line<'static> {
        let chars: Vec<char> = if masked {
            vec![MASK; self.value.chars().count()]
        } else {
            self.value.chars().collect()
        };
        let width = width.max(1);
        let cursor = self.cursor.min(chars.len());
        // Scroll horizontally so the cursor is visible.
        let start = (cursor + 1).saturating_sub(width);
        let visible: Vec<char> = chars.iter().skip(start).take(width).copied().collect();
        let base = if focused {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
        };

        let mut spans = vec![Span::raw("[")];
        let text: String = visible.iter().collect();
        let padding = width.saturating_sub(visible.len());
        if focused {
            let at = cursor - start;
            let (before, rest): (String, String) = (
                text.chars().take(at).collect(),
                text.chars().skip(at).collect(),
            );
            let mut rest = rest.chars();
            let under = rest
                .next()
                .map(String::from)
                .unwrap_or_else(|| " ".to_string());
            let after: String = rest.collect();
            let padding = if cursor - start >= visible.len() {
                padding.saturating_sub(1)
            } else {
                padding
            };
            spans.push(Span::styled(before, base));
            spans.push(Span::styled(under, base.add_modifier(Modifier::REVERSED)));
            spans.push(Span::styled(after, base));
            spans.push(Span::styled(" ".repeat(padding), base));
        } else {
            spans.push(Span::styled(text, base));
            spans.push(Span::styled(" ".repeat(padding), base));
        }
        spans.push(Span::raw("]"));
        Line::from(spans)
    }
}

/// Radio group: one option out of several, laid out in one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioGroup {
    pub selected: Option<usize>,
}

impl RadioGroup {
    pub fn new(selected: Option<usize>) -> Self {
        Self { selected }
    }

    /// Changes the selection with Left / Right (Space selects the first one when none is).
    /// Returns whether the key was handled.
    pub fn handle_key(&mut self, key: &KeyEvent, len: usize) -> bool {
        if key.kind != KeyEventKind::Press || len == 0 {
            return false;
        }
        self.selected = match (key.code, self.selected) {
            (KeyCode::Right, None) | (KeyCode::Char(' '), None) => Some(0),
            (KeyCode::Left, None) => Some(len - 1),
            (KeyCode::Right, Some(i)) => Some((i + 1).min(len - 1)),
            (KeyCode::Left, Some(i)) => Some(i.saturating_sub(1)),
            _ => return false,
        };
        true
    }

    /// Renders the options: "( ) A  (*) B".
    pub fn line(&self, labels: &[String], focused: bool) -> Line<'static> {
        let mut spans = vec![];
        for (index, label) in labels.iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw("  "));
            }
            let selected = self.selected == Some(index);
            let marker = if selected { "(*)" } else { "( )" };
            let style = if focused && (selected || (self.selected.is_none() && index == 0)) {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            spans.push(Span::styled(format!("{marker} {label}"), style));
        }
        Line::from(spans)
    }
}

/// Renders a checkbox: "[x] label".
pub fn checkbox_line(label: &str, checked: bool, focused: bool) -> Line<'static> {
    let marker = if checked { "[x]" } else { "[ ]" };
    let style = if focused {
        Style::default().add_modifier(Modifier::REVERSED)
    } else {
        Style::default()
    };
    Line::from(Span::styled(format!("{marker} {label}"), style))
}

/// Moves the focus among the visible fields.
///
/// * `fields`: visible fields, in order.
/// * `current`: field with the focus (it might not be visible anymore).
/// * `forward`: whether to move to the next field (or the previous one).
pub fn move_focus<F: Copy + PartialEq>(fields: &[F], current: F, forward: bool) -> F {
    let Some(index) = fields.iter().position(|f| *f == current) else {
        return fields.first().copied().unwrap_or(current);
    };
    let index = if forward {
        (index + 1).min(fields.len() - 1)
    } else {
        index.saturating_sub(1)
    };
    fields[index]
}

/// Keeps the focused field visible: returns the new scroll offset.
///
/// * `offset`: current first visible line.
/// * `top`, `bottom`: first and last lines of the focused field.
/// * `height`: visible lines.
pub fn scroll_to(offset: usize, top: usize, bottom: usize, height: usize) -> usize {
    let height = height.max(1);
    if top < offset {
        top
    } else if bottom >= offset + height {
        (bottom + 1 - height).min(top)
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn text(line: &Line) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn test_text_input_editing() {
        let mut input = TextInput::default();
        for c in "jne".chars() {
            assert!(input.handle_key(&key(KeyCode::Char(c))));
        }
        input.handle_key(&key(KeyCode::Left));
        input.handle_key(&key(KeyCode::Left));
        input.handle_key(&key(KeyCode::Char('a')));
        assert_eq!(input.value, "jane");
        input.handle_key(&key(KeyCode::End));
        input.handle_key(&key(KeyCode::Backspace));
        assert_eq!(input.value, "jan");
        input.handle_key(&key(KeyCode::Home));
        input.handle_key(&key(KeyCode::Delete));
        assert_eq!(input.value, "an");
        // Multi-byte characters.
        let mut input = TextInput::new("Jose");
        input.handle_key(&key(KeyCode::Backspace));
        input.handle_key(&key(KeyCode::Char('é')));
        input.handle_key(&key(KeyCode::Left));
        input.handle_key(&key(KeyCode::Backspace));
        assert_eq!(input.value, "Joé");
        // Control keys are not typed.
        assert!(!input.handle_key(&KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
        assert!(!input.handle_key(&key(KeyCode::Tab)));
    }

    #[test]
    fn test_text_input_rendering() {
        let input = TextInput::new("secret");
        assert_eq!(text(&input.line(10, false, false)), "[secret    ]");
        assert_eq!(text(&input.line(10, true, false)), "[******    ]");
        assert_eq!(text(&input.line(10, true, true)), "[******    ]");
        // Long values scroll to keep the cursor visible.
        assert_eq!(text(&input.line(4, false, true)), "[ret ]");
    }

    #[test]
    fn test_radio_group() {
        let labels: Vec<String> = ["Later", "User", "Root"].map(String::from).to_vec();
        let mut group = RadioGroup::default();
        assert_eq!(
            text(&group.line(&labels, false)),
            "( ) Later  ( ) User  ( ) Root"
        );
        assert!(group.handle_key(&key(KeyCode::Right), 3));
        assert_eq!(group.selected, Some(0));
        group.handle_key(&key(KeyCode::Right), 3);
        group.handle_key(&key(KeyCode::Right), 3);
        group.handle_key(&key(KeyCode::Right), 3);
        assert_eq!(group.selected, Some(2));
        group.handle_key(&key(KeyCode::Left), 3);
        assert_eq!(
            text(&group.line(&labels, true)),
            "( ) Later  (*) User  ( ) Root"
        );
        assert!(!group.handle_key(&key(KeyCode::Up), 3));
    }

    #[test]
    fn test_checkbox() {
        assert_eq!(
            text(&checkbox_line("I accept", true, false)),
            "[x] I accept"
        );
        assert_eq!(
            text(&checkbox_line("I accept", false, true)),
            "[ ] I accept"
        );
    }

    #[test]
    fn test_move_focus() {
        let fields = [1, 2, 5];
        assert_eq!(move_focus(&fields, 2, true), 5);
        assert_eq!(move_focus(&fields, 5, true), 5);
        assert_eq!(move_focus(&fields, 1, false), 1);
        // A field that is not visible anymore moves the focus to the first one.
        assert_eq!(move_focus(&fields, 3, true), 1);
    }

    #[test]
    fn test_scroll_to() {
        assert_eq!(scroll_to(0, 2, 3, 10), 0);
        assert_eq!(scroll_to(0, 12, 13, 10), 4);
        assert_eq!(scroll_to(8, 2, 2, 10), 2);
        // A field taller than the area shows its top.
        assert_eq!(scroll_to(0, 5, 30, 10), 5);
    }
}
