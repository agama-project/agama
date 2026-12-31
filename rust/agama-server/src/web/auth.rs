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

//! Contains the code to handle access authorization.

use super::state::ServiceState;
use crate::web::error::ProblemDetailsExt;
use agama_lib::auth::{AuthToken, AuthTokenError, TokenClaims};
use agama_utils::api::ProblemDetails;
use axum::{
    extract::{FromRequestParts, OriginalUri, Query},
    http::{header, request, Method},
    response::{IntoResponse, Response},
    RequestPartsExt,
};
use axum_extra::{
    headers::{self, authorization::Bearer},
    TypedHeader,
};
use nonstick::ErrorCode as PamError;
use serde::Deserialize;
use thiserror::Error;

/// Represents an authentication error.
#[derive(Error, Debug)]
pub enum AuthError {
    /// The authentication error is not included in the headers.
    #[error("Missing authentication token")]
    MissingToken,
    /// The authentication error is invalid.
    #[error("Invalid authentication token: {0}")]
    InvalidToken(#[from] AuthTokenError),
    /// The authentication failed (most probably the password is wrong)
    #[error("Authentication via PAM failed: {0}")]
    Failed(#[from] PamError),
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let problem = match self {
            AuthError::MissingToken => {
                ProblemDetails::unauthorized("Authentication token is missing")
            }
            AuthError::InvalidToken(e) => {
                ProblemDetails::unauthorized(format!("Invalid authentication token: {}", e))
            }
            AuthError::Failed(e) => {
                ProblemDetails::unauthorized(format!("Authentication failed: {}", e))
            }
        };
        problem.into_response()
    }
}

/// WebSocket endpoints that accept the authentication token in the `token` query parameter.
///
/// Browsers cannot set custom headers when opening a WebSocket, so these endpoints need
/// another way to pass the token. Any other endpoint ignores the query parameter to limit
/// the exposure of the token in URLs.
const QUERY_TOKEN_PATHS: &[&str] = &["/api/ws", "/api/terminal/ws"];

/// Query parameters that may carry the authentication token.
#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
}

/// Where the authentication token of a request was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenSource {
    /// The `Authorization: Bearer <token>` header.
    Header,
    /// The `token` query parameter.
    Query,
    /// The `agamaToken` cookie.
    Cookie,
}

impl TokenSource {
    /// Whether the client sent the token explicitly.
    ///
    /// Browsers attach the cookie to requests on their own, even to those issued by pages from
    /// other origins, so a request authenticated with the cookie does not prove that the client
    /// knows the token. The header and the query parameter must be set by the client itself.
    pub fn is_explicit(&self) -> bool {
        !matches!(self, TokenSource::Cookie)
    }
}

/// Authentication of a request: the claims of its token and where the token was found.
pub struct Authentication {
    pub claims: TokenClaims,
    pub source: TokenSource,
}

impl FromRequestParts<ServiceState> for Authentication {
    type Rejection = AuthError;

    /// Extracts the token claims from the request.
    ///
    /// The token is looked up in the following places (in order):
    ///
    /// 1. The `Authorization: Bearer <token>` header.
    /// 2. The `token` query parameter, but only for WebSocket handshakes to the
    ///    endpoints listed in [`QUERY_TOKEN_PATHS`], because browsers cannot set
    ///    custom headers when opening a WebSocket (e.g., `GET /api/ws?token=<jwt>`).
    /// 3. The `agamaToken` cookie.
    async fn from_request_parts(
        parts: &mut request::Parts,
        state: &ServiceState,
    ) -> Result<Self, Self::Rejection> {
        let (token, source) = match parts
            .extract::<TypedHeader<headers::Authorization<Bearer>>>()
            .await
        {
            Ok(TypedHeader(headers::Authorization(bearer))) => {
                (bearer.token().to_owned(), TokenSource::Header)
            }
            Err(_) => match query_token(parts) {
                Some(token) => (token, TokenSource::Query),
                None => {
                    let cookie = parts
                        .extract::<TypedHeader<headers::Cookie>>()
                        .await
                        .map_err(|_| AuthError::MissingToken)?;
                    let token = cookie
                        .get("agamaToken")
                        .ok_or(AuthError::MissingToken)?
                        .to_owned();
                    (token, TokenSource::Cookie)
                }
            },
        };

        let token = AuthToken::new(&token);
        let claims = token.claims(&state.config.jwt_secret)?;
        Ok(Self { claims, source })
    }
}

impl FromRequestParts<ServiceState> for TokenClaims {
    type Rejection = AuthError;

    /// Extracts the token claims from the request (see [`Authentication`]).
    async fn from_request_parts(
        parts: &mut request::Parts,
        state: &ServiceState,
    ) -> Result<Self, Self::Rejection> {
        let authentication = Authentication::from_request_parts(parts, state).await?;
        Ok(authentication.claims)
    }
}

/// Returns the token from the `token` query parameter if the request is a WebSocket handshake
/// to one of the [`QUERY_TOKEN_PATHS`].
///
/// Tokens in URLs are only accepted for WebSocket handshakes to limit their exposure.
fn query_token(parts: &request::Parts) -> Option<String> {
    if !is_websocket_handshake(parts) || !accepts_query_token(parts) {
        return None;
    }

    let Query(query) = Query::<TokenQuery>::try_from_uri(&parts.uri).ok()?;
    query.token.filter(|t| !t.is_empty())
}

/// Determines whether the request path accepts the token in the query.
///
/// Nested routers see the path without the nesting prefix (e.g., `/ws` instead of
/// `/api/ws`), so the original URI is used when available.
fn accepts_query_token(parts: &request::Parts) -> bool {
    let path = parts
        .extensions
        .get::<OriginalUri>()
        .map_or(parts.uri.path(), |OriginalUri(uri)| uri.path());
    QUERY_TOKEN_PATHS.contains(&path)
}

/// Determines whether the request is an (HTTP/1.1) WebSocket handshake.
fn is_websocket_handshake(parts: &request::Parts) -> bool {
    parts.method == Method::GET
        && parts
            .headers
            .get(header::UPGRADE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
}
