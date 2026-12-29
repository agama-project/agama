// Copyright (c) [2024] SUSE LLC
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

use super::auth::Authentication;
use super::http::{login, login_from_query, logout, session};
use super::{config::ServiceConfig, state::ServiceState};
use crate::web::error::ProblemDetailsExt;
use agama_utils::api::{event, ProblemDetails};
use aide::axum::ApiRouter;
use axum::extract::{Query, State};
use axum::http::{HeaderValue, Uri};
use axum::middleware::Next;
use axum::{
    body::Body,
    extract::Request,
    middleware,
    response::Response,
    routing::{get, post},
};
use axum_extra::{
    headers::{self, authorization::Bearer},
    TypedHeader,
};
use hyper::header::CACHE_CONTROL;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::{compression::CompressionLayer, services::ServeDir, trace::TraceLayer};
use tracing::span::Id;
use tracing::Span;

/// Builder for Agama main service.
///
/// It is responsible for building an axum service which includes:
///
/// * A static assets directory (`public_dir`).
/// * A websocket at the `/ws` path.
/// * An authentication endpoint at `/auth`.
/// * A 'ping' endpoint at '/ping'.
/// * A number of authenticated services that are added using the `add_service` function.
pub struct MainServiceBuilder {
    config: ServiceConfig,
    events: event::Sender,
    api_router: ApiRouter<ServiceState>,
    mcp_router: Option<ApiRouter<ServiceState>>,
    public_dir: PathBuf,
    cors_origin: Option<HeaderValue>,
}

impl MainServiceBuilder {
    /// Returns a new service builder.
    ///
    /// * `events`: channel to send events through the WebSocket.
    /// * `public_dir`: path to the public directory.
    pub fn new<P>(events: event::Sender, public_dir: P) -> Self
    where
        P: AsRef<Path>,
    {
        let api_router = ApiRouter::new().route("/ws", get(super::ws::ws_handler));
        let config = ServiceConfig::default();

        Self {
            events,
            api_router,
            mcp_router: None,
            config,
            public_dir: PathBuf::from(public_dir.as_ref()),
            cors_origin: None,
        }
    }

    /// Enables CORS using the given value for the `Access-Control-Allow-Origin` header, or
    /// disables it if `None` (the default).
    ///
    /// When enabled, all responses include the `Access-Control-Allow-Origin` header and
    /// preflight requests are answered. Use `*` to allow any origin.
    pub fn with_cors(self, cors_origin: Option<HeaderValue>) -> Self {
        Self {
            cors_origin,
            ..self
        }
    }

    pub fn with_config(self, config: ServiceConfig) -> Self {
        Self { config, ..self }
    }

    /// Add an authenticated service.
    ///
    /// * `path`: Path to mount the service under `/api`.
    /// * `service`: Service to mount on the given `path`.
    pub fn add_service(self, path: &str, service: impl Into<ApiRouter<()>>) -> Self {
        // root nesting is not allowed, so merge instead
        let router = if path == "/" {
            let service: ApiRouter<ServiceState> = service.into().with_state(());
            self.api_router.merge(service)
        } else {
            self.api_router.nest_api_service(path, service)
        };

        Self {
            api_router: router,
            ..self
        }
    }

    /// Mount an MCP service under `/mcp` (protected by authentication middleware).
    ///
    /// * `service`: MCP router to mount.
    pub fn with_mcp_service(mut self, service: impl Into<ApiRouter<()>>) -> Self {
        self.mcp_router = Some(service.into().with_state(()));
        self
    }

    /// Builds the service router.
    pub fn build(self) -> ApiRouter {
        let state = ServiceState {
            config: self.config,
            events: self.events,
            public_dir: self.public_dir.clone(),
            cors_origin: self.cors_origin.clone(),
        };

        let api_router = self
            .api_router
            .route_layer(middleware::from_fn_with_state(
                state.clone(),
                auth_middleware,
            ))
            .route("/ping", get(super::http::ping))
            .route("/auth", post(login).get(session).delete(logout));

        tracing::info!("Serving static files from {}", self.public_dir.display());
        let serve = ServeDir::new(self.public_dir).precompressed_gzip();

        let schema_dir = std::env::var("AGAMA_SCHEMA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                let dev_path = manifest_dir.join("../out/schemas");
                if dev_path.exists() {
                    dev_path
                } else {
                    std::path::PathBuf::from(agama_lib::profile::DEFAULT_SCHEMA_DIR)
                }
            });
        tracing::info!("Serving schemas from {}", schema_dir.display());
        let serve_schemas = ServeDir::new(schema_dir);

