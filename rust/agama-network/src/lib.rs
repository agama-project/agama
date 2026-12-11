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

//! Network configuration service for Agama
//!
//! This library implements the network configuration service for Agama.

pub mod adapter;
pub mod error;
pub mod message;
pub mod model;
mod nm;
pub mod problems;
mod service;
pub mod types;

pub use adapter::{Adapter, NetworkAdapterError};
pub use model::NetworkState;
pub use nm::NetworkManagerAdapter;
pub use service::{NetworkSystemError, Service, Starter};

pub mod test_utils;

#[cfg(test)]
mod tests {
    use crate::{
        message,
        model::{Connection, GeneralState},
        problems,
        test_utils::{stacked_connections, TestAdapter},
        types::{Config, ConnectionState, Device, ProblemClass},
        NetworkState, Service, Starter,
    };
    use agama_utils::{
        actor::Handler,
        api::{
            event::{self, Event},
            network::DeviceType,
            scope::Scope,
        },
        progress,
    };
    use test_context::{test_context, AsyncTestContext};
    use tokio::sync::broadcast;

    struct Context {
        events_rx: event::Receiver,
        adapter: TestAdapter,
        handler: Handler<Service>,
    }

    impl AsyncTestContext for Context {
        async fn setup() -> Context {
            let (events_tx, events_rx) = broadcast::channel::<Event>(16);
            let progress = progress::Service::starter(events_tx.clone()).start();
            let adapter = TestAdapter::default();

            let handler = Starter::new(events_tx, progress)
                .with_adapter(adapter.clone())
                .start()
                .await
                .expect("Could not start the network service");

            let mut context = Self {
                events_rx,
                adapter,
                handler,
            };
            // Discard the events emitted when applying the default configuration on start.
            context.network_events();
            context
        }
    }

