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

//! Implements a WebSocket-backed terminal.
//!
//! Every WebSocket connection to this endpoint starts a new shell attached to a
//! pseudo-terminal (pty). The shell runs as the same user as the server
//! (root). There is no session persistence: closing the WebSocket ends the
//! shell, and a new connection always starts a fresh one.
//!
//! ## Wire protocol
//!
//! The WebSocket carries two kinds of frames:
//!
//! * Binary frames carry raw bytes. From the client, they are keystrokes to
//!   send to the shell. From the server, they are the shell's output.
//! * Text frames carry small JSON control messages, each tagged with a
//!   `"type"`. From the client, the only supported message resizes the
//!   terminal: `{"type": "resize", "cols": 80, "rows": 24}`. From the
//!   server, a single message announces that the shell exited, right before
//!   the socket closes: `{"type": "exit", "code": 0}` for a normal exit (any
//!   way the shell ends on its own — `exit`, `exit N`, Ctrl-D), or
//!   `{"type": "killed", "signal": 11}` when it was killed by an unhandled
//!   signal instead (e.g., a crash).

use aide::axum::ApiRouter;
use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    http::{header, uri::Authority, HeaderMap, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
};
use pty_process::{OwnedReadPty, OwnedWritePty};
use serde::{Deserialize, Serialize};
use std::os::unix::process::ExitStatusExt;
use std::str::FromStr;
use tokio::io::AsyncWriteExt;
use tokio::process::Child;
use tokio_stream::StreamExt;
use tokio_util::io::ReaderStream;

/// Number of rows the pty is created with, before the client sends its actual
/// size (see [`ClientMessage::Resize`]).
const DEFAULT_ROWS: u16 = 24;
/// Number of columns the pty is created with, before the client sends its
/// actual size (see [`ClientMessage::Resize`]).
const DEFAULT_COLS: u16 = 80;
/// Shell started for every terminal session.
const SHELL: &str = "bash";
/// `EIO` ("Input/output error"), the errno Linux's pty master returns from a
/// read once its last slave file descriptor has closed, instead of a clean
/// EOF (unlike a pipe). Reported here as `Some(EIO)` from a `std::io::Error`,
/// see [`handle_socket`].
const EIO: i32 = 5;

/// Control message sent by the client.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClientMessage {
    /// Resizes the pty to match the terminal's new size.
    Resize { cols: u16, rows: u16 },
}

/// Control message sent to the client to report that the shell exited.
///
/// Either the shell terminated on its own (`Exit`, whatever the resulting
/// code — `exit`, `exit N`, Ctrl-D all count), or it was killed by an
/// unhandled signal instead (`Killed`: a crash, an out-of-memory kill, an
/// external `kill`, ...). There is no message for the (exceptionally rare)
/// case where the exit status itself could not be determined; see
/// [`handle_socket`].
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ServerMessage {
    /// The shell exited on its own, with this exit code.
    Exit { code: i32 },
    /// The shell was killed by this signal.
    Killed { signal: i32 },
}

/// Returns the axum service exposing the terminal WebSocket at `/ws`.
///
/// * `allowed_origin`: extra origin allowed to open the terminal, besides the
///   server's own (the value given to `--enable-cors`). It must be an origin
///   (scheme, host and optional port): patterns, including the wildcard (`*`),
///   never match.
pub fn terminal_service(allowed_origin: Option<HeaderValue>) -> ApiRouter {
    ApiRouter::new().route(
        "/ws",
        // A closure is used because axum handlers can only take extractors as arguments.
        get(move |headers: HeaderMap, ws: WebSocketUpgrade| async move {
            ws_handler(headers, ws, allowed_origin.as_ref()).await
        }),
    )
}

