// Copyright (c) [2025] SUSE LLC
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

use agama_utils::{
    actor::Handler,
    api::{
        event,
        network::{BondMode, DeviceType, Ipv4Method, MacAddress},
    },
    progress,
};
use async_trait::async_trait;
use macaddr::MacAddr6;
use std::{
    str::FromStr,
    sync::{Arc, Mutex},
};

use crate::{
    adapter::Watcher,
    model::{
        BondConfig, BondOptions, BridgeConfig, BridgePortConfig, Connection, ConnectionConfig,
        PortConfig, StateConfig, VlanConfig,
    },
    types::NetworkIssue,
    Adapter, NetworkAdapterError, NetworkState, Service, Starter,
};

/// Network adapter for tests.
///
/// It starts with the default network state and keeps whatever is written to it, without the
/// removed connections, as NetworkManager would. Additionally, it does not have an associated
/// watcher.
///
/// Its clones share the same state, so a test can keep a clone to change the system behind the
/// service, as NetworkManager would.
#[derive(Clone, Default)]
pub struct TestAdapter {
    state: Arc<Mutex<NetworkState>>,
    issues: Arc<Mutex<Vec<NetworkIssue>>>,
    fail_writes: Arc<Mutex<bool>>,
}

impl TestAdapter {
    /// Returns the network state of the system.
    pub fn state(&self) -> NetworkState {
        self.state.lock().unwrap().clone()
    }

    /// Replaces the network state of the system.
    pub fn set_state(&self, state: NetworkState) {
        *self.state.lock().unwrap() = state;
    }

    /// Sets the issues the next writes report, as NetworkManager failing to activate a
    /// connection would.
    pub fn set_issues(&self, issues: Vec<NetworkIssue>) {
        *self.issues.lock().unwrap() = issues;
    }

    /// Makes the next writes fail, as NetworkManager not accepting the configuration would.
    pub fn fail_writes(&self, fail: bool) {
        *self.fail_writes.lock().unwrap() = fail;
    }
}

#[async_trait]
impl Adapter for TestAdapter {
    async fn read(&self, _config: StateConfig) -> Result<NetworkState, NetworkAdapterError> {
        Ok(self.state.lock().unwrap().clone())
    }

    async fn write(
        &self,
        network: &NetworkState,
    ) -> Result<Vec<NetworkIssue>, NetworkAdapterError> {
        if *self.fail_writes.lock().unwrap() {
            return Err(NetworkAdapterError::Write(anyhow::anyhow!("write failed")));
        }
        let mut state = network.clone();
        state.connections.retain(|c| !c.is_removed());
        *self.state.lock().unwrap() = state;
        Ok(self.issues.lock().unwrap().clone())
    }

    fn watcher(&self) -> Option<Box<dyn Watcher + Send>> {
        None
    }
}

/// Builds the stacked connection setup from `autoyast-examples/04-full.xml`.
///
/// ```text
/// eth0 + eth1  ->  bond0  ->  br0  ->  br0.100 (VLAN)
/// ```
///
/// Each connection carries a few settings that are easy to spot in assertions, so the
/// fixture doubles as a check that nothing gets lost while converting back and forth
/// between the internal model and the HTTP API types.
///
/// The connections are returned in dependency order (ports before their controllers).
pub fn stacked_connections() -> Vec<Connection> {
    let mut eth0 = Connection::new("eth0".to_string(), DeviceType::Ethernet);
    eth0.interface = Some("eth0".to_string());
    eth0.mtu = 9000;
    eth0.custom_mac_address =
        MacAddress::MacAddress(MacAddr6::from_str("12:34:56:78:9a:bc").unwrap());
    eth0.firewall_zone = Some("public".to_string());

    let mut eth1 = Connection::new("eth1".to_string(), DeviceType::Ethernet);
    eth1.interface = Some("eth1".to_string());

    let mut bond0 = Connection::new("bond0".to_string(), DeviceType::Bond);
    bond0.interface = Some("bond0".to_string());
    bond0.config = ConnectionConfig::Bond(BondConfig {
        mode: BondMode::LACP,
        options: BondOptions::try_from("miimon=100 lacp_rate=fast").unwrap(),
    });

    let mut br0 = Connection::new("br0".to_string(), DeviceType::Bridge);
    br0.interface = Some("br0".to_string());
    br0.config = ConnectionConfig::Bridge(BridgeConfig {
        stp: Some(true),
        forward_delay: Some(4),
        max_age: Some(20),
        ..Default::default()
    });
    br0.ip_config.method4 = Some(Ipv4Method::Manual);
    br0.ip_config.addresses = vec!["192.168.1.100/24".parse().unwrap()];

    let mut vlan = Connection::new("br0.100".to_string(), DeviceType::Vlan);
    vlan.interface = Some("br0.100".to_string());
    vlan.config = ConnectionConfig::Vlan(VlanConfig {
        parent: "br0".to_string(),
        id: 100,
        ..Default::default()
    });
    vlan.ip_config.method4 = Some(Ipv4Method::Manual);
    vlan.ip_config.addresses = vec!["10.100.0.10/24".parse().unwrap()];

    eth0.controller = Some(bond0.uuid);
    eth1.controller = Some(bond0.uuid);
    bond0.controller = Some(br0.uuid);
    // Settings that bond0 has as a port of br0, as opposed to as a bond.
    bond0.port_config = PortConfig::Bridge(BridgePortConfig {
        priority: Some(32),
        path_cost: Some(100),
    });

    vec![eth0, eth1, bond0, br0, vlan]
}

/// Starts a testing network service.
pub async fn start_service(
    events: event::Sender,
    progress: Handler<progress::Service>,
) -> Handler<Service> {
    let adapter = TestAdapter::default();

    Starter::new(events, progress)
        .with_adapter(adapter)
        .start()
        .await
        .expect("Could not spawn a testing network service")
}
