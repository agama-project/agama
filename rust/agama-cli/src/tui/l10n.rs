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

//! Language and keyboard screen.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Span,
    widgets::{Paragraph, StatefulWidget, Widget, Wrap},
};

use super::{
    data::ScreenData,
    languages::{languages, Language},
    pickers::{
        DropdownField, DropdownOutcome, DropdownPopup, DropdownState, Grid, GridState, Item,
    },
    screens::{layout, render_title},
    widgets::{action_for_key, Action, Footer},
};

/// Actions of the language and keyboard screen.
pub const ACTIONS: [Action; 3] = [Action::Continue, Action::ConfigureNetwork, Action::Quit];

/// Element with the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Languages,
    Keyboard,
}

/// What the user did on the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum L10nOutcome {
    None,
    /// A language was picked.
    Language(&'static Language),
    /// A keymap was picked (only on local connections).
    Keymap(String),
    Continue,
    /// Open the network screen.
    Network,
    Quit,
}

/// State of the language and keyboard screen.
#[derive(Clone, Debug)]
pub struct L10nScreen {
    /// Interface language.
    pub language: &'static Language,
    /// Keymap picked by the user, if any (otherwise, the installer's keymap is displayed).
    pub keymap: Option<String>,
    /// Whether the keyboard can be changed (local connection).
    pub local: bool,
    focus: Focus,
    grid: GridState,
    keyboard: DropdownState,
}

impl L10nScreen {
    /// * `language`: current interface language.
    /// * `local`: whether the TUI runs on the installation machine.
    pub fn new(language: &'static Language, local: bool) -> Self {
        let mut screen = Self {
            language,
            keymap: None,
            local,
            focus: Focus::Languages,
            grid: GridState::default(),
            keyboard: DropdownState::default(),
        };
        screen.reset();
        screen
    }

    /// Moves the focus and the cursor to the current values (when the screen is opened).
    pub fn reset(&mut self) {
        let index = languages()
            .iter()
            .position(|l| l == self.language)
            .unwrap_or(0);
        self.grid = GridState::new(index);
        self.keyboard = DropdownState::default();
        self.focus = Focus::Languages;
    }

    /// Element with the focus.
    #[cfg(test)]
    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// Keymap to display: the picked one or the installer's one.
    pub fn current_keymap(&self, data: Option<&ScreenData>) -> Option<String> {
        self.keymap.clone().or_else(|| {
            data.map(|d| d.system.l10n.keymap.clone())
                .filter(|k| !k.is_empty())
        })
    }

    /// Handles a key.
    ///
    /// * `data`: data from the server (keymaps and the installer's keymap).
    pub fn handle_key(&mut self, key: &KeyEvent, data: Option<&ScreenData>) -> L10nOutcome {
        if key.kind != KeyEventKind::Press {
            return L10nOutcome::None;
        }

        // While the keyboard list is open, it gets every key (typing filters the list).
        if self.keyboard.open {
            let items = keymap_items(data);
            let current = self.current_keymap(data).unwrap_or_default();
            if let DropdownOutcome::Picked(id) = self.keyboard.handle_key(key, &items, &current) {
                self.keymap = Some(id.clone());
                return L10nOutcome::Keymap(id);
            }
            return L10nOutcome::None;
        }

        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            self.toggle_focus();
            return L10nOutcome::None;
        }

        match self.focus {
            Focus::Languages => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    if let Some(language) = languages().get(self.grid.selected) {
                        self.language = language;
                        return L10nOutcome::Language(language);
                    }
                }
                if self.grid.handle_key(key, languages().len()) {
                    return L10nOutcome::None;
                }
            }
            Focus::Keyboard => {
                let items = keymap_items(data);
                let current = self.current_keymap(data).unwrap_or_default();
                if self.keyboard.handle_key(key, &items, &current) != DropdownOutcome::Ignored {
                    return L10nOutcome::None;
                }
            }
        }

        match action_for_key(key, &ACTIONS) {
            Some(Action::Continue) => L10nOutcome::Continue,
            Some(Action::ConfigureNetwork) => L10nOutcome::Network,
            Some(Action::Quit) => L10nOutcome::Quit,
            _ => L10nOutcome::None,
        }
    }

    fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Languages if self.local => Focus::Keyboard,
            _ => Focus::Languages,
        };
    }

    /// Builds the localization settings for the system to install, following the web UI rules:
    /// the locale only when the product offers it, the keymap only on local connections.
    pub fn system_settings(&self, data: Option<&ScreenData>) -> serde_json::Value {
        let mut l10n = serde_json::Map::new();
        let locale = self.language.locale();
        if data.is_some_and(|d| d.system.l10n.has_locale(&locale)) {
            l10n.insert("locale".to_string(), locale.into());
        }
        if self.local {
            if let Some(keymap) = self.current_keymap(data) {
                l10n.insert("keymap".to_string(), keymap.into());
            }
        }
        serde_json::json!({ "l10n": l10n })
    }
}

