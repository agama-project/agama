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

use agama_lib::{
    http::{BaseHTTPClient, WebSocketClient},
    monitor::{InstallationStatus, Monitor, MonitorUpdate},
    questions::http_client::HTTPClient,
};
use anyhow::{anyhow, Result};
use crossterm::event::{Event, EventStream};
use futures_util::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use tokio::sync::mpsc;

use super::{fetch_products, MonitorOutcome, MonitorScreen};

/// Application messages (internal).
#[derive(Clone, Debug)]
enum Message {
    /// Status update from monitor
    StatusUpdate(InstallationStatus),
    /// Monitor finished (installation became idle)
    Finished,
    /// Monitor disconnected (connection lost)
    Disconnected,
    /// Monitor stopped with error
    Error(String),
    /// Terminal event.
    Terminal(Event),
}

/// Errors that can occur while running the monitor.
#[derive(Debug, thiserror::Error)]
pub enum MonitorError {
    /// Connection to the server was closed.
    #[error("Connection to the server was closed")]
    Disconnected,
    /// An error occurred during monitoring.
    #[error("{0}")]
    MonitoringError(String),
    /// I/O error.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Other error.
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub struct MonitorAppBuilder {
    pub http_client: BaseHTTPClient,
    pub websocket_client: WebSocketClient,
    pub stop_on_idle: bool,
}

impl MonitorAppBuilder {
    pub fn new(http_client: BaseHTTPClient, websocket_client: WebSocketClient) -> Self {
        Self {
            http_client,
            websocket_client,
            stop_on_idle: false,
        }
    }

    /// Sets the monitor to stop after going idle (no running progress).
    pub fn with_stop_on_idle(mut self, stop: bool) -> Self {
        self.stop_on_idle = stop;
        self
    }

    pub async fn build(self) -> Result<MonitorApp> {
        let products = fetch_products(&self.http_client).await?;
        let (updates, status) =
            Monitor::connect(self.websocket_client, &self.http_client, self.stop_on_idle).await?;

        let http_client = HTTPClient::new(self.http_client);

        Ok(MonitorApp {
            updates: Some(updates),
            screen: MonitorScreen::new(status, products),
            http_client,
        })
    }
}

/// Inline monitor application.
///
/// It drives a [MonitorScreen] with its own event loop. It is used by the commands that
/// display the progress below the command line (`agama monitor`, `agama install`, etc.).
pub struct MonitorApp {
    /// Monitor updates receiver (taken when run() is called)
    updates: Option<mpsc::Receiver<MonitorUpdate>>,
    /// Monitor screen
    screen: MonitorScreen,
    /// Client for answering questions
    http_client: HTTPClient,
}

impl MonitorApp {
    /// Runs the monitor TUI event loop.
    ///
    /// This method spawns two tasks:
    /// 1. The monitor event forwarding task
    /// 2. A terminal event polling task
    ///
    /// The main loop reacts to events from both sources.
    ///
    /// Returns `Ok(())` when monitoring finishes normally (idle or user quit).
    /// Returns `Err(MonitorError)` when an error occurs (disconnection or monitoring error).
    ///
    /// * `terminal` - The terminal to draw on
    pub async fn run(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<InstallationStatus, MonitorError> {
        let (tx, mut rx) = mpsc::channel(16);

        // Take ownership of the monitor updates receiver
        let mut status_updates = self
            .updates
            .take()
            .ok_or(anyhow!("Monitor receiver already taken"))?;

        // Spawn task to forward monitor updates
        let tx_monitor = tx.clone();
        tokio::task::spawn(async move {
            while let Some(update) = status_updates.recv().await {
                let message = match update {
                    MonitorUpdate::Status(status) => Message::StatusUpdate(status),
                    MonitorUpdate::Finished => Message::Finished,
                    MonitorUpdate::Disconnected => Message::Disconnected,
                    MonitorUpdate::Error(e) => Message::Error(e),
                };
                if tx_monitor.send(message).await.is_err() {
                    break;
                }
            }
        });

        // Spawn task to read terminal events
        let tx_terminal = tx.clone();
        let terminal_handle = tokio::task::spawn(async move {
            let mut event_stream = EventStream::new();
            while let Some(event) = event_stream.next().await {
                match event {
                    Ok(event) => {
                        if tx_terminal.send(Message::Terminal(event)).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        // Main event loop
        loop {
            terminal.draw(|f| f.render_widget(&mut self.screen, f.area()))?;

            let message = rx.recv().await.ok_or(MonitorError::Disconnected)?;

            match message {
                Message::StatusUpdate(status) => self.screen.update_status(status),
                Message::Finished => {
                    terminal_handle.abort();
                    return Ok(self.screen.status().clone());
                }
                Message::Disconnected => {
                    terminal_handle.abort();
                    return Err(MonitorError::Disconnected);
                }
                Message::Error(e) => {
                    terminal_handle.abort();
                    return Err(MonitorError::MonitoringError(e));
                }
                Message::Terminal(event) => match self.screen.handle_event(event) {
                    MonitorOutcome::None => {}
                    MonitorOutcome::Answer {
                        question_id,
                        answer,
                    } => {
                        let _ = self.http_client.answer_question(question_id, answer).await;
                    }
                    MonitorOutcome::Quit => {
                        terminal_handle.abort();
                        return Ok(self.screen.status().clone());
                    }
                },
            }
        }
    }
}
