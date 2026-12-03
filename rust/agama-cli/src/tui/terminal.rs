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

//! Full-screen terminal setup and teardown.

use std::io::{self, IsTerminal, Stdout};

use crossterm::{
    cursor::Show,
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use gettextrs::gettext;
use ratatui::{backend::CrosstermBackend, Terminal};

/// Terminal used by the TUI.
pub type Tui = Terminal<CrosstermBackend<Stdout>>;

/// Errors related to the terminal.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    /// The standard output is not a terminal.
    #[error("{0}")]
    NotATerminal(String),
}

/// Makes sure that the standard output is an interactive terminal.
pub fn ensure_terminal() -> Result<(), TerminalError> {
    check_terminal(io::stdout().is_terminal())
}

fn check_terminal(is_terminal: bool) -> Result<(), TerminalError> {
    if is_terminal {
        Ok(())
    } else {
        Err(TerminalError::NotATerminal(gettext(
            // TRANSLATORS: error shown when "agama tui" is not run in a terminal
            "The \"agama tui\" command requires an interactive terminal.",
        )))
    }
}

/// Switches to the alternate screen and raw mode, and returns the terminal.
pub fn enter() -> io::Result<Tui> {
    install_panic_hook();
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.hide_cursor()?;
    terminal.clear()?;
    Ok(terminal)
}

/// Restores the terminal to its normal state.
pub fn leave(terminal: &mut Tui) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

/// Temporarily gives the terminal back (e.g., to run an external editor).
pub fn suspend(terminal: &mut Tui) -> io::Result<()> {
    leave(terminal)
}

/// Takes the terminal again after [suspend].
pub fn resume(terminal: &mut Tui) -> io::Result<()> {
    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    terminal.hide_cursor()?;
    terminal.clear()?;
    Ok(())
}

/// Restores the terminal before printing a panic message.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_terminal() {
        assert!(check_terminal(true).is_ok());
        let error = check_terminal(false).unwrap_err();
        assert!(error
            .to_string()
            .contains("requires an interactive terminal"));
    }
}
