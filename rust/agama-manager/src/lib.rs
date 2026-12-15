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

pub(crate) mod actions;
pub mod service;
pub use service::Service;

pub mod message;

pub mod hardware;
pub mod ipmi;

pub use agama_access as access;
pub use agama_bootloader as bootloader;
pub use agama_files as files;
pub use agama_hostname as hostname;
pub use agama_iscsi as iscsi;
pub use agama_l10n as l10n;
pub use agama_network as network;
pub use agama_ntp as ntp;
pub use agama_proxy as proxy;
pub use agama_s390 as s390;
pub use agama_security as security;
pub use agama_software as software;
pub use agama_storage as storage;
pub use agama_users as users;

pub(crate) mod checks;
pub(crate) mod task_manager;

pub mod test_utils;

#[cfg(test)]
mod test {
    use crate::{
        bootloader, message,
        service::{Error, Service},
        test_utils::{self, TestServices},
    };
    use agama_utils::{
        actor::Handler,
        api::{
            l10n,
            software::{self, PatternsConfig, ProductConfig},
            Config, Event,
        },
        test,
    };
    use std::{path::PathBuf, time::Duration};
    use test_context::{test_context, AsyncTestContext};
    use tokio::sync::broadcast::{self, error::RecvError};

    /// Waits until the task with the given name finishes.
    ///
    /// Configuration tasks run in the background, so tests must subscribe to the events
    /// (see [Context::subscribe]) *before* applying the configuration and then wait for the
    /// tasks they depend on. It panics if the task does not finish in a reasonable time.
    async fn wait_for_task(events: &mut broadcast::Receiver<Event>, name: &str) {
        let wait = async {
            loop {
                match events.recv().await {
                    Ok(Event::TaskFinished { task, .. }) if task.name == name => return,
                    Ok(_) | Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => panic!("The events channel was closed"),
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), wait)
            .await
            .unwrap_or_else(|_| panic!("Timeout waiting for the task '{name}' to finish"));
    }

    async fn select_product(handler: &Handler<Service>) -> Result<(), Error> {
        let software = software::Config {
            product: Some(ProductConfig {
                id: Some("SLES".to_string()),
                mode: Some("standard".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let input_config = Config {
            software: Some(software),
            ..Default::default()
        };

        handler
            .call(message::SetConfig::new(input_config.clone()))
            .await?;
        Ok(())
    }

    struct Context {
        handler: Handler<Service>,
        services: TestServices,
        events: broadcast::Sender<Event>,
    }

    impl Context {
        /// Subscribes to the events. Do it before applying the configuration.
        fn subscribe(&self) -> broadcast::Receiver<Event> {
            self.events.subscribe()
        }
    }

    impl AsyncTestContext for Context {
        async fn setup() -> Context {
            let share_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test/share");
            std::env::set_var("AGAMA_SHARE_DIR", share_dir.display().to_string());

            let (events_tx, mut events_rx) = broadcast::channel::<Event>(256);
            let dbus = test::dbus::connection().await.unwrap();

            tokio::spawn(async move {
                while let Ok(event) = events_rx.recv().await {
                    println!("{:?}", event);
                }
            });

            let services = test_utils::start_services(events_tx.clone(), dbus).await;
            Context {
                handler: services.manager.clone(),
                services,
                events: events_tx,
            }
        }
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_update_config(ctx: &mut Context) -> Result<(), Error> {
        let software = software::Config {
            product: Some(ProductConfig {
                id: Some("SLES".to_string()),
                mode: Some("standard".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let input_config = Config {
            software: Some(software),
            l10n: Some(l10n::Config {
                locale: Some("es_ES.UTF-8".to_string()),
                keymap: Some("es".to_string()),
                timezone: Some("Atlantic/Canary".to_string()),
            }),
            ..Default::default()
        };

        let mut events = ctx.subscribe();
        ctx.handler
            .call(message::SetConfig::new(input_config.clone()))
            .await?;
        wait_for_task(&mut events, "l10n_config").await;

        let config = ctx.handler.call(message::GetConfig).await?;
        assert_eq!(input_config.l10n.unwrap(), config.l10n.unwrap());

        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_patch_config(ctx: &mut Context) -> Result<(), Error> {
        select_product(&ctx.handler).await?;

        let input_config = Config {
            l10n: Some(l10n::Config {
                keymap: Some("es".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let mut events = ctx.subscribe();
        ctx.handler
            .call(message::UpdateConfig::new(input_config.clone()))
            .await?;
        wait_for_task(&mut events, "l10n_config").await;

        let config = ctx.handler.call(message::GetConfig).await?;

        assert_eq!(input_config.l10n.unwrap(), config.l10n.unwrap());

        let extended_config = ctx.handler.call(message::GetExtendedConfig).await?;
        let l10n_config = extended_config.l10n.unwrap();

        assert!(l10n_config.locale.is_some());
        assert!(l10n_config.keymap.is_some());
        assert!(l10n_config.timezone.is_some());

        Ok(())
    }

    async fn lsm_kernel_arg(ctx: &mut Context, patterns: &[&str]) -> Result<String, Error> {
        // Selecting the product also runs the LSM task (the product preselects SELinux). Wait for
        // it, so its event is not confused with the one from the configuration below.
        let mut events = ctx.subscribe();
        select_product(&ctx.handler).await?;
        wait_for_task(&mut events, "lsm_config").await;

        let mut events = ctx.subscribe();
        let config = Config {
            software: Some(software::Config {
                software: Some(software::SoftwareConfig {
                    patterns: Some(PatternsConfig::PatternsList(
                        patterns.iter().map(|p| p.to_string()).collect(),
                    )),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        ctx.handler.call(message::UpdateConfig::new(config)).await?;
        wait_for_task(&mut events, "lsm_config").await;

        let arg = ctx
            .services
            .bootloader
            .call(bootloader::message::GetKernelArg {
                id: "lsm".to_string(),
            })
            .await?;
        Ok(arg.expect("The lsm kernel argument was not set"))
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_lsm_selinux(ctx: &mut Context) -> Result<(), Error> {
        assert_eq!(lsm_kernel_arg(ctx, &["selinux"]).await?, "security=selinux");
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_lsm_apparmor(ctx: &mut Context) -> Result<(), Error> {
        assert_eq!(
            lsm_kernel_arg(ctx, &["apparmor"]).await?,
            "security=apparmor"
        );
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_lsm_none(ctx: &mut Context) -> Result<(), Error> {
        assert_eq!(lsm_kernel_arg(ctx, &["cockpit"]).await?, "security=");
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_lsm_selinux_wins(ctx: &mut Context) -> Result<(), Error> {
        assert_eq!(
            lsm_kernel_arg(ctx, &["apparmor", "selinux"]).await?,
            "security=selinux"
        );
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_get_system(ctx: &mut Context) -> Result<(), Error> {
        let system = ctx.handler.call(message::GetSystem).await?;
        assert!(!system.hostname.hostname.is_empty() || system.hostname.r#static.is_some());
        assert!(!system.l10n.locales.is_empty());
        Ok(())
    }

    #[test_context(Context)]
    #[tokio::test]
    async fn test_get_proposal(ctx: &mut Context) -> Result<(), Error> {
        select_product(&ctx.handler).await?;
        let proposal = ctx.handler.call(message::GetProposal).await?;
        assert!(proposal.is_some());
        Ok(())
    }
}
