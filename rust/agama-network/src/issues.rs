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

//! Issues found while applying the network configuration (see [NetworkIssue]).
//!
//! They let the user know that part of the configuration could not be applied, without blocking
//! the installation as the issues registered in `issue::Service` do.
//!
//! An apply leaves alone the connections that did not change, so it cannot tell whether an
//! earlier issue about them is gone. Instead, an issue about a connection lasts until the
//! connection reaches the state it failed to reach, the connection is gone, or a newer issue
//! about it replaces it (see [merge] and [still_present]). The issues about the configuration as
//! a whole only concern the last attempt to apply it.

use crate::{
    error::NetworkStateError,
    model::{Connection, NetworkState},
    nm::model::NmDeviceStateReason,
    types::{ConnectionState, NetworkIssue, NetworkIssueClass},
    NetworkAdapterError,
};
use gettextrs::gettext;
use i18n_format::i18n_format;

/// Whether the issue only concerns the last attempt to apply the configuration, rather than
/// being about the state of a connection.
///
/// That is the case of the issues about the configuration as a whole and of the removal
/// ones: a connection that could not be removed is tried again by every attempt, which reports
/// it again if it still fails, and nothing else tells that the connection is not to be removed.
fn is_about_config(issue: &NetworkIssue) -> bool {
    issue.connection.is_none()
        || matches!(
            issue.class,
            NetworkIssueClass::ConfigRejected
                | NetworkIssueClass::ConfigNotApplied
                | NetworkIssueClass::RemoveFailed
        )
}

/// Whether two issues are about the same operation on the same connection, so the newer one
/// supersedes the older one.
///
/// An activation failure and an activation timeout are the same operation, but a deactivation
/// failure is not replaced by an activation attempt.
fn supersedes(new: &NetworkIssue, old: &NetworkIssue) -> bool {
    use NetworkIssueClass::*;
    let family = |class| match class {
        ActivationFailed | ActivationTimeout => 0,
        DeactivationFailed => 1,
        RemoveFailed => 2,
        ConfigRejected | ConfigNotApplied => 3,
    };
    new.connection == old.connection && family(new.class) == family(old.class)
}

/// Whether an issue about a connection still holds in the given state.
///
/// * `issue`: issue about a connection.
/// * `state`: current network state.
fn holds(issue: &NetworkIssue, state: &NetworkState) -> bool {
    let Some(conn) = issue
        .connection
        .as_deref()
        .and_then(|id| state.get_connection(id))
    else {
        return false;
    };
    match issue.class {
        NetworkIssueClass::DeactivationFailed => conn.state != ConnectionState::Deactivated,
        NetworkIssueClass::ActivationFailed | NetworkIssueClass::ActivationTimeout => {
            conn.state != ConnectionState::Activated
        }
        // Issues about the configuration are handled by `is_about_config`.
        NetworkIssueClass::ConfigRejected
        | NetworkIssueClass::ConfigNotApplied
        | NetworkIssueClass::RemoveFailed => false,
    }
}

/// Returns the issues that are still present in the given state, e.g. after a connection came
/// up.
///
/// * `issues`: current issues.
/// * `state`: current network state.
pub fn still_present(issues: &[NetworkIssue], state: &NetworkState) -> Vec<NetworkIssue> {
    issues
        .iter()
        .filter(|i| is_about_config(i) || holds(i, state))
        .cloned()
        .collect()
}

/// Returns the issues after an attempt to apply the configuration.
///
/// The new issues replace the old ones about the configuration and about the same connections.
/// The rest of the old ones are kept as long as they still hold.
///
/// * `old`: issues before the attempt.
/// * `new`: issues found by the attempt.
/// * `state`: network state after the attempt.
pub fn merge(
    old: &[NetworkIssue],
    new: Vec<NetworkIssue>,
    state: &NetworkState,
) -> Vec<NetworkIssue> {
    let replaced = |issue: &NetworkIssue| {
        new.iter()
            .any(|n| !is_about_config(n) && supersedes(n, issue))
    };
    let mut issues: Vec<NetworkIssue> = old
        .iter()
        .filter(|i| !is_about_config(i) && !replaced(i) && holds(i, state))
        .cloned()
        .collect();
    issues.extend(new);
    issues
}

