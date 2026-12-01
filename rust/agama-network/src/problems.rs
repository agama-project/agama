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

//! Problems found while applying the network configuration (see [Problem]).
//!
//! They let the user know that part of the configuration could not be applied, without blocking
//! the installation as Agama issues do.
//!
//! An apply leaves alone the connections that did not change, so it cannot tell whether an
//! earlier problem about them is gone. Instead, a problem about a connection lasts until the
//! connection reaches the state it failed to reach, the connection is gone, or a newer problem
//! about it replaces it (see [merge] and [still_present]). The problems about the configuration as
//! a whole only concern the last attempt to apply it.

use crate::{
    error::NetworkStateError,
    model::{Connection, NetworkState},
    types::{ConnectionState, Problem, ProblemClass},
    NetworkAdapterError,
};
use gettextrs::gettext;

/// Whether the problem is about the configuration as a whole rather than about a connection.
fn is_about_config(problem: &Problem) -> bool {
    problem.connection.is_none()
        || matches!(
            problem.class,
            ProblemClass::ConfigRejected | ProblemClass::ConfigNotApplied
        )
}

/// Whether two problems are about the same operation on the same connection, so the newer one
/// supersedes the older one.
///
/// An activation failure and an activation timeout are the same operation, but a deactivation
/// or removal failure is not replaced by an activation attempt.
fn supersedes(new: &Problem, old: &Problem) -> bool {
    use ProblemClass::*;
    let family = |class| match class {
        ActivationFailed | ActivationTimeout => 0,
        DeactivationFailed => 1,
        RemoveFailed => 2,
        ConfigRejected | ConfigNotApplied => 3,
    };
    new.connection == old.connection && family(new.class) == family(old.class)
}

/// Whether a problem about a connection still holds in the given state.
///
/// * `problem`: problem about a connection.
/// * `state`: current network state.
fn holds(problem: &Problem, state: &NetworkState) -> bool {
    let Some(conn) = problem
        .connection
        .as_deref()
        .and_then(|id| state.get_connection(id))
    else {
        return false;
    };
    match problem.class {
        ProblemClass::DeactivationFailed => conn.state != ConnectionState::Deactivated,
        ProblemClass::RemoveFailed => true,
        ProblemClass::ActivationFailed | ProblemClass::ActivationTimeout => {
            conn.state != ConnectionState::Activated
        }
        // Problems about the configuration are handled by `is_about_config`.
        ProblemClass::ConfigRejected | ProblemClass::ConfigNotApplied => false,
    }
}

/// Returns the problems that are still present in the given state, e.g. after a connection came
/// up.
///
/// * `problems`: current problems.
/// * `state`: current network state.
pub fn still_present(problems: &[Problem], state: &NetworkState) -> Vec<Problem> {
    problems
        .iter()
        .filter(|p| is_about_config(p) || holds(p, state))
        .cloned()
        .collect()
}

/// Returns the problems after an attempt to apply the configuration.
///
/// The new problems replace the old ones about the configuration and about the same connections.
/// The rest of the old ones are kept as long as they still hold.
///
/// * `old`: problems before the attempt.
/// * `new`: problems found by the attempt.
/// * `state`: network state after the attempt.
pub fn merge(old: &[Problem], new: Vec<Problem>, state: &NetworkState) -> Vec<Problem> {
    let replaced = |problem: &Problem| {
        new.iter()
            .any(|n| !is_about_config(n) && supersedes(n, problem))
    };
    let mut problems: Vec<Problem> = old
        .iter()
        .filter(|p| !is_about_config(p) && !replaced(p) && holds(p, state))
        .cloned()
        .collect();
    problems.extend(new);
    problems
}

/// Returns `text` with each `{name}` placeholder replaced by its value.
///
/// The text is scanned once, so a value that looks like a placeholder (e.g. a connection ID
/// containing "{reason}") is left as it is, and translators can reorder the placeholders.
///
/// * `text`: translated text.
/// * `values`: pairs of placeholder name and value.
fn fill(text: String, values: &[(&str, &str)]) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find('{') {
        result.push_str(&rest[..start]);
        let tail = &rest[start..];
        let known = tail.find('}').and_then(|end| {
            let name = &tail[1..end];
            values
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (end, *v))
        });
        match known {
            Some((end, value)) => {
                result.push_str(value);
                rest = &tail[end + 1..];
            }
            None => {
                result.push('{');
                rest = &tail[1..];
            }
        }
    }
    result.push_str(rest);
    result
}

/// Returns `text` with `{id}` replaced by the given connection ID.
fn about(text: String, id: &str) -> String {
    fill(text, &[("id", id)])
}

