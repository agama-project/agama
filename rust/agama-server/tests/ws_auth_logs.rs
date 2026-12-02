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
// To contact SUSE LLC about this file by physical or electronic mail, you may
// find current contact information at www.suse.com.

//! Integration tests for the terminal WebSocket.
//!

//! Checks that the authentication token passed in the URL (`GET /api/ws?token=<jwt>`)
//! does not end up in the request logs.
//!
//! This test lives in its own binary (process): tracing caches the interest of each
//! callsite globally, so tests running in parallel threads without a subscriber could
//! disable the log events this test wants to capture.

use agama_lib::auth::AuthToken;
use agama_server::web::{MainServiceBuilder, ServiceConfig};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use std::{
    io::Write,
    sync::{Arc, Mutex},
};
use tokio::{sync::broadcast::channel, test};
use tower::ServiceExt;

const JWT_SECRET: &str = "ws-auth-test-secret";

/// A `MakeWriter` that collects the log output into a shared buffer.
#[derive(Clone, Default)]
struct LogBuffer(Arc<Mutex<Vec<u8>>>);

impl Write for LogBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogBuffer {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Sends the request to the web service and returns the response status and the log output.
async fn request_logs(request: Request<Body>) -> (StatusCode, String) {
    let logs = LogBuffer::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(logs.clone())
        .finish();
    // the test runs on a current-thread runtime, so a thread-local subscriber is enough
    let _guard = tracing::subscriber::set_default(subscriber);

    let config = ServiceConfig {
        jwt_secret: JWT_SECRET.to_string(),
        mcp_token: None,
    };
    let (events_tx, _) = channel(16);
    let public_dir = std::env::current_dir().unwrap().join("public");
    let router = MainServiceBuilder::new(events_tx, public_dir)
        .with_config(config)
        .build();

    let response = router.oneshot(request).await.unwrap();
    let output = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
    (response.status(), output)
}

/// Builds a WebSocket handshake request for the given URI.
fn ws_request(uri: &str) -> Request<Body> {
    Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header("Host", "localhost")
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
        .body(Body::empty())
        .unwrap()
}

// The token must not end up in the request logs (neither in the messages nor in the span fields).
#[test]
async fn test_query_token_not_logged() {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    // A WebSocket handshake that passes the authentication. As `oneshot` cannot upgrade the
    // connection, the handler answers with "426 Upgrade Required" instead of "401 Unauthorized".
    let request = ws_request(&format!("/api/ws?lang=cs&token={}", token.as_str()));
    let (status, output) = request_logs(request).await;
    assert_eq!(status, StatusCode::UPGRADE_REQUIRED);

    assert!(output.contains("/api/ws"), "request not logged: {output}");
    assert!(!output.contains(token.as_str()), "token logged: {output}");
    assert!(!output.contains("token="), "query logged: {output}");
    assert!(!output.contains("lang=cs"), "query logged: {output}");
}

// A percent-encoded parameter name is decoded by the authentication, so it is not logged either.
#[test]
async fn test_encoded_query_token_not_logged() {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    let request = ws_request(&format!("/api/ws?%74oken={}", token.as_str()));
    let (status, output) = request_logs(request).await;
    assert_eq!(status, StatusCode::UPGRADE_REQUIRED);

    assert!(output.contains("/api/ws"), "request not logged: {output}");
    assert!(!output.contains(token.as_str()), "token logged: {output}");
}

// Queries without the token are logged.
#[test]
async fn test_query_without_token_logged() {
    let request = Request::builder()
        .uri("/api/ping?lang=cs")
        .body(Body::empty())
        .unwrap();
    let (status, output) = request_logs(request).await;
    assert_eq!(status, StatusCode::OK);

    assert!(
        output.contains("/api/ping?lang=cs"),
        "query not logged: {output}"
    );
}
