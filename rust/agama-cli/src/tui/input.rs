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

//! Terminal input reading that can be stopped and restarted.
//!
//! Stopping drops crossterm's event stream, which makes its helper thread stop polling the
//! terminal. That is needed before handing the terminal to another program (e.g., an editor);
//! otherwise both would compete for the keystrokes.

use crossterm::event::{Event, EventStream};
use futures_util::StreamExt;
use tokio::{sync::mpsc, task::JoinHandle};

/// Reads terminal events and forwards them through a channel.
pub struct Input<M: Send + 'static> {
    sender: mpsc::Sender<M>,
    wrap: fn(Event) -> M,
    handle: Option<JoinHandle<()>>,
}

impl<M: Send + 'static> Input<M> {
    /// Creates a new input reader. It does not start reading until [Input::start] is called.
    ///
    /// * `sender`: channel to forward the events.
    /// * `wrap`: function to convert a terminal event into a message.
    pub fn new(sender: mpsc::Sender<M>, wrap: fn(Event) -> M) -> Self {
        Self {
            sender,
            wrap,
            handle: None,
        }
    }

    /// Starts reading terminal events. It does nothing if it is already reading.
    pub fn start(&mut self) {
        if self.handle.is_some() {
            return;
        }

        let sender = self.sender.clone();
        let wrap = self.wrap;
        self.handle = Some(tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(event)) = events.next().await {
                if sender.send(wrap(event)).await.is_err() {
                    break;
                }
            }
        }));
    }

    /// Stops reading terminal events and waits until the reader is gone.
    pub async fn stop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
            let _ = handle.await;
        }
    }
}
