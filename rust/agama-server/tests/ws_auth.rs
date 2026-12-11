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
    http::{HeaderValue, Method, Request, StatusCode},
    routing::get,
};
use std::path::PathBuf;
use tokio::{net::TcpListener, sync::broadcast::channel, test};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{self, client::IntoClientRequest},
};
use tower::ServiceExt;

const JWT_SECRET: &str = "ws-auth-test-secret";

fn public_dir() -> PathBuf {
    std::env::current_dir().unwrap().join("public")
}

fn build_router() -> ApiRouter {
    build_router_with_cors(None)
}

fn build_router_with_cors(cors_origin: Option<&str>) -> ApiRouter {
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
        .with_cors(cors_origin.map(|o| HeaderValue::from_str(o).unwrap()))
        .build()
}

/// A WebSocket handler that accepts the connection and closes it immediately.
async fn ws_echo(ws: WebSocketUpgrade) -> axum::response::Response {
    ws.on_upgrade(|_socket| async {})
}

/// Starts the web service on a random local port and returns its "host:port" address.
async fn start_server() -> String {
    start_server_with_cors(None).await
}

/// Starts the web service allowing the given CORS origin and returns its "host:port" address.
async fn start_server_with_cors(cors_origin: Option<&str>) -> String {
    let router: axum::Router = build_router_with_cors(cors_origin).into();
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

/// Opens the `/api/ws` WebSocket with a valid token, sending the given `Origin` header.
async fn connect_with_origin(addr: &str, origin: &str) -> Result<StatusCode, tungstenite::Error> {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    let mut request = format!("ws://{addr}/api/ws?token={}", token.as_str())
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Origin", HeaderValue::from_str(origin).unwrap());
    let (_socket, response) = connect_async(request).await?;
    Ok(response.status().as_u16().try_into().unwrap())
}

#[test]
async fn test_ws_same_origin() {
    let addr = start_server().await;
    let status = connect_with_origin(&addr, &format!("http://{addr}"))
        .await
        .expect("handshake should succeed");
    assert_eq!(status, StatusCode::SWITCHING_PROTOCOLS);
}

// Cross-Site WebSocket Hijacking: a page from another origin must not open the WebSocket.
#[test]
async fn test_ws_cross_origin_rejected() {
    let addr = start_server().await;
    let error = connect_with_origin(&addr, "http://evil.example")
        .await
        .unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::FORBIDDEN);
}

#[test]
async fn test_ws_cors_origin_allowed() {
    let addr = start_server_with_cors(Some("https://app.example.net")).await;
    let status = connect_with_origin(&addr, "https://app.example.net")
        .await
        .expect("handshake should succeed");
    assert_eq!(status, StatusCode::SWITCHING_PROTOCOLS);
}

/// Opens the `/api/ws` WebSocket sending the given `Origin` header and authenticating
/// with a valid token in the `agamaToken` cookie, as a browser does on its own.
async fn connect_with_origin_and_cookie(
    addr: &str,
    origin: &str,
) -> Result<StatusCode, tungstenite::Error> {
    let token = AuthToken::generate(JWT_SECRET).unwrap();
    let mut request = format!("ws://{addr}/api/ws").into_client_request().unwrap();
    let headers = request.headers_mut();
    headers.insert("Origin", HeaderValue::from_str(origin).unwrap());
    let cookie = format!("agamaToken={}", token.as_str());
    headers.insert("Cookie", HeaderValue::from_str(&cookie).unwrap());
    let (_socket, response) = connect_async(request).await?;
    Ok(response.status().as_u16().try_into().unwrap())
}

// With the CORS wildcard, any origin can open the WebSocket sending the token explicitly,
// as it can call the HTTP API with the bearer token.
#[test]
async fn test_ws_cors_wildcard_allows_cross_origin_with_query_token() {
    let addr = start_server_with_cors(Some("*")).await;
    let status = connect_with_origin(&addr, "http://other.example")
        .await
        .expect("handshake should succeed");
    assert_eq!(status, StatusCode::SWITCHING_PROTOCOLS);
}

// The cookie is sent by the browser on its own, so it does not prove the page knows the
// token: the wildcard does not allow other origins (Cross-Site WebSocket Hijacking).
#[test]
async fn test_ws_cors_wildcard_rejects_cross_origin_with_cookie() {
    let addr = start_server_with_cors(Some("*")).await;
    let error = connect_with_origin_and_cookie(&addr, "http://evil.example")
        .await
        .unwrap_err();
    assert_eq!(handshake_status(error), StatusCode::FORBIDDEN);
}

#[test]
async fn test_ws_cors_wildcard_allows_same_origin_with_cookie() {
    let addr = start_server_with_cors(Some("*")).await;
    let status = connect_with_origin_and_cookie(&addr, &format!("http://{addr}"))
        .await
        .expect("handshake should succeed");
    assert_eq!(status, StatusCode::SWITCHING_PROTOCOLS);
}
