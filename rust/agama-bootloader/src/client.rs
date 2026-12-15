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

//! Implements a client to access Agama's D-Bus API related to Bootloader management.

use crate::storage_client::{self, message};
use agama_utils::{
    actor::Handler,
    api::bootloader::{Config, Proposal},
    BoxFuture, Resolvable,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Errors that can occur when using the Bootloader client.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error(transparent)]
    DBus(#[from] zbus::Error),
    #[error(transparent)]
    InvalidJson(#[from] serde_json::Error),
    #[error(transparent)]
    StorageClient(#[from] storage_client::Error),
}

/// Trait defining the interface for the Bootloader client.
///
/// This trait abstracts the operations available for managing the bootloader configuration
/// via the Agama D-Bus API. For testing purpose it can be replaced by mock object.
#[async_trait]
pub trait BootloaderClient {
    /// Retrieves the current bootloader configuration.
    async fn get_config(&self) -> ClientResult<Config>;
    /// Retrieves the bootloader proposal.
    async fn get_proposal(&self) -> ClientResult<Option<Proposal>>;
    /// Retrieves the bootloader system information.
    async fn get_system(&self) -> ClientResult<Option<serde_json::Value>>;
    /// Retrieves the bootloader resolvables.
    async fn get_resolvables(&self) -> ClientResult<Vec<Resolvable>>;
    /// Sets the bootloader configuration.
    async fn set_config(&mut self, config: &Config) -> ClientResult<BoxFuture<Result<(), Error>>>;
    /// Sets the extra kernel args for given scope.
    ///
    /// * `id`: identifier of the kernel argument so it can be later changed.
    /// * `value`: plaintext value that will be appended to kernel commandline.
    async fn set_kernel_arg(
        &mut self,
        id: String,
        value: String,
    ) -> ClientResult<BoxFuture<Result<(), Error>>>;
    /// Gets the value of an extra kernel arg, if set.
    ///
    /// * `id`: identifier of the kernel argument.
    async fn get_kernel_arg(&self, id: &str) -> ClientResult<Option<String>>;
}

// full config used on dbus which beside public config passes
// also additional internal settings
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FullConfig {
    #[serde(flatten)]
    config: Config,
    kernel_args: HashMap<String, String>,
}

pub type ClientResult<T> = Result<T, Error>;

/// Client to connect to Agama's D-Bus API for Bootloader management.
#[derive(Clone)]
pub struct Client {
    storage_client: Handler<storage_client::Service>,
    // full config, so we can replace only modified part
    full_config: FullConfig,
}

impl Client {
    pub async fn new(storage_client: Handler<storage_client::Service>) -> ClientResult<Client> {
        Ok(Self {
            storage_client,
            full_config: FullConfig::default(),
        })
    }

    async fn send_config(&self) -> ClientResult<BoxFuture<Result<(), Error>>> {
        let full_config = self.full_config.clone();
        tracing::info!("sending bootloader config {:?}", full_config);
        // ignore return value as currently it does not fail and who knows what future brings
        // but it should not be part of result and instead transformed to Issue
        let value = serde_json::to_value(&full_config)?;
        let rx = self
            .storage_client
            .call(message::bootloader::SetConfig::new(value))
            .await?;
        Ok(Box::pin(async move { rx.await.map_err(Error::from) }))
    }
}

#[async_trait]
impl BootloaderClient for Client {
    async fn get_config(&self) -> ClientResult<Config> {
        Ok(self
            .storage_client
            .call(message::bootloader::GetConfig)
            .await?)
    }

    async fn get_proposal(&self) -> ClientResult<Option<Proposal>> {
        Ok(self
            .storage_client
            .call(message::bootloader::GetProposal)
            .await?)
    }

    async fn get_system(&self) -> ClientResult<Option<serde_json::Value>> {
        Ok(self
            .storage_client
            .call(message::bootloader::GetSystem)
            .await?)
    }

    async fn get_resolvables(&self) -> ClientResult<Vec<Resolvable>> {
        Ok(self
            .storage_client
            .call(message::bootloader::GetResolvables)
            .await?)
    }

    async fn set_config(&mut self, config: &Config) -> ClientResult<BoxFuture<Result<(), Error>>> {
        self.full_config.config = config.clone();
        self.send_config().await
    }

    async fn set_kernel_arg(
        &mut self,
        id: String,
        value: String,
    ) -> ClientResult<BoxFuture<Result<(), Error>>> {
        self.full_config.kernel_args.insert(id, value);
        self.send_config().await
    }

    async fn get_kernel_arg(&self, id: &str) -> ClientResult<Option<String>> {
        Ok(self.full_config.kernel_args.get(id).cloned())
    }
}
