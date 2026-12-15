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

use crate::{
    bootloader, hardware, hostname, iscsi, l10n, network, proxy, s390, security, software, storage,
    Service,
};
use agama_bootloader::test_utils::start_service as start_bootloader_service;
use agama_hostname::test_utils::start_service as start_hostname_service;
use agama_iscsi::test_utils::start_service as start_iscsi_service;
use agama_l10n::test_utils::start_service as start_l10n_service;
use agama_network::test_utils::start_service as start_network_service;
use agama_proxy::test_utils::start_service as start_proxy_service;
use agama_s390::test_utils::start_service as start_s390_service;
use agama_security::test_utils::start_service as start_security_service;
use agama_software::test_utils::start_service as start_software_service;
use agama_storage::test_utils::start_service as start_storage_service;
use agama_utils::{actor::Handler, api::event, issue, progress, question};
use std::path::PathBuf;

/// Handlers of the services started for testing.
///
/// They allow tests to talk to any of the services at any point. Prefer using the manager to
/// change the configuration and use the rest of the handlers to inspect the resulting state.
#[derive(Clone)]
pub struct TestServices {
    pub manager: Handler<Service>,
    pub bootloader: Handler<bootloader::Service>,
    pub hostname: Handler<hostname::Service>,
    pub iscsi: Handler<iscsi::Service>,
    pub l10n: Handler<l10n::Service>,
    pub network: Handler<network::Service>,
    pub proxy: Handler<proxy::Service>,
    pub s390: Handler<s390::Service>,
    // TODO: the software service starts its own security service, so this is not the instance
    // used by the software service. Pass this one to `start_software_service` instead.
    pub security: Handler<security::Service>,
    pub software: Handler<software::Service>,
    pub storage: Handler<storage::Service>,
    pub issues: Handler<issue::Service>,
    pub progress: Handler<progress::Service>,
    pub questions: Handler<question::Service>,
}

/// Starts a testing manager service.
pub async fn start_service(events: event::Sender, dbus: zbus::Connection) -> Handler<Service> {
    start_services(events, dbus).await.manager
}

/// Starts a testing manager service and returns the handlers of all the services.
pub async fn start_services(events: event::Sender, dbus: zbus::Connection) -> TestServices {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test/share");
    let issues = issue::Service::starter(events.clone()).start();
    let questions = question::start(events.clone()).await.unwrap();
    let progress = progress::Service::starter(events.clone()).start();
    let security = start_security_service(questions.clone()).await;
    let storage = start_storage_service(
        events.clone(),
        issues.clone(),
        progress.clone(),
        dbus.clone(),
    )
    .await;
    let iscsi = start_iscsi_service(events.clone(), progress.clone(), dbus.clone()).await;
    let s390 = start_s390_service(
        events.clone(),
        progress.clone(),
        issues.clone(),
        dbus.clone(),
    )
    .await;
    let l10n = start_l10n_service(events.clone(), issues.clone()).await;
    let hostname = start_hostname_service(events.clone(), issues.clone()).await;
    let bootloader = start_bootloader_service(issues.clone(), dbus.clone()).await;
    let network = start_network_service(events.clone(), progress.clone()).await;
    let proxy = start_proxy_service(events.clone()).await;
    let software = start_software_service(
        events.clone(),
        issues.clone(),
        l10n.clone(),
        progress.clone(),
        questions.clone(),
    )
    .await;

    let manager = Service::starter(questions.clone(), events, dbus)
        .with_hostname(hostname.clone())
        .with_l10n(l10n.clone())
        .with_storage(storage.clone())
        .with_iscsi(iscsi.clone())
        .with_s390(s390.clone())
        .with_bootloader(bootloader.clone())
        .with_network(network.clone())
        .with_proxy(proxy.clone())
        .with_security(security.clone())
        .with_software(software.clone())
        .with_hardware(hardware::Registry::new_from_file(
            fixtures.join("lshw.json"),
        ))
        .start()
        .await
        .expect("Could not spawn a testing manager service");

    TestServices {
        manager,
        bootloader,
        hostname,
        iscsi,
        l10n,
        network,
        proxy,
        s390,
        security,
        software,
        storage,
        issues,
        progress,
        questions,
    }
}