/// The configuration was rejected, so the network keeps its previous state.
pub fn config_rejected(error: &NetworkStateError) -> NetworkIssue {
    let issue = match error.connection_id() {
        Some(id) => NetworkIssue::new(
            NetworkIssueClass::ConfigRejected,
            i18n_format!(
                // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0".
                "The network configuration was not applied: the connection {0} is not valid",
                id
            ),
        )
        .with_connection(id, None),
        None => NetworkIssue::new(
            NetworkIssueClass::ConfigRejected,
            gettext("The network configuration was not applied, as it is not valid"),
        ),
    };
    issue.with_details(error)
}

/// The configuration could not be written, so the network keeps its previous state.
pub fn config_not_applied(error: &NetworkAdapterError) -> NetworkIssue {
    NetworkIssue::new(
        NetworkIssueClass::ConfigNotApplied,
        gettext("The network configuration could not be applied"),
    )
    .with_details(error)
}

/// The connection could not be removed.
pub fn remove_failed(conn: &Connection, error: impl ToString) -> NetworkIssue {
    NetworkIssue::new(
        NetworkIssueClass::RemoveFailed,
        i18n_format!(
            // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0".
            "The connection {0} could not be removed",
            &conn.id
        ),
    )
    .with_connection(&conn.id, conn.bound_interface())
    .with_details(error)
}

/// The connection could not be activated.
pub fn activation_failed(conn: &Connection, details: Option<String>) -> NetworkIssue {
    let issue = NetworkIssue::new(
        NetworkIssueClass::ActivationFailed,
        i18n_format!(
            // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0".
            "The connection {0} could not be activated",
            &conn.id
        ),
    )
    .with_connection(&conn.id, conn.bound_interface());
    match details {
        Some(details) => issue.with_details(details),
        None => issue,
    }
}

/// The connection could not be activated for the given reason.
///
/// * `reason`: translated reason, e.g. "the cable is unplugged".
fn activation_failed_because(conn: &Connection, reason: &str) -> NetworkIssue {
    NetworkIssue::new(
        NetworkIssueClass::ActivationFailed,
        i18n_format!(
            // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0", and {1} by
            // the reason, e.g. "the cable is unplugged".
            "The connection {0} could not be activated: {1}",
            &conn.id,
            reason
        ),
    )
}

/// The connection could not be activated because the device it is bound to does not exist.
///
/// NetworkManager only explains why the last device it checked does not fit, which names a
/// device the connection has nothing to do with, so its message is kept as the details only.
pub fn device_not_found(
    conn: &Connection,
    interface: &str,
    details: impl ToString,
) -> NetworkIssue {
    let reason = i18n_format!(
        // TRANSLATORS: reason why a network connection could not be activated; {0} is replaced
        // by a network device name, e.g. "eth1".
        "the device {0} was not found",
        interface
    );
    activation_failed_because(conn, &reason)
        .with_connection(&conn.id, Some(interface))
        .with_details(details)
}

/// The connection was activated but its device failed for the given reason.
///
/// * `reason`: NetworkManager's reason for the device to fail (see [NmDeviceStateReason]).
pub fn device_failed(conn: &Connection, reason: u32) -> NetworkIssue {
    let details = format!("NetworkManager device state reason: {reason}");
    let issue = match device_failure_reason(reason) {
        Some(text) => activation_failed_because(conn, &text),
        None => return activation_failed(conn, Some(details)),
    };
    issue
        .with_connection(&conn.id, conn.bound_interface())
        .with_details(details)
}