async fn ws_handler(
    headers: HeaderMap,
    ws: WebSocketUpgrade,
    allowed_origin: Option<&HeaderValue>,
) -> Response {
    // Browsers do not apply the same-origin policy to WebSocket handshakes, so
    // reject cross-origin ones (Cross-Site WebSocket Hijacking).
    if !origin_allowed(&headers, allowed_origin) {
        tracing::warn!("terminal: rejecting a cross-origin WebSocket connection");
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.on_upgrade(handle_socket)
}

/// Checks that the request comes from the same origin as the server, or from
/// the explicitly allowed one (`--enable-cors`).
///
/// Origins are compared by scheme, host and port, filling in the default port
/// of the scheme when missing, so `https://example.com` and
/// `https://example.com:443` are the same origin. The server's own origin is
/// built from the `Host` header and the scheme of the `Origin` (see
/// [`Origin::from_host`]).
///
/// Browsers always send `Origin` on WebSocket handshakes. Non-browser clients
/// (e.g., the CLI) do not, and authenticate with a bearer token instead, so a
/// missing `Origin` is accepted.
///
/// This relies on browsers setting `Origin` on WebSocket handshakes, as
/// required by the WebSocket specification (RFC 6455), and on page scripts not
/// being able to remove or forge it. A non-compliant browser omitting it would
/// bypass this check.
fn origin_allowed(headers: &HeaderMap, allowed_origin: Option<&HeaderValue>) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let Ok(origin) = Origin::try_from(origin) else {
        return false;
    };

    let is_allowed = allowed_origin
        .and_then(|allowed| Origin::try_from(allowed).ok())
        .is_some_and(|allowed| allowed == origin);
    if is_allowed {
        return true;
    }

    headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .and_then(|host| Origin::from_host(&origin.scheme, host).ok())
        .is_some_and(|server| server == origin)
}

/// Error returned when a value is not a valid origin.
#[derive(Debug, PartialEq, Eq)]
struct InvalidOrigin;

/// Scheme, host and port of an origin.
///
/// The scheme is `http` or `https`, and the port is always set: when it is
/// missing, it is the default one of the scheme.
#[derive(Debug, PartialEq, Eq)]
struct Origin {
    scheme: String,
    host: String,
    port: u16,
}

impl Origin {
    /// Builds the origin of a server from the scheme and the authority (host
    /// and optional port) it is reached at, as found in the `Host` header.
    fn from_host(scheme: &str, host: &str) -> Result<Self, InvalidOrigin> {
        let authority: Authority = host.parse().map_err(|_| InvalidOrigin)?;
        Self::new(scheme, &authority)
    }

    fn new(scheme: &str, authority: &Authority) -> Result<Self, InvalidOrigin> {
        let scheme = scheme.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return Err(InvalidOrigin),
        };
        if authority.as_str().contains('@') {
            return Err(InvalidOrigin);
        }
        Ok(Self {
            host: authority.host().to_ascii_lowercase(),
            port: authority.port_u16().unwrap_or(default_port),
            scheme,
        })
    }
}

impl FromStr for Origin {
    type Err = InvalidOrigin;

    /// Parses an origin (e.g., `https://example.com:8443`).
    ///
    /// Anything else than scheme, host and port (user info, a path, a query)
    /// makes it invalid, as does a pattern like `*.example.com`.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let uri: Uri = value.parse().map_err(|_| InvalidOrigin)?;
        if uri.path() != "/" || uri.query().is_some() {
            return Err(InvalidOrigin);
        }
        match (uri.scheme_str(), uri.authority()) {
            (Some(scheme), Some(authority)) => Self::new(scheme, authority),
            _ => Err(InvalidOrigin),
        }
    }
}

impl TryFrom<&HeaderValue> for Origin {
    type Error = InvalidOrigin;

    fn try_from(value: &HeaderValue) -> Result<Self, Self::Error> {
        value.to_str().map_err(|_| InvalidOrigin)?.parse()
    }
}

/// Starts a shell attached to a new pty.
///
/// The pty is created with a default size; the client is expected to send a
/// [`ClientMessage::Resize`] as soon as it knows its actual size.
fn spawn_shell() -> pty_process::Result<(OwnedReadPty, OwnedWritePty, Child)> {
    let (pty, pts) = pty_process::open()?;
    pty.resize(pty_process::Size::new(DEFAULT_ROWS, DEFAULT_COLS))?;

    let mut command = pty_process::Command::new(SHELL).env("TERM", "xterm-256color");
    // Start in the shell owner's home directory (root's, in practice, since
    // the server runs as root). Fall back to the server's own working
    // directory when it is not set.
    if let Some(home) = std::env::var_os("HOME") {
        command = command.current_dir(home);
    }

    let child = command.spawn(pts)?;
    let (pty_read, pty_write) = pty.into_split();
    Ok((pty_read, pty_write, child))
}