fn keymap_items(data: Option<&ScreenData>) -> Vec<Item> {
    let Some(data) = data else {
        return vec![];
    };
    let mut items: Vec<Item> = data
        .system
        .l10n
        .keymaps
        .iter()
        .map(|k| Item {
            id: k.id.clone(),
            label: if k.description.is_empty() {
                k.id.clone()
            } else {
                k.description.clone()
            },
        })
        .collect();
    items.sort_by(|a, b| a.label.cmp(&b.label));
    items
}

/// Widget rendering the language and keyboard screen.
pub struct L10nView<'a> {
    pub data: Option<&'a ScreenData>,
    pub product_name: Option<String>,
}

impl StatefulWidget for L10nView<'_> {
    type State = L10nScreen;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut L10nScreen) {
        let header = gettext(
            // TRANSLATORS: explanation at the top of the TUI language and keyboard screen
            "Choose the language and the keyboard layout. They are used by the installer right \
             away and, when possible, also by the system to install.",
        );
        let screen = layout(area, &header);
        render_title(self.product_name.as_deref(), screen.title, buf);
        Paragraph::new(Span::styled(
            header,
            Style::default().add_modifier(Modifier::BOLD),
        ))
        .wrap(Wrap { trim: true })
        .render(screen.header, buf);
        Footer::new(&ACTIONS).render(screen.footer, buf);

        let note = if state.local {
            String::new()
        } else {
            // TRANSLATORS: TUI note when connected to a remote installer
            gettext("The keyboard can only be changed when running on the installation machine.")
        };
        let note_height = if note.is_empty() {
            0
        } else {
            Paragraph::new(note.as_str())
                .wrap(Wrap { trim: true })
                .line_count(screen.content.width.max(1)) as u16
        };
        let [language_label, grid_area, _, keyboard_label, field_area, note_area] =
            Layout::vertical([
                Constraint::Length(1),
                Constraint::Fill(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(note_height),
            ])
            .areas(screen.content);

        let label_style = |focused: bool| {
            let style = Style::default().add_modifier(Modifier::BOLD);
            if focused {
                style.add_modifier(Modifier::UNDERLINED)
            } else {
                style
            }
        };
        // TRANSLATORS: label of the language selector in the TUI
        let language_title = gettext("Language");
        Paragraph::new(Span::styled(
            language_title,
            label_style(state.focus == Focus::Languages),
        ))
        .render(language_label, buf);

        let names: Vec<String> = languages().iter().map(|l| l.name.clone()).collect();
        let current = languages().iter().position(|l| l == state.language);
        Grid::new(&names, current, state.focus == Focus::Languages).render(
            grid_area,
            buf,
            &mut state.grid,
        );

        // TRANSLATORS: label of the keyboard selector in the TUI
        let keyboard_title = gettext("Keyboard");
        Paragraph::new(Span::styled(
            keyboard_title.clone(),
            label_style(state.focus == Focus::Keyboard),
        ))
        .render(keyboard_label, buf);

        let keymap = state.current_keymap(self.data);
        let keymap_label = match (&keymap, self.data) {
            (Some(id), Some(data)) => data.system.l10n.keymap_description(id).to_string(),
            (Some(id), None) => id.clone(),
            // TRANSLATORS: TUI message shown while reading data from the server
            (None, _) => gettext("Loading..."),
        };
        DropdownField::new(&keymap_label, state.focus == Focus::Keyboard, !state.local)
            .render(field_area, buf);
        Paragraph::new(Span::styled(
            note,
            Style::default().add_modifier(Modifier::DIM),
        ))
        .wrap(Wrap { trim: true })
        .render(note_area, buf);

        if state.keyboard.open {
            let items = keymap_items(self.data);
            DropdownPopup::new(&keyboard_title, &items).render(area, buf, &mut state.keyboard);
        }
    }
}

