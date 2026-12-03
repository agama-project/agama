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

//! Monitor screen: renders the installation status and handles question answering.
//!
//! The screen does not own the terminal, the WebSocket connection or any task. It is driven
//! by the caller, which feeds it status updates and terminal events, and performs the
//! outcomes it returns. That makes it usable both by the inline monitor (`agama monitor`,
//! `agama install`, etc.) and by the full-screen `agama tui`.

use agama_lib::monitor::InstallationStatus;
use agama_utils::api::question::{Answer, Question};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use super::{
    products::{product_name, Products},
    ui::{self, QuestionUiState},
};

/// Result of handling a terminal event on the monitor screen.
#[derive(Clone, Debug, PartialEq)]
pub enum MonitorOutcome {
    /// Nothing to do.
    None,
    /// The user answered a question.
    Answer { question_id: u32, answer: Answer },
    /// The user asked to quit.
    Quit,
}

/// State of the monitor screen.
pub struct MonitorScreen {
    /// Current installation status.
    status: InstallationStatus,
    /// Known products, used to display the product name.
    products: Products,
    /// UI state for question answering.
    question_ui: QuestionUiState,
}

impl MonitorScreen {
    /// Creates a new monitor screen.
    ///
    /// * `status`: initial installation status.
    /// * `products`: known products.
    pub fn new(status: InstallationStatus, products: Products) -> Self {
        Self {
            status,
            products,
            question_ui: QuestionUiState::default(),
        }
    }

    /// Current installation status.
    pub fn status(&self) -> &InstallationStatus {
        &self.status
    }

    /// Replaces the installation status.
    pub fn update_status(&mut self, status: InstallationStatus) {
        self.status = status;
    }

    /// Replaces the list of known products.
    pub fn set_products(&mut self, products: Products) {
        self.products = products;
    }

    /// Name of the selected product (and mode), if any.
    pub fn product_name(&self) -> Option<String> {
        product_name(
            &self.products,
            self.status.system_info.product_id.as_deref(),
            self.status.system_info.product_mode.as_deref(),
        )
    }

    /// Returns the first unanswered question, if any.
    pub fn pending_question(&self) -> Option<&Question> {
        self.status.questions.iter().find(|q| q.answer.is_none())
    }

    /// Handles a terminal event.
    ///
    /// When a question is pending, the event goes to the question form. Otherwise, `q`, `Esc`
    /// and `Ctrl+C` ask to quit. `Ctrl+C` always asks to quit.
    pub fn handle_event(&mut self, event: Event) -> MonitorOutcome {
        if let Event::Key(key_event) = event {
            if is_ctrl_c(&key_event) {
                return MonitorOutcome::Quit;
            }
        }

        if let Some(question) = self.pending_question().cloned() {
            if self.question_ui.question_id != Some(question.id) {
                self.question_ui.reset(&question);
            }

            if let Some(answer) = self.question_ui.handle_event(event, &question) {
                self.question_ui.question_id = None;
                return MonitorOutcome::Answer {
                    question_id: question.id,
                    answer,
                };
            }
            return MonitorOutcome::None;
        }

        if let Event::Key(key_event) = event {
            if key_event.kind == KeyEventKind::Press
                && matches!(key_event.code, KeyCode::Char('q') | KeyCode::Esc)
            {
                return MonitorOutcome::Quit;
            }
        }

        MonitorOutcome::None
    }
}

fn is_ctrl_c(key_event: &KeyEvent) -> bool {
    key_event.kind == KeyEventKind::Press
        && key_event.code == KeyCode::Char('c')
        && key_event.modifiers == KeyModifiers::CONTROL
}

impl Widget for &mut MonitorScreen {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let summary = ui::Summary::new(&self.status, self.product_name());
        let layout = ui::create_layout(area, summary.indentation);

        summary.render(layout.summary, buf);