/// Drives a single terminal session for the lifetime of the given socket.
async fn handle_socket(mut socket: WebSocket) {
    tracing::info!("terminal: starting a new session");

    let (pty_read, mut pty_write, mut child) = match spawn_shell() {
        Ok(parts) => parts,
        Err(error) => {
            tracing::warn!("terminal: failed to start the shell: {error}");
            let _ = socket.send(Message::Close(None)).await;
            return;
        }
    };

    let mut output = ReaderStream::new(pty_read);
    // Once the pty read side is done (clean EOF or EIO, see below), stop
    // polling it: it would otherwise stay immediately "ready" forever,
    // starving the other branches in the loop below.
    let mut pty_open = true;

    loop {
        tokio::select! {
            // Messages coming from the browser.
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Binary(bytes))) => {
                        if let Err(error) = pty_write.write_all(&bytes).await {
                            tracing::warn!("terminal: failed to write to the pty: {error}");
                            break;
                        }
                    }
                    Some(Ok(Message::Text(text))) => {
                        handle_control_message(&text, &pty_write);
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        tracing::info!("terminal: the client closed the connection");
                        break;
                    }
                    Some(Ok(_)) => {
                        // Ping/Pong frames are handled by axum; nothing to do.
                    }
                    Some(Err(error)) => {
                        tracing::warn!("terminal: websocket error: {error}");
                        break;
                    }
                }
            }

            // Output coming from the shell.
            chunk = output.next(), if pty_open => {
                match chunk {
                    Some(Ok(bytes)) => {
                        if socket.send(Message::Binary(bytes)).await.is_err() {
                            // The client is gone; the loop will exit through
                            // recv() on the next iteration too, but there is
                            // no point in waiting for that.
                            break;
                        }
                    }
                    Some(Err(error)) if error.raw_os_error() == Some(EIO) => {
                        // Expected: on Linux, the pty master's read returns
                        // EIO (not a clean EOF) once the shell's side has
                        // closed. Nothing left to read; wait for the
                        // child.wait() branch below to report the exit.
                        pty_open = false;
                    }
                    Some(Err(error)) => {
                        tracing::warn!("terminal: failed to read from the pty: {error}");
                        break;
                    }
                    None => {
                        // Clean EOF (e.g., on non-Linux platforms): same as
                        // the EIO case above.
                        pty_open = false;
                    }
                }
            }

            // The shell process itself.
            status = child.wait() => {
                let status = match status {
                    Ok(status) => status,
                    Err(error) => {
                        // Exceptionally rare, and does not tell us anything
                        // about how the shell ended: same treatment as the
                        // other fatal errors above, no exit message. The
                        // client sees a plain dropped connection instead,
                        // which is a more honest description of "we don't
                        // actually know what happened" than a fabricated one.
                        tracing::warn!("terminal: failed to wait for the shell: {error}");
                        break;
                    }
                };
                let message = match status.signal() {
                    Some(signal) => ServerMessage::Killed { signal },
                    // `code()` is only `None` when `signal()` is `Some`; the
                    // fallback below is unreachable in practice.
                    None => ServerMessage::Exit { code: status.code().unwrap_or(-1) },
                };
                tracing::info!("terminal: the shell exited ({message:?})");
                if let Ok(json) = serde_json::to_string(&message) {
                    let _ = socket.send(Message::Text(json.into())).await;
                }
                let _ = socket.send(Message::Close(None)).await;
                break;
            }
        }
    }

    // Do not leave an orphaned shell behind (e.g., when the client just drops
    // the connection instead of closing it cleanly).
    let _ = child.start_kill();
    let _ = child.wait().await;

    tracing::info!("terminal: session ended");
}

