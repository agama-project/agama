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

//! Full-screen terminal user interface (`agama tui`).
//!
//! It displays the idle screens (overview, issues, install, etc.) when Agama is waiting for
//! the user, and the monitor whenever Agama is busy or asks a question.

mod app;
mod data;
mod editor;
mod input;
mod inputs;
mod l10n;
mod languages;
mod network;
mod network_config;
mod network_form;
mod pickers;
mod quick_setup;
mod screens;
mod summary;
mod terminal;
mod widgets;
mod workflow;

use agama_lib::{
    http::{BaseHTTPClient, WebSocketClient},
    monitor::Monitor,
};
use anyhow::anyhow;
use tokio::sync::mpsc;

use crate::{
    config::{edit_text, select_editor, validate_text},
    monitor::fetch_products,
    status::StatusReport,
};
use app::{App, AppSettings, Command, Exit, HttpBackend, Message};
use data::UserConfig;
use input::Input;
pub use terminal::ensure_terminal;
use terminal::Tui;

/// Runs the TUI.
///
/// * `http`: HTTP client to communicate with the Agama service.
/// * `ws`: WebSocket client to listen for events.
pub async fn run(http: BaseHTTPClient, ws: WebSocketClient) -> anyhow::Result<()> {
    terminal::ensure_terminal()?;

    let products = fetch_products(&http).await?;
    let (mut updates, status) = Monitor::connect(ws, &http, false).await?;

    let (sender, mut receiver) = mpsc::channel(32);
    let monitor_sender = sender.clone();
    tokio::spawn(async move {
        while let Some(update) = updates.recv().await {
            if monitor_sender.send(Message::Monitor(update)).await.is_err() {
                break;
            }
        }
    });

    // The screen choice depends on whether the localization was configured.
    let l10n_configured = UserConfig::fetch(&http).await?.has_l10n();
    let local = is_local(&http.base_url);
    let remote_addresses = if local {
        vec![]
    } else {
        host_addresses(&http.base_url).await
    };
    let settings = AppSettings {
        local,
        l10n_configured,
        language: languages::initial_language(),
        remote_addresses,
    };

    let backend = HttpBackend { http: http.clone() };
    let mut app = App::new(backend, sender.clone(), status, products, settings);
    if let Some(exit) = app.refresh_screen() {
        return report(exit);
    }
    app.fetch_data();

    let mut tui = terminal::enter()?;
    let mut input = Input::new(sender, Message::Terminal);
    input.start();

    let result = event_loop(&mut app, &mut tui, &mut input, &mut receiver, &http).await;

    input.stop().await;
    terminal::leave(&mut tui)?;
    report(result?)
}

async fn event_loop(
    app: &mut App<HttpBackend>,
    tui: &mut Tui,
    input: &mut Input<Message>,
    receiver: &mut mpsc::Receiver<Message>,
    http: &BaseHTTPClient,
) -> anyhow::Result<Exit> {
    loop {
        tui.draw(|frame| app.draw(frame))?;

        let Some(message) = receiver.recv().await else {
            return Ok(Exit::Disconnected);
        };

        let mut command = app.update(message).await;
        while let Command::Edit(text) = command {
            command = edit(app, tui, input, http, text).await?;
        }
        if let Command::Exit(exit) = command {
            return Ok(exit);
        }
    }
}

/// Edits the configuration with an external editor.
///
/// * `text`: text to edit. If `None`, the current configuration is used.
async fn edit(
    app: &mut App<HttpBackend>,
    tui: &mut Tui,
    input: &mut Input<Message>,
    http: &BaseHTTPClient,
    text: Option<String>,
) -> anyhow::Result<Command> {
    let original: serde_json::Value = match http.get("/config").await {
        Ok(config) => config,
        Err(error) => {
            app.show_edit_error(error);
            return Ok(Command::None);
        }
    };
    let text = match text {
        Some(text) => text,
        None => serde_json::to_string_pretty(&original)?,
    };

    // Give the terminal to the editor: nothing else must read the keyboard meanwhile.
    input.stop().await;
    terminal::suspend(tui)?;
    let editor = select_editor(None);
    let result = tokio::task::block_in_place(|| edit_text(&text, &editor));
    terminal::resume(tui)?;
    input.start();

    let run = editor::classify(&original, result);
    let outcome = editor::finish(run, |text| async move { validate_text(http, &text).await }).await;
    Ok(app.apply_edit(outcome).await)
}

/// Whether the URL points to this machine (as the web UI does, plus IPv6 loopback).
///
/// The keyboard of the installer can only be changed in that case.
fn is_local(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Addresses of the host of the URL (names are resolved; nothing if that fails).
async fn host_addresses(url: &url::Url) -> Vec<std::net::IpAddr> {
    let port = url.port_or_known_default().unwrap_or(443);
    match url.host() {
        Some(url::Host::Ipv4(ip)) => vec![ip.into()],
        Some(url::Host::Ipv6(ip)) => vec![ip.into()],
        Some(url::Host::Domain(domain)) => {
            let lookup = tokio::net::lookup_host((domain, port));
            match tokio::time::timeout(std::time::Duration::from_secs(3), lookup).await {
                Ok(Ok(addresses)) => {
                    let mut ips: Vec<std::net::IpAddr> = addresses.map(|a| a.ip()).collect();
                    ips.dedup();
                    ips
                }
                _ => vec![],
            }
        }
        None => vec![],
    }
}

/// Reports why the TUI finished.
fn report(exit: Exit) -> anyhow::Result<()> {
    match exit {
        Exit::Quit => Ok(()),
        Exit::Finished(status) => {
            println!("{}", StatusReport::new(status));
            Ok(())
        }
        Exit::Disconnected => Err(anyhow!(crate::monitor::MonitorError::Disconnected)),
        // The monitor only reports errors when receiving from the WebSocket fails.
        Exit::Error(error) => Err(anyhow!(
            "{}: {}",
            crate::monitor::MonitorError::Disconnected,
            error
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(url: &str) -> bool {
        is_local(&url::Url::parse(url).unwrap())
    }

    #[tokio::test]
    async fn test_host_addresses() {
        let addresses = |url: &str| {
            let url = url::Url::parse(url).unwrap();
            async move { host_addresses(&url).await }
        };
        assert_eq!(
            addresses("https://192.168.122.10/api/").await,
            ["192.168.122.10".parse::<std::net::IpAddr>().unwrap()]
        );
        assert_eq!(
            addresses("http://[fd00::10]:8080/api/").await,
            ["fd00::10".parse::<std::net::IpAddr>().unwrap()]
        );
        assert!(addresses("http://localhost/api/")
            .await
            .iter()
            .all(|ip| ip.is_loopback()));
    }

    #[test]
    fn test_is_local() {
        assert!(local("http://localhost/api/"));
        assert!(local("https://127.0.0.1/api/"));
        assert!(local("http://127.1.2.3:8080/api/"));
        assert!(local("http://[::1]/api/"));
        assert!(!local("https://192.168.1.10/api/"));
        assert!(!local("https://agama.example.net/api/"));
        assert!(!local("http://[fe80::1]/api/"));
    }
}
