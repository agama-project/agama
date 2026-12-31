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

//! Checks the origin of WebSocket handshakes.
//!
//! Browsers do not apply the same-origin policy to WebSocket handshakes, and
//! they send the cookies with them, so a page from another origin could open
//! a WebSocket authenticated as the user (Cross-Site WebSocket Hijacking).
//! The WebSocket handlers must reject cross-origin handshakes themselves.

use super::auth::TokenSource;
use axum::http::{header, uri::Authority, HeaderMap, HeaderValue, Uri};
use std::str::FromStr;

/// Checks whether a WebSocket handshake is allowed.
///
/// With the CORS wildcard (`--enable-cors '*'`), the handshake is allowed from any origin
/// when the client sent the token explicitly (the `token` query parameter or the
/// `Authorization` header), as the HTTP API is. Such a client already knows the token, so
/// there is nothing to hijack. Otherwise, i.e., when authenticated with the cookie (which
/// browsers send on their own) or without the wildcard, the origin must be allowed (see
/// [`origin_allowed`]).
///
/// * `headers`: handshake headers.
/// * `allowed_origin`: value given to `--enable-cors`.
/// * `token_source`: where the authentication token was found, if known.
pub(crate) fn handshake_allowed(
    headers: &HeaderMap,
    allowed_origin: Option<&HeaderValue>,
    token_source: Option<TokenSource>,
) -> bool {
    let is_wildcard = allowed_origin.is_some_and(|o| o.as_bytes() == b"*");
    if is_wildcard && token_source.is_some_and(|s| s.is_explicit()) {
        return true;
    }

    origin_allowed(headers, allowed_origin)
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
pub(crate) fn origin_allowed(headers: &HeaderMap, allowed_origin: Option<&HeaderValue>) -> bool {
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

    fn handshake(origin: &str, cors: Option<&str>, source: Option<TokenSource>) -> bool {
        let cors = cors.map(|c| HeaderValue::from_str(c).unwrap());
        let headers = headers(Some(origin), Some("agama:3000"));
        handshake_allowed(&headers, cors.as_ref(), source)
    }

    #[test]
    fn test_handshake_wildcard_with_explicit_token() {
        for source in [TokenSource::Header, TokenSource::Query] {
            assert!(handshake("https://other.example", Some("*"), Some(source)));
            assert!(handshake("null", Some("*"), Some(source)));
        }
    }

    #[test]
    fn test_handshake_wildcard_with_cookie() {
        let source = Some(TokenSource::Cookie);
        assert!(!handshake("https://other.example", Some("*"), source));
        assert!(handshake("http://agama:3000", Some("*"), source));
        assert!(!handshake("https://other.example", Some("*"), None));
    }

    #[test]
    fn test_handshake_without_wildcard() {
        let source = Some(TokenSource::Query);
        assert!(!handshake("https://other.example", None, source));
        assert!(!handshake(
            "https://other.example",
            Some("https://app.example"),
            source
        ));
        assert!(handshake(
            "https://app.example",
            Some("https://app.example"),
            source
        ));
    }
}
