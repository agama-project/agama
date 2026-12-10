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

use std::fmt;

use agama_utils::{api, define_message};

use crate::PasswordCheckResult;

define_message!(SetSystem<T> { system: Option<T> } -> ());
define_message!(GetConfig -> api::users::Config);
define_message!(SetConfig<T> { config: Option<T> } -> ());
define_message!(GetProposal -> Option<api::users::Config>);
define_message!(Install -> ());
define_message!(SetLocale { locale: String } -> ());

/// Message to check a password against password policies.
///
/// Note: Defined manually instead of using `define_message!` because `define_message!`
/// unconditionally applies `#[derive(Debug)]`, which would leak the plaintext password into logs.
#[derive(Clone)]
pub struct CheckPassword {
    pub password: String,
}

impl fmt::Debug for CheckPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { password } = self;

        f.debug_struct("CheckPassword")
            .field(
                "password",
                &if password.is_empty() {
                    ""
                } else {
                    "[FILTERED]"
                },
            )
            .finish()
    }
}

impl agama_utils::actor::Message for CheckPassword {
    type Reply = PasswordCheckResult;
}

impl CheckPassword {
    pub fn new(password: String) -> Self {
        Self { password }
    }
}

#[cfg(test)]
mod tests {
    use super::CheckPassword;

    #[test]
    fn test_check_password_debug() {
        let msg = CheckPassword::new("secret_pw_123".to_string());
        let debug_output = format!("{:?}", msg);
        assert!(debug_output.contains("password: \"[FILTERED]\""));
        assert!(!debug_output.contains("secret_pw_123"));

        let empty = CheckPassword::new("".to_string());
        let empty_debug = format!("{:?}", empty);
        assert!(empty_debug.contains("password: \"\""));
    }
}