    impl Context {
        /// Returns the network events emitted since the last call, ignoring any other event.
        fn network_events(&mut self) -> Vec<&'static str> {
            let mut events = vec![];
            while let Ok(event) = self.events_rx.try_recv() {
                match event {
                    Event::ConfigChanged {
                        scope: Scope::Network,
                    } => events.push("ConfigChanged"),
                    Event::ProposalChanged {
                        scope: Scope::Network,
                    } => events.push("ProposalChanged"),
                    Event::SystemChanged {
                        scope: Scope::Network,
                    } => events.push("SystemChanged"),
                    _ => {}
                }
            }
            events
        }
    }

    fn stacked_config() -> Config {
        let state = NetworkState::new(
            None,
            GeneralState::default(),
            vec![],
            vec![],
            stacked_connections(),
        );
        state.try_into().unwrap()
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_set_config(ctx: &mut Context) -> Result<(), Box<dyn std::error::Error>> {
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        assert_eq!(
            ctx.network_events(),
            ["ConfigChanged", "ProposalChanged", "SystemChanged"]
        );

        let config = ctx.handler.call(message::GetConfig).await?;
        let connections = config.connections.unwrap().flatten();
        let mut ids: Vec<&str> = connections.iter().map(|c| c.common.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["bond0", "br0", "br0.100", "eth0", "eth1"]);

        let system = ctx.handler.call(message::GetSystem).await?;
        let roots: Vec<&str> = system
            .connections
            .0
            .iter()
            .map(|c| c.common.id.as_str())
            .collect();
        assert_eq!(roots, ["br0", "br0.100"]);
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_update_device(ctx: &mut Context) -> Result<(), Box<dyn std::error::Error>> {
        let mut device = Device {
            name: "eth0".to_string(),
            ..Default::default()
        };
        ctx.handler
            .call(message::AddDevice {
                device: device.clone(),
            })
            .await?;
        assert_eq!(ctx.network_events(), ["SystemChanged"]);

        // An unchanged device is not reported.
        ctx.handler
            .call(message::UpdateDevice {
                name: "eth0".to_string(),
                device: device.clone(),
            })
            .await?;
        assert!(ctx.network_events().is_empty());

        device.speed = Some(1000);
        ctx.handler
            .call(message::UpdateDevice {
                name: "eth0".to_string(),
                device,
            })
            .await?;
        assert_eq!(ctx.network_events(), ["SystemChanged"]);
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_new_connection(ctx: &mut Context) -> Result<(), Box<dyn std::error::Error>> {
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        ctx.network_events();

        // A known connection is skipped.
        let eth0 = stacked_connections().remove(0);
        ctx.handler
            .call(message::NewConnection { connection: eth0 })
            .await?;
        assert!(ctx.network_events().is_empty());

        // NetworkManager adds a connection.
        let eth2 = Connection::new("eth2".to_string(), DeviceType::Ethernet);
        let mut state = ctx.adapter.state();
        state.connections.push(eth2.clone());
        ctx.adapter.set_state(state);

        ctx.handler
            .call(message::NewConnection { connection: eth2 })
            .await?;
        assert_eq!(ctx.network_events(), ["ProposalChanged", "SystemChanged"]);

        let system = ctx.handler.call(message::GetSystem).await?;
        assert!(system.connections.0.iter().any(|c| c.common.id == "eth2"));
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_report_apply_problems(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let eth0 = stacked_connections().remove(0);
        ctx.adapter
            .set_problems(vec![problems::activation_failed(&eth0, None)]);

        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;

        let system = ctx.handler.call(message::GetSystem).await?;
        let [problem] = system.problems.as_slice() else {
            panic!("expected one problem, got {:?}", system.problems);
        };
        assert_eq!(problem.class, ProblemClass::ActivationFailed);
        assert_eq!(problem.connection.as_deref(), Some("eth0"));
        assert_eq!(problem.device.as_deref(), Some("eth0"));

        // An apply that leaves eth0 alone cannot tell whether it is fine now, so it is kept.
        ctx.adapter.set_problems(vec![]);
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        let system = ctx.handler.call(message::GetSystem).await?;
        let classes: Vec<_> = system.problems.iter().map(|p| p.class).collect();
        assert_eq!(classes, [ProblemClass::ActivationFailed]);

        // A rejected configuration does not touch the network, so it is still there too.
        let rejected: Config = serde_json::from_value(serde_json::json!({
            "connections": [{ "id": "eth9" }, { "id": "eth9" }]
        }))?;
        let _ = ctx.handler.call(message::SetConfig::new(rejected)).await;
        let system = ctx.handler.call(message::GetSystem).await?;
        let classes: Vec<_> = system.problems.iter().map(|p| p.class).collect();
        assert_eq!(
            classes,
            [ProblemClass::ActivationFailed, ProblemClass::ConfigRejected]
        );

        // The rejection only concerns that attempt.
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        let system = ctx.handler.call(message::GetSystem).await?;
        let classes: Vec<_> = system.problems.iter().map(|p| p.class).collect();
        assert_eq!(classes, [ProblemClass::ActivationFailed]);
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_keep_problems_when_applying_what_the_system_reports(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let eth0 = stacked_connections().remove(0);
        ctx.adapter
            .set_problems(vec![problems::activation_failed(&eth0, None)]);
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;

        // A client that changes something else sends back the configuration it got, in which
        // the connections that are not active (e.g. the one that failed) are down.
        let mut connections = stacked_connections();
        connections.iter_mut().for_each(|c| c.set_down());
        let state = NetworkState::new(None, GeneralState::default(), vec![], vec![], connections);
        let config: Config = state.try_into().unwrap();
        ctx.adapter.set_problems(vec![]);
        ctx.handler.call(message::SetConfig::new(config)).await?;

        let system = ctx.handler.call(message::GetSystem).await?;
        let classes: Vec<_> = system.problems.iter().map(|p| p.class).collect();
        assert_eq!(classes, [ProblemClass::ActivationFailed]);
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_report_rejected_config(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let config: Config = serde_json::from_value(serde_json::json!({
            "connections": [{ "id": "eth0" }, { "id": "eth0" }]
        }))?;

        let result = ctx.handler.call(message::SetConfig::new(config)).await;
        assert!(result.is_err());
        assert_eq!(ctx.network_events(), ["SystemChanged"]);

        let system = ctx.handler.call(message::GetSystem).await?;
        let [problem] = system.problems.as_slice() else {
            panic!("expected one problem, got {:?}", system.problems);
        };
        assert_eq!(problem.class, ProblemClass::ConfigRejected);
        assert_eq!(problem.connection.as_deref(), Some("eth0"));
        assert!(problem.details.is_some());
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_notify_connection_state_change(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        ctx.network_events();
        let uuid = ctx
            .adapter
            .state()
            .connections
            .iter()
            .find(|c| c.id == "eth0")
            .map(|c| c.uuid)
            .expect("eth0 was written");

        // There are no problems, but the clients still need to know about the new state.
        ctx.handler
            .call(message::ChangeConnectionState {
                uuid,
                state: ConnectionState::Activated,
            })
            .await?;
        assert_eq!(ctx.network_events(), ["SystemChanged"]);
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_report_config_not_applied(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        ctx.adapter.fail_writes(true);

        let result = ctx
            .handler
            .call(message::SetConfig::new(stacked_config()))
            .await;
        assert!(result.is_err());
        assert_eq!(ctx.network_events(), ["SystemChanged"]);

        let system = ctx.handler.call(message::GetSystem).await?;
        let [problem] = system.problems.as_slice() else {
            panic!("expected one problem, got {:?}", system.problems);
        };
        assert_eq!(problem.class, ProblemClass::ConfigNotApplied);
        assert!(problem.details.is_some());

        // The next attempt that works replaces it.
        ctx.adapter.fail_writes(false);
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        let system = ctx.handler.call(message::GetSystem).await?;
        assert!(system.problems.is_empty());
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_clear_problems_once_activated(
        ctx: &mut Context,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let eth0 = stacked_connections().remove(0);
        ctx.adapter
            .set_problems(vec![problems::activation_failed(&eth0, None)]);
        ctx.handler
            .call(message::SetConfig::new(stacked_config()))
            .await?;
        ctx.network_events();

        let system = ctx.handler.call(message::GetSystem).await?;
        assert_eq!(system.problems.len(), 1);
        let uuid = ctx
            .adapter
            .state()
            .connections
            .iter()
            .find(|c| c.id == "eth0")
            .map(|c| c.uuid)
            .expect("eth0 was written");

        ctx.handler
            .call(message::ChangeConnectionState {
                uuid,
                state: ConnectionState::Activated,
            })
            .await?;
        assert_eq!(ctx.network_events(), ["SystemChanged"]);

        let system = ctx.handler.call(message::GetSystem).await?;
        assert!(system.problems.is_empty());
        Ok(())
    }
}