/// Returns a translated text for the reasons a device fails that the user can do something
/// about, or `None` for the rest.
fn device_failure_reason(reason: u32) -> Option<String> {
    use NmDeviceStateReason::*;
    // TRANSLATORS: reasons why a network connection could not be activated.
    let Some(reason) = NmDeviceStateReason::from_repr(reason) else {
        // Most of the reasons are not mapped on purpose, but it is useful to know which one it was.
        tracing::debug!("Unmapped NetworkManager device state reason: {reason}");
        return None;
    };
    let text = match reason {
        ConfigFailed => gettext("the device could not be configured"),
        IpConfigUnavailable => gettext("no IP configuration could be obtained"),
        NoSecrets => gettext("the password or other secrets are missing or wrong"),
        SupplicantDisconnect => gettext("the authentication failed"),
        SupplicantConfigFailed => gettext("the authentication settings are not valid"),
        SupplicantFailed => gettext("the authentication service failed"),
        SupplicantTimeout => gettext("the authentication timed out"),
        DhcpStartFailed | DhcpError | DhcpFailed => {
            gettext("no address could be obtained via DHCP")
        }
        Carrier => gettext("the cable is unplugged"),
        SsidNotFound => gettext("the wireless network was not found"),
    };
    Some(text)
}

/// The connection did not come up in time.
pub fn activation_timeout(conn: &Connection) -> NetworkIssue {
    NetworkIssue::new(
        NetworkIssueClass::ActivationTimeout,
        i18n_format!(
            // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0".
            "The connection {0} did not come up in time",
            &conn.id
        ),
    )
    .with_connection(&conn.id, conn.bound_interface())
}