        let mut app = ApiRouter::new()
            .route("/login", get(login_from_query))
            .nest("/api", api_router)
            .nest_service("/schemas", serve_schemas);

        if let Some(mcp) = self.mcp_router {
            // /mcp uses isolated mcp_auth_middleware to validate the dedicated MCP token,
            // strictly isolating MCP credentials from the general /api routes.
            let mcp_authenticated = mcp.layer(middleware::from_fn_with_state(
                state.clone(),
                mcp_auth_middleware,
            ));
            app = app.nest("/mcp", mcp_authenticated);
        }

        let app = app
            .fallback_service(serve)
            .route_layer(middleware::from_fn(version_header))
            .layer(
                TraceLayer::new_for_http()
                    // Do not log the query if it contains the authentication token
                    // (e.g., `/api/ws?token=...` or `/login?token=...`).
                    .make_span_with(|request: &Request<Body>| {
                        tracing::debug_span!(
                            "request",
                            method = %request.method(),
                            uri = %loggable_uri(request.uri()),
                            version = ?request.version(),
                        )
                    })
                    .on_request(|request: &Request<Body>, span: &Span| {
                        tracing::info!(
                            "request {}: {} {}",
                            span.id().unwrap_or(Id::from_u64(1)).into_u64(),
                            request.method(),
                            request.uri().path()
                        )
                    })
                    .on_response(
                        |response: &Response<Body>, latency: Duration, span: &Span| {
                            tracing::info!(
                                "response for {}: {} {:?}",
                                span.id().unwrap_or(Id::from_u64(1)).into_u64(),
                                response.status(),
                                latency
                            )
                        },
                    ),
            )
            .layer(CompressionLayer::new().br(true))
            .layer(SetResponseHeaderLayer::if_not_present(
                CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            ));

        // add the CORS layer if a CORS value is set
        let app = if let Some(origin) = self.cors_origin {
            let allow_origin = if origin == "*" {
                AllowOrigin::any()
            } else {
                AllowOrigin::exact(origin)
            };
            // outermost layer, so preflight requests are answered before authentication
            app.layer(
                CorsLayer::new()
                    .allow_origin(allow_origin)
                    .allow_methods(Any)
                    .allow_headers(Any),
            )
        } else {
            app
        };

        app.with_state(state)
    }
}

// Authentication middleware.
//
// 1. Extracts the claims of the authentication token.
// 2. Adds the client ID and the source of the token (see [`TokenSource`]) as extensions to
//    the request.
//
// [`TokenSource`]: super::auth::TokenSource
async fn auth_middleware(auth: Authentication, mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Arc::new(auth.claims.client_id));
    request.extensions_mut().insert(auth.source);
    let response = next.run(request).await;
    response
}

/// Returns the URI to log, omitting the query if it contains the authentication token.
fn loggable_uri(uri: &Uri) -> &str {
    if uri.query().is_none() {
        return uri.path();
    }

    // decode the query the same way the authentication does (e.g., "%74oken" is "token");
    // if it cannot be parsed, play it safe and omit it
    let hide_query = Query::<Vec<(String, String)>>::try_from_uri(uri)
        .map_or(true, |Query(params)| {
            params.iter().any(|(k, _)| k.eq_ignore_ascii_case("token"))
        });

    if hide_query {
        uri.path()
    } else {
        uri.path_and_query().map_or(uri.path(), |pq| pq.as_str())
    }
}

async fn version_header(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert("X-API-Version", HeaderValue::from_str("2").unwrap());
    res
}

/// Dedicated authentication middleware for the /mcp endpoint.
///
/// Validates the request against `ServiceConfig::mcp_token` in constant time using OpenSSL.
/// Any token valid for /mcp is strictly rejected by the general /api routes.
async fn mcp_auth_middleware(
    State(state): State<ServiceState>,
    auth_header: Option<TypedHeader<headers::Authorization<Bearer>>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(TypedHeader(headers::Authorization(bearer))) = auth_header else {
        return ProblemDetails::unauthorized("Bearer token required for MCP authentication")
            .into_response();
    };

    let expected = match &state.config.mcp_token {
        Some(t) if !t.is_empty() => t.as_bytes(),
        _ => {
            return ProblemDetails::unauthorized("MCP authentication is not configured")
                .into_response();
        }
    };

    let token_bytes = bearer.token().as_bytes();
    if token_bytes.len() != expected.len() || !openssl::memcmp::eq(token_bytes, expected) {
        return ProblemDetails::unauthorized("Invalid MCP authentication token").into_response();
    }

    next.run(request).await
}
