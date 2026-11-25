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

use crate::{error::NetworkStateError, model::Connection, types::Problem, NetworkAdapterError};
use gettextrs::gettext;

/// Returns `text` with `%s` replaced by the given connection ID.
fn about(text: String, id: &str) -> String {
    text.replace("%s", id)
}

/// The configuration was rejected, so the network keeps its previous state.
pub fn config_rejected(error: &NetworkStateError) -> Problem {
    let problem = match error.connection_id() {
        Some(id) => Problem::error(
            "configRejected",
            about(
                // TRANSLATORS: %s is replaced by a network connection ID, e.g. "eth0".
                gettext(
                    "The network configuration was not applied: the connection %s is not valid",
                ),
                id,
            ),
        )
        .with_connection(id, None),
        None => Problem::error(
            "configRejected",
            gettext("The network configuration was not applied, as it is not valid"),
        ),
    };
    problem.with_details(error)
}

/// The configuration could not be written, so the network keeps its previous state.
pub fn config_not_applied(error: &NetworkAdapterError) -> Problem {
    Problem::error(
        "configNotApplied",
        gettext("The network configuration could not be applied"),
    )
    .with_details(error)
}

/// The connection could not be removed.
pub fn remove_failed(conn: &Connection, error: impl ToString) -> Problem {
    Problem::error(
        "removeFailed",
        // TRANSLATORS: %s is replaced by a network connection ID, e.g. "eth0".
        about(gettext("The connection %s could not be removed"), &conn.id),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
    .with_details(error)
}

/// The connection could not be activated.
pub fn activation_failed(conn: &Connection, details: Option<String>) -> Problem {
    let problem = Problem::error(
        "activationFailed",
        // TRANSLATORS: %s is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection %s could not be activated"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref());
    match details {
        Some(details) => problem.with_details(details),
        None => problem,
    }
}

/// The connection did not come up in time.
pub fn activation_timeout(conn: &Connection) -> Problem {
    Problem::error(
        "activationTimeout",
        // TRANSLATORS: %s is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection %s did not come up in time"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
}

/// The connection could not be deactivated.
pub fn deactivation_failed(conn: &Connection, error: impl ToString) -> Problem {
    Problem::error(
        "deactivationFailed",
        // TRANSLATORS: %s is replaced by a network connection ID, e.g. "eth0".
        about(
            gettext("The connection %s could not be deactivated"),
            &conn.id,
        ),
    )
    .with_connection(&conn.id, conn.interface.as_deref())
    .with_details(error)
}