/// Parses and applies a control message received from the client.
///
/// Invalid or unknown messages are logged and ignored: they must not end the
/// session.
fn handle_control_message(text: &str, pty_write: &OwnedWritePty) {
    match serde_json::from_str::<ClientMessage>(text) {
        Ok(ClientMessage::Resize { cols, rows }) => {
            if let Err(error) = pty_write.resize(pty_process::Size::new(rows, cols)) {
                tracing::warn!("terminal: failed to resize the pty: {error}");
            }
        }
        Err(error) => {
            tracing::warn!("terminal: ignoring an invalid control message: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(origin: Option<&str>, host: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, origin.parse().unwrap());
        }
        if let Some(host) = host {
            headers.insert(header::HOST, host.parse().unwrap());
        }
        headers
    }

    fn allowed(origin: &str, host: &str, cors: Option<&str>) -> bool {
        let cors = cors.map(|c| HeaderValue::from_str(c).unwrap());
        origin_allowed(&headers(Some(origin), Some(host)), cors.as_ref())
    }

    #[test]
    fn test_no_origin_is_allowed() {
        assert!(origin_allowed(&headers(None, Some("localhost:3000")), None));
    }

    #[test]
    fn test_same_origin() {
        assert!(allowed("http://localhost:3000", "localhost:3000", None));
        assert!(allowed("http://LocalHost:3000", "localhost:3000", None));
    }

    #[test]
    fn test_same_origin_with_default_ports() {
        assert!(allowed("https://example.com", "example.com", None));
        assert!(allowed("https://example.com:443", "example.com", None));
        assert!(allowed("https://example.com", "example.com:443", None));
        assert!(allowed("http://example.com:80", "example.com", None));
    }

    #[test]
    fn test_different_port() {
        assert!(!allowed("http://localhost:8080", "localhost:3000", None));
        assert!(!allowed("http://example.com", "example.com:3000", None));
        assert!(!allowed("https://example.com", "example.com:80", None));
    }

    #[test]
    fn test_different_scheme_or_host() {
        assert!(!allowed("http://example.com:443", "example.com", None));
        assert!(!allowed("http://evil.example", "example.com", None));
    }

    #[test]
    fn test_invalid_origin() {
        assert!(!allowed("null", "example.com", None));
        assert!(!allowed("file://example.com", "example.com", None));
        assert!(!allowed("http://user@example.com", "example.com", None));
        assert!(!allowed("http://example.com/path", "example.com", None));
    }

    #[test]
    fn test_ipv6_origin() {
        assert!(allowed("http://[::1]:3000", "[::1]:3000", None));
        assert!(!allowed("http://[::1]:8080", "[::1]:3000", None));
    }

    #[test]
    fn test_from_host() {
        let origin = Origin::from_host("HTTPS", "Example.com").unwrap();
        assert_eq!("https://example.com:443".parse(), Ok(origin));
        assert!(Origin::from_host("ws", "example.com").is_err());
        assert!(Origin::from_host("http", "example.com/path").is_err());
        assert!(Origin::from_host("http", "user@example.com").is_err());
        assert!(Origin::from_host("http", "").is_err());
    }

    #[test]
    fn test_allowed_origin() {
        let cors = Some("https://app.example.net");
        assert!(allowed("https://app.example.net", "agama:3000", cors));
        assert!(allowed("https://app.example.net:443", "agama:3000", cors));
        assert!(!allowed("https://app.example.net:8443", "agama:3000", cors));
        assert!(!allowed("https://other.example.net", "agama:3000", cors));
    }

    #[test]
    fn test_allowed_origin_normalization() {
        let cors = Some("https://app.example.net:443");
        assert!(allowed("https://app.example.net", "agama:3000", cors));
    }

    #[test]
    fn test_allowed_origin_patterns_do_not_match() {
        for pattern in ["*", "*.example.net", "https://*.example.net"] {
            assert!(!allowed(
                "https://app.example.net",
                "agama:3000",
                Some(pattern)
            ));
        }
    }
}
