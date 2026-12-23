// Copyright (c) [2025-2026] SUSE LLC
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

//! This module implements a set of utilities for tests.

use std::{collections::HashMap, sync::Arc};

use agama_utils::{
    actor::Handler,
    api::bootloader::{Config, Proposal},
    issue, BoxFuture, Resolvable,
};
use async_trait::async_trait;
use tokio::sync::Mutex;

use crate::{
    client::{BootloaderClient, Error},
    service::Starter,
    Service,
};

#[derive(Default, Clone)]
pub struct TestClientState {
    pub config: Config,
    pub proposal: Option<Proposal>,
    pub kernel_args: HashMap<String, String>,
}

/// Storage test client.
///
/// This client implements a dummy client to replace the original [StorageClient].
///
/// ```
/// use agama_bootloader::{test_utils::TestClient, client::BootloaderClient};
///
/// # tokio_test::block_on(async {
///
/// // get config from client
/// let client = TestClient::new();
///
/// client.get_config().await.unwrap();
/// # });
/// ```
#[derive(Clone)]
pub struct TestClient {
    state: Arc<Mutex<TestClientState>>,
}

impl Default for TestClient {
    fn default() -> Self {
        Self::new()
    }
}

impl TestClient {
    pub fn new() -> Self {
        let state = TestClientState::default();
        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub async fn state(&self) -> TestClientState {
        self.state.lock().await.clone()
    }
}

#[async_trait]
impl BootloaderClient for TestClient {
    async fn get_config(&self) -> Result<Config, Error> {
        let state = self.state.lock().await;
        Ok(state.config.clone())
    }

    async fn get_proposal(&self) -> Result<Option<Proposal>, Error> {
        let state = self.state.lock().await;
        Ok(state.proposal.clone())
    }

    async fn get_system(&self) -> Result<Option<serde_json::Value>, Error> {
        Ok(None)
    }

    async fn get_resolvables(&self) -> Result<Vec<Resolvable>, Error> {
        Ok(vec![])
    }

    async fn get_kernel_arg(&self, id: &str) -> Result<Option<String>, Error> {
        Ok(self.state.lock().await.kernel_args.get(id).cloned())
    }

    async fn set_config(&mut self, config: &Config) -> Result<BoxFuture<Result<(), Error>>, Error> {
        let mut state = self.state.lock().await;
        state.config = config.clone();
        Ok(Box::pin(async { Ok(()) }))
    }

    async fn set_kernel_arg(
        &mut self,
        id: String,
        value: String,
    ) -> Result<BoxFuture<Result<(), Error>>, Error> {
        self.state.lock().await.kernel_args.insert(id, value);
        Ok(Box::pin(async { Ok(()) }))
    }
}

/// Starts a testing storage service.
pub async fn start_service(
    _issues: Handler<issue::Service>,
    dbus: zbus::Connection,
) -> Handler<Service> {
    let client = TestClient::new();
    Starter::new(dbus)
        .with_client(client)
        .start()
        .await
        .expect("Could not start a testing storage service")
}