        let pending_question = self.status.questions.iter().find(|q| q.answer.is_none());
        if let Some(question) = pending_question {
            if self.question_ui.question_id != Some(question.id) {
                self.question_ui.reset(question);
            }
            ui::QuestionWidget::new(&self.question_ui, question).render(layout.content, buf);
        } else {
            ui::Content::new(&self.status).render(layout.content, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::*;
    use ratatui::{backend::TestBackend, Terminal};

    fn screen(status: InstallationStatus) -> MonitorScreen {
        MonitorScreen::new(status, products())
    }

    fn render(screen: &mut MonitorScreen) -> String {
        let mut terminal = Terminal::new(TestBackend::new(70, 20)).unwrap();
        terminal
            .draw(|f| f.render_widget(&mut *screen, f.area()))
            .unwrap();
        buffer_text(terminal.backend().buffer())
    }

    #[test]
    fn test_render_idle() {
        assert_eq!(render(&mut screen(idle_status())), IDLE_SNAPSHOT);
    }

    #[test]
    fn test_render_busy() {
        assert_eq!(render(&mut screen(busy_status())), BUSY_SNAPSHOT);
    }

    #[test]
    fn test_render_issues() {
        assert_eq!(render(&mut screen(issues_status())), ISSUES_SNAPSHOT);
    }

    #[test]
    fn test_render_question() {
        assert_eq!(render(&mut screen(question_status())), QUESTION_SNAPSHOT);
    }

    #[test]
    fn test_render_into_sub_area() {
        let mut screen = screen(idle_status());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|f| {
                let area = Rect::new(0, 2, 70, 20);
                f.render_widget(&mut screen, area)
            })
            .unwrap();
        let lines = buffer_lines(terminal.backend().buffer());
        assert_eq!(lines[0], "");
        assert_eq!(lines[2], "    Host: agama @ 192.168.122.10");
    }

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn test_answer_action_question() {
        let mut status = idle_status();
        status.questions = vec![yes_no_question(7)];
        let mut screen = screen(status);

        assert_eq!(
            screen.handle_event(key(KeyCode::Down)),
            MonitorOutcome::None
        );
        assert_eq!(
            screen.handle_event(key(KeyCode::Enter)),
            MonitorOutcome::Answer {
                question_id: 7,
                answer: Answer::new("no")
            }
        );
    }

    #[test]
    fn test_answer_select_question_default_option() {
        let mut screen = screen(question_status());

        // Enter moves from the selector to the actions, Enter again picks "Next".
        assert_eq!(
            screen.handle_event(key(KeyCode::Enter)),
            MonitorOutcome::None
        );
        assert_eq!(
            screen.handle_event(key(KeyCode::Enter)),
            MonitorOutcome::Answer {
                question_id: 1,
                answer: Answer::new("next").with_value("sda")
            }
        );
    }

    #[test]
    fn test_keys_go_to_question_not_quit() {
        let mut screen = screen(question_status());
        assert_eq!(
            screen.handle_event(key(KeyCode::Char('q'))),
            MonitorOutcome::None
        );
        assert_eq!(screen.handle_event(key(KeyCode::Esc)), MonitorOutcome::None);
    }

    #[test]
    fn test_ctrl_c_quits_even_with_question() {
        let mut screen = screen(question_status());
        let ctrl_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert_eq!(screen.handle_event(ctrl_c), MonitorOutcome::Quit);
    }

    #[test]
    fn test_quit_without_question() {
        let mut screen = screen(idle_status());
        assert_eq!(
            screen.handle_event(key(KeyCode::Char('q'))),
            MonitorOutcome::Quit
        );
        let mut screen = self::screen(idle_status());
        assert_eq!(screen.handle_event(key(KeyCode::Esc)), MonitorOutcome::Quit);
    }

    #[test]
    fn test_new_question_resets_form() {
        let mut screen = screen(question_status());
        screen.handle_event(key(KeyCode::Down));

        let mut status = idle_status();
        status.questions = vec![yes_no_question(2)];
        screen.update_status(status);

        assert_eq!(
            screen.handle_event(key(KeyCode::Enter)),
            MonitorOutcome::Answer {
                question_id: 2,
                answer: Answer::new("yes")
            }
        );
    }
}
