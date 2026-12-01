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

use crate::{
    adapter::Watcher,
    model::{Connection, ConnectionConfig, NetworkState, StateConfig},
    nm::{
        model::NmDeviceState, proxies::StateChangedStream, NetworkManagerClient,
        NetworkManagerWatcher,
    },
    problems,
    types::{ConnectionState, Problem},
    Adapter, NetworkAdapterError,
};
use anyhow::anyhow;
use async_trait::async_trait;
use core::time;
use futures_util::{FutureExt, StreamExt};
use std::{collections::HashSet, thread};
use tokio::time::{sleep, Duration, Instant};
use uuid::Uuid;
use zbus::zvariant::OwnedObjectPath;

use super::error::NmError;

/// An adapter for NetworkManager
pub struct NetworkManagerAdapter<'a> {
    client: NetworkManagerClient<'a>,
    connection: zbus::Connection,
}

impl<'a> NetworkManagerAdapter<'a> {
    /// Returns the adapter for system's NetworkManager.
    pub async fn from_system() -> Result<NetworkManagerAdapter<'a>, NmError> {
        let connection = zbus::Connection::system().await?;
        let client = NetworkManagerClient::new(connection.clone()).await?;

        Ok(Self { client, connection })
    }

    async fn activate_connection(
        &self,
        conn: &Connection,
        path: zbus::zvariant::OwnedObjectPath,
    ) -> Result<OwnedObjectPath, NmError> {
        tracing::info!("Activating connection {}", &conn.id);
        self.client.activate_connection(path).await
    }

    /// Ensures that devices are in a consistent state before activating a connection or
    /// after updating it.
    ///
    /// It disconnects any device that is currently using the connection but is no longer
    /// compatible with it. Also, it disconnects any device that should be used by the
    /// connection (is a target) but is currently using a different one.
    async fn cleanup_devices(&self, conn: &Connection) -> Result<(), NmError> {
        if !conn.is_bound() {
            return Ok(());
        }

        let devices = self.client.devices().await?;
        for device in devices {
            let is_using_this = device.connection.as_ref() == Some(&conn.id);
            let is_target = conn.is_up() && conn.matches_device(&device.name, &device.mac_address);
            let is_compatible = conn.is_compatible(&device.name, &device.mac_address);

            if (is_using_this && !is_compatible)
                || (is_target && !is_using_this && device.connection.is_some())
            {
                tracing::info!(
                    "Disconnecting device {} (currently using {}) because connection {} matches it or is no longer compatible",
                    &device.name,
                    device.connection.as_deref().unwrap_or("nothing"),
                    &conn.id
                );
                self.client.disconnect_device(device.name).await?;
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Adapter for NetworkManagerAdapter<'_> {
    async fn read(&self, config: StateConfig) -> Result<NetworkState, NetworkAdapterError> {
        let general_state = self
            .client
            .general_state()
            .await
            .map_err(|e| NetworkAdapterError::Read(anyhow!(e)))?;

        let mut state = NetworkState::default();

        if config.general_state {
            state.general_state = general_state.clone();
        }

        if config.devices {
            state.devices = self
                .client
                .devices()
                .await
                .map_err(|e| NetworkAdapterError::Read(anyhow!(e)))?;
        }

        if config.connections {
            state.connections = self
                .client
                .connections()
                .await
                .map_err(|e| NetworkAdapterError::Read(anyhow!(e)))?;
        }

        if config.access_points && general_state.wireless_enabled {
            if !config.devices && !config.connections {
                self.client
                    .request_scan()
                    .await
                    .map_err(|e| NetworkAdapterError::Read(anyhow!(e)))?;
                thread::sleep(time::Duration::from_secs(1));
            };
            state.access_points = self
                .client
                .access_points()
                .await
                .map_err(|e| NetworkAdapterError::Read(anyhow!(e)))?;
        }

        Ok(state)
    }

    /// Writes the connections to NetworkManager.
    ///
    /// Internally, it creates an ordered list of connections before processing them. The reason is
    /// that using async recursive functions is giving us some troubles, so we decided to go with a
    /// simpler approach.
    ///
    /// * `network`: network model.
    async fn write(&self, network: &NetworkState) -> Result<Vec<Problem>, NetworkAdapterError> {
        let old_state = self.read(StateConfig::default()).await?;
        let checkpoint = self
            .client
            .create_checkpoint()
            .await
            .map_err(|e| NetworkAdapterError::Checkpoint(anyhow!(e)))?;

        tracing::info!("Updating the general state {:?}", &network.general_state);
        let result = self
            .client
            .update_general_state(&network.general_state)
            .await;

        if let Err(e) = result {
            self.client
                .rollback_checkpoint(&checkpoint.as_ref())
                .await
                .map_err(|e| NetworkAdapterError::Checkpoint(anyhow!(e)))?;

            tracing::error!(
                "Could not update the general state {:?}: {}",
                &network.general_state,
                &e
            );

            return Err(NetworkAdapterError::Write(anyhow!(e)));
        }

        let mut problems = vec![];
        let mut active_paths = vec![];
        for conn in ordered_connections(network) {
            let ctrl = conn
                .controller
                .and_then(|uuid| network.get_connection_by_uuid(uuid));

            /* Consider the connection as removed, whenever the controller connection was removed.
            The model already marks the whole stack when a controller goes away, so this only
            catches a state that was not built by the port resolver. */
            let is_removed = conn.is_removed() || ctrl.is_some_and(|c| c.is_removed());

            if let Some(old_conn) = old_state.get_connection_by_uuid(conn.uuid) {
                if old_conn == conn && !is_removed {
                    tracing::info!(
                        "No change detected for connection {} ({})",
                        conn.id,
                        conn.uuid
                    );
                    continue;
                }
            } else if is_removed {
                tracing::info!(
                    "Connection {} ({}) does not need to be removed",
                    conn.id,
                    conn.uuid
                );
                continue;
            }

            if is_removed {
                tracing::info!("Deleting connection {} ({})", conn.id, conn.uuid);
                if let Err(e) = self.client.remove_connection(conn.uuid).await {
                    tracing::error!("Could not delete the connection {}: {}", conn.id, &e);
                    problems.push(problems::remove_failed(conn, e));
                }
            } else {
                tracing::info!("Updating connection {} ({})", conn.id, conn.uuid);
                let path = match self.client.add_or_update_connection(conn, ctrl).await {
                    Ok(path) => path,
                    Err(e) => {
                        self.client
                            .rollback_checkpoint(&checkpoint.as_ref())
                            .await
                            .map_err(|e| NetworkAdapterError::Checkpoint(anyhow!(e)))?;
                        tracing::error!("Could not process the connection {}: {}", conn.id, &e);

                        return Err(NetworkAdapterError::Write(anyhow!(e)));
                    }
                };

                if let Err(e) = self.cleanup_devices(conn).await {
                    tracing::error!("Failed to cleanup devices for {}: {}", &conn.id, e);
                }

                if conn.is_up() {
                    match self.activate_connection(conn, path).await {
                        Ok(active_path) => {
                            tracing::info!(
                                "Activating connection {} with path {}",
                                &conn.id,
                                &active_path
                            );
                            // Only wait for top-level connections / controllers that hold IP settings.
                            // Ports must not delay apply return (e.g. unplugged backup bond slaves).
                            if conn.controller.is_none() || conn.keeps_ip_config_as_port() {
                                // Subscribed right away, as the reason is only told when the
                                // device fails.
                                let states = self
                                    .client
                                    .device_state_changes(&active_path.as_ref())
                                    .await
                                    .unwrap_or_else(|e| {
                                        tracing::warn!(
                                            "Could not watch the devices of {}: {}",
                                            &conn.id,
                                            e
                                        );
                                        vec![]
                                    });
                                active_paths.push((active_path, conn, states));
                            }
                        }
                        Err(e) => {
                            tracing::error!("Failed to activate connection {}: {}", &conn.id, e);
                            problems.push(activation_problem(conn, &old_state, e));
                        }
                    }
                } else if conn.is_down() {
                    tracing::info!("Deactivating connection {}", &conn.id);
                    if let Err(e) = self.client.deactivate_connection(path).await {
                        tracing::error!("Failed to deactivate connection {}: {}", &conn.id, e);
                        problems.push(problems::deactivation_failed(conn, e));
                    }
                }
            }
        }

        self.client
            .destroy_checkpoint(&checkpoint.as_ref())
            .await
            .map_err(|e| NetworkAdapterError::Checkpoint(anyhow!(e)))?;

        if !active_paths.is_empty() {
            let start = Instant::now();
            let timeout = Duration::from_secs(30);
            while !active_paths.is_empty() && start.elapsed() < timeout {
                let mut i = 0;
                while i < active_paths.len() {
                    let (path, conn, states) = &mut active_paths[i];
                    match self.client.active_connection_state(path).await {
                        // Finished if state is ACTIVATED or DEACTIVATED
                        Ok(ConnectionState::Activated) => {
                            tracing::info!("The connection for {} was activated", &path);
                            active_paths.remove(i);
                        }
                        Ok(ConnectionState::Deactivated) => {
                            // It was asked to come up, so going down means it failed.
                            tracing::info!("The connection for {} was deactivated", &path);
                            problems.push(failure_problem(conn, states, |c| {
                                problems::activation_failed(c, None)
                            }));
                            active_paths.remove(i);
                        }
                        Ok(_) => {
                            i += 1;
                        }
                        Err(e) => {
                            // NetworkManager drops a failed active connection soon, so it is
                            // usually gone by now rather than unreadable.
                            tracing::error!(
                                "Could not get the state of active connection {}: {}",
                                path,
                                e
                            );
                            problems.push(failure_problem(conn, states, |c| {
                                problems::activation_failed(c, Some(e.to_string()))
                            }));
                            active_paths.remove(i);
                        }
                    }
                }
                if !active_paths.is_empty() {
                    sleep(Duration::from_millis(500)).await;
                }
            }

            for (path, conn, mut states) in active_paths {
                tracing::warn!("The connection for {} did not come up in time", &path);
                // It may have failed and be retrying (e.g. NetworkManager asks again for the
                // secrets of a wireless network), so the failure says more than the timeout.
                problems.push(failure_problem(
                    conn,
                    &mut states,
                    problems::activation_timeout,
                ));
            }
        }

        Ok(problems)
    }

    fn watcher(&self) -> Option<Box<dyn Watcher + Send>> {
        Some(Box::new(NetworkManagerWatcher::new(&self.connection)))
    }
}

/// Returns the problem for a connection that could not be activated.
///
/// An Ethernet or wireless connection bound to a device that does not exist gets a problem
/// saying so, as NetworkManager's message names whatever device it checked last. Virtual
/// connections (e.g. bonds or bridges) are left out because they create their device.
///
/// * `conn`: connection that could not be activated.
/// * `state`: network state, including the existing devices.
/// * `error`: error returned by NetworkManager.
fn activation_problem(conn: &Connection, state: &NetworkState, error: impl ToString) -> Problem {
    let physical = matches!(
        conn.config,
        ConnectionConfig::Ethernet | ConnectionConfig::Wireless(_)
    );
    match conn.interface.as_deref() {
        Some(name)
            if physical && !name.is_empty() && !state.devices.iter().any(|d| d.name == name) =>
        {
            problems::device_not_found(conn, name, error.to_string())
        }
        _ => problems::activation_failed(conn, Some(error.to_string())),
    }
}

/// Returns the problem for a connection that failed to come up.
///
/// It tells the reason the device reported, if any, as it says more than the generic problem.
///
/// * `conn`: connection that failed.
/// * `states`: state changes of the devices of the active connection.
/// * `fallback`: builds the problem when the devices did not report a reason.
fn failure_problem(
    conn: &Connection,
    states: &mut [StateChangedStream],
    fallback: impl FnOnce(&Connection) -> Problem,
) -> Problem {
    match last_failure_reason(states) {
        Some(reason) => problems::device_failed(conn, reason),
        None => fallback(conn),
    }
}

/// Returns the reason of the last time a device went to the "failed" state, if any, among the
/// state changes received so far.
///
/// * `states`: state changes of the devices of an active connection.
fn last_failure_reason(states: &mut [StateChangedStream]) -> Option<u32> {
    let mut reason = None;
    for stream in states {
        while let Some(Some(signal)) = stream.next().now_or_never() {
            let Ok(args) = signal.args() else { continue };
            if u8::try_from(args.new_state).map(NmDeviceState::try_from)
                == Ok(Ok(NmDeviceState::Failed))
            {
                reason = Some(args.reason);
            }
        }
    }
    reason
}

/// Returns the connections in the order they should be processed.
///
/// * `network`: network model.
fn ordered_connections(network: &NetworkState) -> Vec<&Connection> {
    let mut conns: Vec<&Connection> = vec![];
    for conn in &network.connections {
        add_ordered_connections(conn, network, &mut conns, &mut HashSet::new());
    }
    conns
}

/// Adds a connection to the list, making sure that its controller comes first.
///
/// * `visited`: connections seen while walking up this chain of controllers. It keeps a loop from
///   blowing the stack, no matter how the state got into that shape.
fn add_ordered_connections<'b>(
    conn: &'b Connection,
    network: &'b NetworkState,
    conns: &mut Vec<&'b Connection>,
    visited: &mut HashSet<Uuid>,
) {
    if !visited.insert(conn.uuid) {
        tracing::error!(
            "The connection {} belongs to a loop of controllers",
            &conn.id
        );
        return;
    }

    if let Some(uuid) = conn.controller {
        if let Some(controller) = network.get_connection_by_uuid(uuid) {
            add_ordered_connections(controller, network, conns, visited);
        } else {
            tracing::error!("Could not find the controller {}", &uuid);
        }
    }

    if !conns.contains(&conn) {
        conns.push(conn);
    }
}

#[cfg(test)]
mod test {
    use super::{activation_problem, ordered_connections};
    use crate::{
        model::{Connection, NetworkState},
        test_utils::stacked_connections,
    };
    use agama_utils::api::network::{Device, DeviceType};

    fn state_with(connections: Vec<Connection>) -> NetworkState {
        NetworkState::new(None, Default::default(), vec![], vec![], connections)
    }

    /// Returns the position of each connection id in the ordered list.
    fn position(ordered: &[&Connection], id: &str) -> usize {
        ordered
            .iter()
            .position(|c| c.id == id)
            .unwrap_or_else(|| panic!("'{id}' is missing from the ordered connections"))
    }

    #[test]
    fn test_a_controller_comes_before_its_ports() {
        let state = state_with(stacked_connections());
        let ordered = ordered_connections(&state);

        assert_eq!(ordered.len(), 5);
        // br0 -> bond0 -> eth0 + eth1, each controller written before the ports that join it.
        assert!(position(&ordered, "br0") < position(&ordered, "bond0"));
        assert!(position(&ordered, "bond0") < position(&ordered, "eth0"));
        assert!(position(&ordered, "bond0") < position(&ordered, "eth1"));
        // The VLAN is not a port, so it only has to be there.
        position(&ordered, "br0.100");
    }

    #[test]
    fn test_a_loop_of_controllers_does_not_overflow_the_stack() {
        let mut first = Connection::new("first".to_string(), DeviceType::Bridge);
        let mut second = Connection::new("second".to_string(), DeviceType::Bridge);
        first.controller = Some(second.uuid);
        second.controller = Some(first.uuid);

        let state = state_with(vec![first, second]);
        let ordered = ordered_connections(&state);

        // The loop is reported and the chain is cut, but both connections are still returned.
        assert_eq!(ordered.len(), 2);
    }

    fn bound_connection(id: &str, device_type: DeviceType, interface: &str) -> Connection {
        let mut conn = Connection::new(id.to_string(), device_type);
        conn.interface = Some(interface.to_string());
        conn
    }

    fn state_with_devices(names: &[&str]) -> NetworkState {
        let devices = names
            .iter()
            .map(|name| Device {
                name: name.to_string(),
                ..Default::default()
            })
            .collect();
        NetworkState::new(None, Default::default(), vec![], devices, vec![])
    }

    const NM_ERROR: &str =
        "No suitable device found for this connection (device br0 not available)";

    #[test]
    fn test_activation_problem_for_a_missing_device() {
        let conn = bound_connection("eth1", DeviceType::Ethernet, "eth1");
        let state = state_with_devices(&["br0", "enp1s0"]);

        let problem = activation_problem(&conn, &state, NM_ERROR);

        assert_eq!(
            problem.class,
            agama_utils::api::network::ProblemClass::ActivationFailed
        );
        assert!(problem.description.contains("device eth1 was not found"));
        assert_eq!(problem.connection.as_deref(), Some("eth1"));
        assert_eq!(problem.device.as_deref(), Some("eth1"));
        assert_eq!(problem.details.as_deref(), Some(NM_ERROR));
    }

    #[test]
    fn test_activation_problem_for_an_existing_device() {
        let conn = bound_connection("eth1", DeviceType::Ethernet, "eth1");
        let state = state_with_devices(&["eth1"]);

        let problem = activation_problem(&conn, &state, NM_ERROR);

        assert!(!problem.description.contains("was not found"));
        assert_eq!(problem.details.as_deref(), Some(NM_ERROR));
    }

    #[test]
    fn test_activation_problem_for_a_virtual_connection() {
        // A bond creates its device, so a missing one says nothing.
        let conn = bound_connection("bond0", DeviceType::Bond, "bond0");
        let state = state_with_devices(&["eth0"]);

        let problem = activation_problem(&conn, &state, NM_ERROR);

        assert!(!problem.description.contains("was not found"));
    }
}
