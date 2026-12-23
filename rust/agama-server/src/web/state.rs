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

//! Implements the web service state.

use super::config::ServiceConfig;
use agama_utils::api::event;
use axum::http::HeaderValue;
use std::path::PathBuf;

/// Web service state.
///
/// It holds the service configuration, the current D-Bus connection and a channel to send events.
#[derive(Clone)]
pub struct ServiceState {
    pub config: ServiceConfig,
    pub events: event::Sender,
    pub public_dir: PathBuf,
    /// Extra origin allowed to open the WebSockets, besides the server's own
    /// (the value given to `--enable-cors`). The wildcard (`*`) allows any
    /// origin only when the token is sent explicitly, not in the cookie.
    pub cors_origin: Option<HeaderValue>,
}