/// The connection could not be deactivated.
pub fn deactivation_failed(conn: &Connection, error: impl ToString) -> NetworkIssue {
    NetworkIssue::new(
        NetworkIssueClass::DeactivationFailed,
        i18n_format!(
            // TRANSLATORS: {0} is replaced by a network connection ID, e.g. "eth0".
            "The connection {0} could not be deactivated",
            &conn.id
        ),
    )
    .with_connection(&conn.id, conn.bound_interface())
    .with_details(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agama_utils::api::network::DeviceType;

    fn ethernet(id: &str, state: ConnectionState) -> Connection {
        let mut conn = Connection::new(id.to_string(), DeviceType::Ethernet);
        conn.interface = Some(id.to_string());
        conn.state = state;
        conn
    }

    fn state_with(connections: Vec<Connection>) -> NetworkState {
        NetworkState::new(None, Default::default(), vec![], vec![], connections)
    }

    fn classes(issues: &[NetworkIssue]) -> Vec<(NetworkIssueClass, Option<&str>)> {
        issues
            .iter()
            .map(|i| (i.class, i.connection.as_deref()))
            .collect()
    }

    #[test]
    fn test_merge_keeps_the_issues_that_still_hold() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let eth1 = ethernet("eth1", ConnectionState::Activated);
        let old = vec![
            activation_failed(&eth0, None),
            activation_failed(&eth1, None),
            NetworkIssue::new(NetworkIssueClass::ConfigRejected, "rejected".to_string()),
        ];
        let state = state_with(vec![eth0, eth1]);

        let issues = merge(&old, vec![], &state);

        // eth1 came up and the rejection was about the previous attempt.
        assert_eq!(
            classes(&issues),
            [(NetworkIssueClass::ActivationFailed, Some("eth0"))]
        );
    }

    #[test]
    fn test_merge_replaces_the_issues_about_the_same_connection() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let old = vec![activation_failed(&eth0, None)];
        let new = vec![activation_timeout(&eth0)];
        let state = state_with(vec![eth0]);

        let issues = merge(&old, new, &state);

        assert_eq!(
            classes(&issues),
            [(NetworkIssueClass::ActivationTimeout, Some("eth0"))]
        );
    }

    #[test]
    fn test_merge_drops_the_issues_about_gone_connections() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let old = vec![activation_failed(&eth0, None), remove_failed(&eth0, "busy")];

        let issues = merge(&old, vec![], &state_with(vec![]));

        assert!(issues.is_empty());
    }

    #[test]
    fn test_merge_keeps_issues_of_other_connections() {
        let eth0 = ethernet("eth0", ConnectionState::Activated);
        let eth1 = ethernet("eth1", ConnectionState::Deactivated);
        let old = vec![activation_failed(&eth1, None)];
        let state = state_with(vec![eth0.clone(), eth1]);

        // A new activation issue does not replace the one about another connection...
        let issues = merge(&old, vec![activation_timeout(&eth0)], &state);
        assert_eq!(
            classes(&issues),
            [
                (NetworkIssueClass::ActivationFailed, Some("eth1")),
                (NetworkIssueClass::ActivationTimeout, Some("eth0"))
            ]
        );

        // ...but it replaces an older activation issue.
        let old = vec![activation_failed(&eth0, None)];
        let issues = merge(
            &old,
            vec![activation_timeout(&eth0)],
            &state_with(vec![ethernet("eth0", ConnectionState::Deactivated)]),
        );
        assert_eq!(
            classes(&issues),
            [(NetworkIssueClass::ActivationTimeout, Some("eth0"))]
        );
    }

    #[test]
    fn test_still_present_when_the_connection_is_not_active() {
        // Once a connection fails, NetworkManager has no active connection for it, so the
        // state reports it as down although the configuration asks for it to be up.
        let mut eth0 = ethernet("eth0", ConnectionState::Deactivated);
        eth0.set_down();
        let mut eth1 = ethernet("eth1", ConnectionState::Activated);
        eth1.set_up();
        let issues = vec![
            activation_failed(&eth0, None),
            deactivation_failed(&eth1, "busy"),
        ];
        let state = state_with(vec![eth0, eth1]);

        assert_eq!(still_present(&issues, &state).len(), 2);
    }

    #[test]
    fn test_still_present() {
        let eth0 = ethernet("eth0", ConnectionState::Activated);
        let mut eth1 = ethernet("eth1", ConnectionState::Activated);
        eth1.set_down();
        let issues = vec![
            activation_failed(&eth0, None),
            deactivation_failed(&eth1, "busy"),
            NetworkIssue::new(NetworkIssueClass::ConfigRejected, "rejected".to_string()),
        ];
        let state = state_with(vec![eth0, eth1]);

        let issues = still_present(&issues, &state);

        // Only the activation is fixed; the rejection waits for the next attempt.
        assert_eq!(
            classes(&issues),
            [
                (NetworkIssueClass::DeactivationFailed, Some("eth1")),
                (NetworkIssueClass::ConfigRejected, None)
            ]
        );
    }

    fn wireless() -> Connection {
        let mut conn = Connection::new("home".to_string(), DeviceType::Wireless);
        conn.interface = Some("wlan0".to_string());
        conn
    }

    #[test]
    fn test_device_failed_with_a_known_reason() {
        // NM_DEVICE_STATE_REASON_NO_SECRETS, e.g. a wrong wireless password.
        let issue = device_failed(&wireless(), 7);

        assert_eq!(issue.class, NetworkIssueClass::ActivationFailed);
        assert_eq!(
            issue.description,
            "The connection home could not be activated: \
             the password or other secrets are missing or wrong"
        );
        assert_eq!(issue.connection.as_deref(), Some("home"));
        assert_eq!(issue.device.as_deref(), Some("wlan0"));
        assert_eq!(
            issue.details.as_deref(),
            Some("NetworkManager device state reason: 7")
        );
    }

    #[test]
    fn test_device_failed_with_an_unknown_reason() {
        let issue = device_failed(&wireless(), 1000);

        assert_eq!(
            issue.description,
            "The connection home could not be activated"
        );
        assert_eq!(issue.connection.as_deref(), Some("home"));
        assert_eq!(
            issue.details.as_deref(),
            Some("NetworkManager device state reason: 1000")
        );
    }

    #[test]
    fn test_device_not_found() {
        let issue = device_not_found(&wireless(), "wlan1", "No suitable device found");

        assert_eq!(
            issue.description,
            "The connection home could not be activated: the device wlan1 was not found"
        );
        assert_eq!(issue.device.as_deref(), Some("wlan1"));
        assert_eq!(issue.details.as_deref(), Some("No suitable device found"));
    }
}