/// The configuration was rejected, so the network keeps its previous state.
pub fn config_rejected(error: &NetworkStateError) -> Problem {
    let problem = match error.connection_id() {
        Some(id) => Problem::error(
            ProblemClass::ConfigRejected,
            about(
                // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0".
                gettext(
                    "The network configuration was not applied: the connection {id} is not valid",
                ),
                id,
            ),
        )
        .with_connection(id, None),
        None => Problem::error(
            ProblemClass::ConfigRejected,
            gettext("The network configuration was not applied, as it is not valid"),
        ),
    };
    problem.with_details(error)
}

/// The configuration could not be written, so the network keeps its previous state.
pub fn config_not_applied(error: &NetworkAdapterError) -> Problem {
    Problem::error(
        ProblemClass::ConfigNotApplied,
        gettext("The network configuration could not be applied"),
    )
    .with_details(error)
}

/// The connection could not be removed.
pub fn remove_failed(conn: &Connection, error: impl ToString) -> Problem {
    Problem::error(
        ProblemClass::RemoveFailed,
        // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection {id} could not be removed"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
    .with_details(error)
}

/// The connection could not be activated.
pub fn activation_failed(conn: &Connection, details: Option<String>) -> Problem {
    let problem = Problem::error(
        ProblemClass::ActivationFailed,
        // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection {id} could not be activated"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref());
    match details {
        Some(details) => problem.with_details(details),
        None => problem,
    }
}

/// The connection could not be activated for the given reason.
///
/// * `reason`: translated reason, e.g. "the cable is unplugged".
fn activation_failed_because(conn: &Connection, reason: &str) -> Problem {
    Problem::error(
        ProblemClass::ActivationFailed,
        // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0", and {reason}
        // by the reason, e.g. "the cable is unplugged".
        fill(
            gettext("The connection {id} could not be activated: {reason}"),
            &[("id", &conn.id), ("reason", reason)],
        ),
    )
}

/// The connection could not be activated because the device it is bound to does not exist.
///
/// NetworkManager only explains why the last device it checked does not fit, which names a
/// device the connection has nothing to do with, so its message is kept as the details only.
pub fn device_not_found(conn: &Connection, interface: &str, details: impl ToString) -> Problem {
    // TRANSLATORS: reason why a network connection could not be activated; %s is replaced by
    // a network device name, e.g. "eth1".
    let reason = fill(
        gettext("the device {device} was not found"),
        &[("device", interface)],
    );
    activation_failed_because(conn, &reason)
        .with_connection(&conn.id, Some(interface))
        .with_details(details)
}

/// The connection was activated but its device failed for the given reason.
///
/// * `reason`: NetworkManager's reason for the device to fail (NMDeviceStateReason).
pub fn device_failed(conn: &Connection, reason: u32) -> Problem {
    let details = format!("NetworkManager device state reason: {reason}");
    let problem = match device_failure_reason(reason) {
        Some(text) => activation_failed_because(conn, &text),
        None => return activation_failed(conn, Some(details)),
    };
    problem
        .with_connection(&conn.id, conn.interface.as_deref())
        .with_details(details)
}

/// Returns a translated text for the reasons a device fails that the user can do something
/// about, or `None` for the rest.
///
/// See https://networkmanager.dev/docs/api/latest/nm-dbus-types.html#NMDeviceStateReason.
fn device_failure_reason(reason: u32) -> Option<String> {
    // TRANSLATORS: reasons why a network connection could not be activated.
    let text = match reason {
        4 => gettext("the device could not be configured"),
        5 => gettext("no IP configuration could be obtained"),
        7 => gettext("the password or other secrets are missing or wrong"),
        8 => gettext("the authentication failed"),
        9 => gettext("the authentication settings are not valid"),
        10 => gettext("the authentication service failed"),
        11 => gettext("the authentication timed out"),
        15..=17 => gettext("no address could be obtained via DHCP"),
        40 => gettext("the cable is unplugged"),
        53 => gettext("the wireless network was not found"),
        _ => return None,
    };
    Some(text)
}

/// The connection did not come up in time.
pub fn activation_timeout(conn: &Connection) -> Problem {
    Problem::error(
        ProblemClass::ActivationTimeout,
        // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection {id} did not come up in time"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
}

/// The connection could not be deactivated.
pub fn deactivation_failed(conn: &Connection, error: impl ToString) -> Problem {
    Problem::error(
        ProblemClass::DeactivationFailed,
        // TRANSLATORS: {id} is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection {id} could not be deactivated"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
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

    fn classes(problems: &[Problem]) -> Vec<(ProblemClass, Option<&str>)> {
        problems
            .iter()
            .map(|p| (p.class, p.connection.as_deref()))
            .collect()
    }

    #[test]
    fn test_fill() {
        let text = "The connection {id} failed: {reason} ({unknown}".to_string();
        let filled = fill(text, &[("id", "{reason}"), ("reason", "no cable")]);
        assert_eq!(
            filled,
            "The connection {reason} failed: no cable ({unknown}"
        );
    }

    #[test]
    fn test_merge_keeps_the_problems_that_still_hold() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let eth1 = ethernet("eth1", ConnectionState::Activated);
        let old = vec![
            activation_failed(&eth0, None),
            activation_failed(&eth1, None),
            Problem::error(ProblemClass::ConfigRejected, "rejected".to_string()),
        ];
        let state = state_with(vec![eth0, eth1]);

        let problems = merge(&old, vec![], &state);

        // eth1 came up and the rejection was about the previous attempt.
        assert_eq!(
            classes(&problems),
            [(ProblemClass::ActivationFailed, Some("eth0"))]
        );
    }

    #[test]
    fn test_merge_replaces_the_problems_about_the_same_connection() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let old = vec![activation_failed(&eth0, None)];
        let new = vec![activation_timeout(&eth0)];
        let state = state_with(vec![eth0]);

        let problems = merge(&old, new, &state);

        assert_eq!(
            classes(&problems),
            [(ProblemClass::ActivationTimeout, Some("eth0"))]
        );
    }

    #[test]
    fn test_merge_drops_the_problems_about_gone_connections() {
        let eth0 = ethernet("eth0", ConnectionState::Deactivated);
        let old = vec![activation_failed(&eth0, None), remove_failed(&eth0, "busy")];

        let problems = merge(&old, vec![], &state_with(vec![]));

        assert!(problems.is_empty());
    }

    #[test]
    fn test_merge_keeps_problems_of_other_operations() {
        let eth0 = ethernet("eth0", ConnectionState::Activated);
        let old = vec![deactivation_failed(&eth0, "busy")];
        let state = state_with(vec![eth0.clone()]);

        // A new activation problem does not replace the deactivation one...
        let problems = merge(&old, vec![activation_timeout(&eth0)], &state);
        assert_eq!(
            classes(&problems),
            [
                (ProblemClass::DeactivationFailed, Some("eth0")),
                (ProblemClass::ActivationTimeout, Some("eth0"))
            ]
        );

        // ...but it replaces an older activation problem.
        let old = vec![activation_failed(&eth0, None)];
        let problems = merge(
            &old,
            vec![activation_timeout(&eth0)],
            &state_with(vec![ethernet("eth0", ConnectionState::Deactivated)]),
        );
        assert_eq!(
            classes(&problems),
            [(ProblemClass::ActivationTimeout, Some("eth0"))]
        );
    }

    #[test]
    fn test_still_present() {
        let eth0 = ethernet("eth0", ConnectionState::Activated);
        let eth1 = ethernet("eth1", ConnectionState::Activated);
        let problems = vec![
            activation_failed(&eth0, None),
            deactivation_failed(&eth1, "busy"),
            Problem::error(ProblemClass::ConfigRejected, "rejected".to_string()),
        ];
        let state = state_with(vec![eth0, eth1]);

        let problems = still_present(&problems, &state);

        // Only the activation is fixed; the rejection waits for the next attempt.
        assert_eq!(
            classes(&problems),
            [
                (ProblemClass::DeactivationFailed, Some("eth1")),
                (ProblemClass::ConfigRejected, None)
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
        let problem = device_failed(&wireless(), 7);

        assert_eq!(problem.class, ProblemClass::ActivationFailed);
        assert_eq!(
            problem.description,
            "The connection home could not be activated: \
             the password or other secrets are missing or wrong"
        );
        assert_eq!(problem.connection.as_deref(), Some("home"));
        assert_eq!(problem.device.as_deref(), Some("wlan0"));
        assert_eq!(
            problem.details.as_deref(),
            Some("NetworkManager device state reason: 7")
        );
    }

    #[test]
    fn test_device_failed_with_an_unknown_reason() {
        let problem = device_failed(&wireless(), 1000);

        assert_eq!(
            problem.description,
            "The connection home could not be activated"
        );
        assert_eq!(problem.connection.as_deref(), Some("home"));
        assert_eq!(
            problem.details.as_deref(),
            Some("NetworkManager device state reason: 1000")
        );
    }

    #[test]
    fn test_device_not_found() {
        let problem = device_not_found(&wireless(), "wlan1", "No suitable device found");

        assert_eq!(
            problem.description,
            "The connection home could not be activated: the device wlan1 was not found"
        );
        assert_eq!(problem.device.as_deref(), Some("wlan1"));
        assert_eq!(problem.details.as_deref(), Some("No suitable device found"));
    }
}