/// Data with localization information for the tests.
#[cfg(test)]
pub fn test_l10n_data() -> ScreenData {
    ScreenData {
        system: serde_json::from_value(serde_json::json!({
            "l10n": {
                "locales": [
                    { "id": "en_US.UTF-8", "language": "English", "territory": "United States" },
                    { "id": "es_ES.UTF-8", "language": "Spanish", "territory": "Spain" }
                ],
                "keymaps": [
                    { "id": "us", "description": "English (US)" },
                    { "id": "es", "description": "Spanish" },
                    { "id": "latam", "description": "Spanish (Latin American)" }
                ],
                "locale": "en_US.UTF-8",
                "keymap": "us"
            }
        }))
        .unwrap(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::buffer_lines;
    use crate::tui::languages::language_for_locale;
    use crossterm::event::KeyModifiers;
    use serde_json::json;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn english() -> &'static Language {
        language_for_locale("en_US.UTF-8").unwrap()
    }

    fn render(screen: &mut L10nScreen, data: Option<&ScreenData>) -> Vec<String> {
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
        L10nView {
            data,
            product_name: None,
        }
        .render(buf.area, &mut buf, screen);
        buffer_lines(&buf)
    }

    #[test]
    fn test_render() {
        let data = test_l10n_data();
        let mut screen = L10nScreen::new(english(), true);
        let lines = render(&mut screen, Some(&data));
        let text = lines.join("\n");
        assert_eq!(lines[0].trim_end(), " Agama");
        assert!(lines[2].contains("Choose the language and the keyboard layout."));
        assert!(text.contains("(*) English"));
        assert!(text.contains("( ) Español"));
        assert!(text.contains("[English (US)"));
        assert_eq!(
            lines[23].trim_end(),
            " [C] Continue  [N] Configure network  [Q] Quit"
        );
        assert!(!text.contains("installation machine"));
    }

    #[test]
    fn test_render_remote() {
        let data = test_l10n_data();
        let mut screen = L10nScreen::new(english(), false);
        let text = render(&mut screen, Some(&data)).join("\n");
        assert!(text.contains(" English (US)"));
        assert!(!text.contains("[English (US)"));
        assert!(text.contains("installation machine"));
    }

    #[test]
    fn test_pick_language() {
        let mut screen = L10nScreen::new(english(), true);
        // Moving the selection does not pick anything.
        assert_eq!(
            screen.handle_key(&key(KeyCode::Right), None),
            L10nOutcome::None
        );
        assert_eq!(screen.language, english());
        let outcome = screen.handle_key(&key(KeyCode::Enter), None);
        let L10nOutcome::Language(language) = outcome else {
            panic!("unexpected outcome {outcome:?}");
        };
        assert_eq!(language.tag, "es-ES");
        assert_eq!(screen.language.tag, "es-ES");
    }

    #[test]
    fn test_pick_keymap_locally() {
        let data = test_l10n_data();
        let mut screen = L10nScreen::new(english(), true);
        screen.handle_key(&key(KeyCode::Tab), Some(&data));
        assert_eq!(screen.focus(), Focus::Keyboard);
        screen.handle_key(&key(KeyCode::Enter), Some(&data));
        for c in "latin".chars() {
            // Typing filters the list instead of triggering actions (e.g., "C" for Continue).
            assert_eq!(
                screen.handle_key(&key(KeyCode::Char(c)), Some(&data)),
                L10nOutcome::None
            );
        }
        assert_eq!(
            screen.handle_key(&key(KeyCode::Enter), Some(&data)),
            L10nOutcome::Keymap("latam".to_string())
        );
        assert_eq!(screen.current_keymap(Some(&data)).as_deref(), Some("latam"));
    }

    #[test]
    fn test_keyboard_is_not_focusable_remotely() {
        let data = test_l10n_data();
        let mut screen = L10nScreen::new(english(), false);
        screen.handle_key(&key(KeyCode::Tab), Some(&data));
        assert_eq!(screen.focus(), Focus::Languages);
    }

    #[test]
    fn test_actions() {
        let mut screen = L10nScreen::new(english(), true);
        assert_eq!(
            screen.handle_key(&key(KeyCode::Char('c')), None),
            L10nOutcome::Continue
        );
        assert_eq!(
            screen.handle_key(&key(KeyCode::Char('q')), None),
            L10nOutcome::Quit
        );
    }

    #[test]
    fn test_system_settings() {
        let data = test_l10n_data();
        let spanish = language_for_locale("es_ES.UTF-8").unwrap();
        let german = language_for_locale("de_DE.UTF-8").unwrap();

        let mut screen = L10nScreen::new(spanish, true);
        assert_eq!(
            screen.system_settings(Some(&data)),
            json!({ "l10n": { "locale": "es_ES.UTF-8", "keymap": "us" } })
        );
        screen.keymap = Some("es".to_string());
        assert_eq!(
            screen.system_settings(Some(&data)),
            json!({ "l10n": { "locale": "es_ES.UTF-8", "keymap": "es" } })
        );

        // Not offered by the product and remote: nothing to copy, but l10n is recorded.
        let screen = L10nScreen::new(german, false);
        assert_eq!(screen.system_settings(Some(&data)), json!({ "l10n": {} }));
    }
}
