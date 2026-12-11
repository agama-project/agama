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

//! Tests for authenticating the WebSocket with the `token` query parameter
//! (`GET /api/ws?token=<jwt>`), which browsers need because they cannot set
//! the `Authorization` header when opening a WebSocket.

use agama_lib::auth::AuthToken;
use agama_server::web::{MainServiceBuilder, ServiceConfig};
use aide::axum::ApiRouter;
use axum::{
    body::Body,
    extract::WebSocketUpgrade,
    http::{Method, Request, StatusCode},
    routing::get,
};
use std::path::PathBuf;
use tokio::{net::TcpListener, sync::broadcast::channel, test};
use tokio_tungstenite::{connect_async, tungstenite};
use tower::ServiceExt;

const JWT_SECRET: &str = "ws-auth-test-secret";

fn public_dir() -> PathBuf {
    std::env::current_dir().unwrap().join("public")
}

fn build_router() -> ApiRouter {
    let config = ServiceConfig {
        jwt_secret: JWT_SECRET.to_string(),
        mcp_token: None,
    };
    let (events_tx, _) = channel(16);
    let protected_service = ApiRouter::new()
        .route("/", get(|| async { "OK" }))
        .route("/ws", get(ws_echo));
    // mimics the terminal service, mounted at /api/terminal/ws
    let terminal_service = ApiRouter::new().route("/ws", get(ws_echo));
    MainServiceBuilder::new(events_tx, public_dir())
        .add_service("/protected", protected_service)
        .add_service("/terminal", terminal_service)
        .with_config(config)
        .build()
}

/// A WebSocket handler that accepts the connection and closes it immediately.
async fn ws_echo(ws: WebSocketUpgrade) -> axum::response::Response {
    ws.on_upgrade(|_socket| async {})
}

/// Starts the web service on a random local port and returns its "host:port" address.
async fn start_server() -> String {
    let router: axum::Router = build_router().into();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    addr.to_string()
}

/// Returns the HTTP status of a rejected WebSocket handshake.
fn handshake_status(error: tungstenite::Error) -> StatusCode {
    match error {
        tungstenite::Error::Http(response) => response.status().as_u16().try_into().unwrap(),
        other => panic!("unexpected WebSocket error: {other}"),
    }
}

#[test]
async fn test_ws_with_valid_query_token() {
    let addr = start_server().await;
    let token = AuthToken::generate(JWT_SECRET).unwrap();

    let url = format!("ws://{addr}/api/ws?token={}", token.as_str());
    let (_socket, response) = connect_async(url).await.expect("handshake should succeed");
    assert_eq!(response.status().as_u16(), 101);
}

#[test]
async fn test_ws_with_invalid_query_token() {
    let addr = start_server().await;
    let token = AuthToken::generate("another-secret").unwrap();

    let url = format!("ws://{addr}/api/ws?token={}", token.as_str());
    let error = connect_async(url).await.unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::UNAUTHORIZED);
}

#[test]
async fn test_ws_with_empty_query_token() {
    let addr = start_server().await;

    let error = connect_async(format!("ws://{addr}/api/ws?token="))
        .await
        .unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::UNAUTHORIZED);
}

#[test]
async fn test_ws_without_token() {
    let addr = start_server().await;

    let error = connect_async(format!("ws://{addr}/api/ws"))
        .await
        .unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::UNAUTHORIZED);
}

// Tokens in URLs are accepted only for WebSocket handshakes, not for regular requests.
#[test]
async fn test_query_token_rejected_for_regular_requests() {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    let request = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/protected?token={}", token.as_str()))
        .body(Body::empty())
        .unwrap();

    let response = build_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[test]
async fn test_terminal_ws_with_valid_query_token() {
    let addr = start_server().await;
    let token = AuthToken::generate(JWT_SECRET).unwrap();

    let url = format!("ws://{addr}/api/terminal/ws?token={}", token.as_str());
    let (_socket, response) = connect_async(url).await.expect("handshake should succeed");
    assert_eq!(response.status().as_u16(), 101);
}

// Tokens in URLs are accepted only for the known WebSocket endpoints, not for other
// WebSockets, nor for regular requests pretending to be a WebSocket handshake.
#[test]
async fn test_query_token_rejected_for_other_websockets() {
    let addr = start_server().await;
    let token = AuthToken::generate(JWT_SECRET).unwrap();

    let url = format!("ws://{addr}/api/protected/ws?token={}", token.as_str());
    let error = connect_async(url).await.unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::UNAUTHORIZED);
}

#[test]
async fn test_query_token_rejected_for_spoofed_handshake() {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    let request = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/protected?token={}", token.as_str()))
        .header("Upgrade", "websocket")
        .header("Connection", "Upgrade")
        .body(Body::empty())
        .unwrap();

    let response = build_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
