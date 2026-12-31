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

use std::io::Write;

use percent_encoding::percent_decode_str;
use url::Url;

use crate::{file_finder::FileFinder, file_systems::FileSystem, Error, TransferResult};

/// Extra mount options to try, in order (the same ones used by YaST).
///
/// "retry=0" makes a failed attempt return immediately. Otherwise, mount keeps retrying for about
/// two minutes, and a server that is not reachable would block each attempt for that long.
const MOUNT_OPTIONS: [&str; 2] = ["noatime,nolock,retry=0", "noatime,vers=4,retry=0"];

/// Handler for the nfs: scheme.
///
/// It mounts the export that contains the file, copies the file and unmounts the export.
/// This is the same approach used by YaST.
#[derive(Default)]
pub struct NfsHandler {}

impl NfsHandler {
    pub fn get(&self, url: Url, out_fd: &mut impl Write) -> TransferResult<()> {
        let location = NfsLocation::from_url(&url)?;
        let finder = FileFinder::default();

        retry_on_mount_failure(&MOUNT_OPTIONS, |options| {
            let file_system = FileSystem::nfs(&location.host, &location.directory)
                .with_mount_options(&location.mount_options(options));
            finder.copy_from_file_system(&file_system, &location.file_name, out_fd)
        })
    }
}

/// Runs the attempt with each set of options until the file system can be mounted.
///
/// Only a mount failure triggers a new attempt. It happens before anything is written to the
/// output, so retrying cannot duplicate data. Any other result, successful or not, is returned
/// as is. If no attempt can mount the file system, it returns the error of the last one.
///
/// * `options`: mount options to try. It must not be empty.
/// * `attempt`: function that tries to get the file using the given options.
fn retry_on_mount_failure<F>(options: &[&str], mut attempt: F) -> TransferResult<()>
where
    F: FnMut(&str) -> TransferResult<()>,
{
    let mut result = Ok(());
    for (i, option) in options.iter().enumerate() {
        result = attempt(option);
        match &result {
            Err(error @ Error::FileSystemMount { .. }) => {
                if i + 1 < options.len() {
                    // Do not lose the reason of the failure if the next attempt works.
                    eprintln!("{error}; trying again with different mount options");
                }
            }
            _ => break,
        }
    }
    result
}

/// Elements of an NFS URL needed to retrieve the file.
#[derive(Debug, PartialEq)]
struct NfsLocation {
    host: String,
    port: Option<u16>,
    directory: String,
    file_name: String,
}

impl NfsLocation {
    /// Extracts the host, the port, the exported directory and the file name from the URL.
    ///
    /// The directory is the one that gets mounted. The file name is the last component of the path.
    fn from_url(url: &Url) -> TransferResult<Self> {
        let Some(host) = url.host_str().filter(|h| !h.is_empty()) else {
            return Err(Error::MissingHost(url.clone()));
        };

        let path = percent_decode_str(url.path()).decode_utf8_lossy();
        let Some((directory, file_name)) = path.rsplit_once('/') else {
            return Err(Error::MissingPath(url.clone()));
        };
        if file_name.is_empty() {
            return Err(Error::MissingPath(url.clone()));
        }

        // host_str() already returns IPv6 addresses wrapped in square brackets.
        let directory = if directory.is_empty() { "/" } else { directory };
        Ok(Self {
            host: host.to_string(),
            port: url.port(),
            directory: directory.to_string(),
            file_name: file_name.to_string(),
        })
    }

    /// Returns the mount options for the connection to the server.
    ///
    /// * `options`: base mount options. The port is added if the URL specified it.
    fn mount_options(&self, options: &str) -> String {
        match self.port {
            Some(port) => format!("{options},port={port}"),
            None => options.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(url: &str) -> TransferResult<NfsLocation> {
        NfsLocation::from_url(&Url::parse(url).unwrap())
    }

    #[test]
    fn test_location() {
        let location = location("nfs://server.example.net/exports/profiles/autoinst.json").unwrap();
        assert_eq!(location.host, "server.example.net");
        assert_eq!(location.directory, "/exports/profiles");
        assert_eq!(location.file_name, "autoinst.json");
    }

    #[test]
    fn test_location_port() {
        let with_port = location("nfs://server:2050/exports/autoinst.json").unwrap();
        assert_eq!(with_port.host, "server");
        assert_eq!(with_port.port, Some(2050));
        assert_eq!(
            with_port.mount_options("noatime,nolock"),
            "noatime,nolock,port=2050"
        );

        let without_port = location("nfs://server/exports/autoinst.json").unwrap();
        assert_eq!(without_port.port, None);
        assert_eq!(
            without_port.mount_options("noatime,nolock"),
            "noatime,nolock"
        );
    }

    #[test]
    fn test_location_ipv6_port() {
        let location = location("nfs://[2001:db8::1]:2050/exports/autoinst.json").unwrap();
        assert_eq!(location.host, "[2001:db8::1]");
        assert_eq!(location.port, Some(2050));
    }

    #[test]
    fn test_location_in_root() {
        let location = location("nfs://server/autoinst.json").unwrap();
        assert_eq!(location.directory, "/");
        assert_eq!(location.file_name, "autoinst.json");
    }

    #[test]
    fn test_location_ipv6() {
        let location = location("nfs://[2001:db8::1]/exports/autoinst.json").unwrap();
        assert_eq!(location.host, "[2001:db8::1]");
        assert_eq!(location.directory, "/exports");
    }

    #[test]
    fn test_location_percent_encoded() {
        let location = location("nfs://server/my%20exports/auto%20inst.json").unwrap();
        assert_eq!(location.directory, "/my exports");
        assert_eq!(location.file_name, "auto inst.json");
    }

    #[test]
    fn test_location_missing_host() {
        let result = location("nfs:///exports/autoinst.json");
        assert!(matches!(result, Err(Error::MissingHost(_))));
    }

    #[test]
    fn test_location_missing_file_name() {
        let result = location("nfs://server.example.net/exports/");
        assert!(matches!(result, Err(Error::MissingPath(_))));

        let result = location("nfs://server.example.net");
        assert!(matches!(result, Err(Error::MissingPath(_))));
    }

    fn mount_failure() -> TransferResult<()> {
        Err(Error::FileSystemMount {
            file_system: "server:/exports".to_string(),
            message: "access denied".to_string(),
        })
    }

    #[test]
    fn test_retry_uses_the_first_options_if_they_work() {
        let mut tried = vec![];
        let result = retry_on_mount_failure(&["a", "b"], |options| {
            tried.push(options.to_string());
            Ok(())
        });
        assert!(result.is_ok());
        assert_eq!(tried, ["a"]);
    }

    #[test]
    fn test_retry_after_a_mount_failure() {
        let mut tried = vec![];
        let result = retry_on_mount_failure(&["a", "b"], |options| {
            tried.push(options.to_string());
            if options == "a" {
                mount_failure()
            } else {
                Ok(())
            }
        });
        assert!(result.is_ok());
        assert_eq!(tried, ["a", "b"]);
    }

    #[test]
    fn test_retry_returns_the_last_mount_failure() {
        let mut tried = 0;
        let result = retry_on_mount_failure(&["a", "b"], |_| {
            tried += 1;
            mount_failure()
        });
        assert!(matches!(result, Err(Error::FileSystemMount { .. })));
        assert_eq!(tried, 2);
    }

    #[test]
    fn test_no_retry_after_other_errors() {
        let mut tried = 0;
        let result = retry_on_mount_failure(&["a", "b"], |_| {
            tried += 1;
            Err(Error::FileNotFound("autoinst.json".to_string()))
        });
        assert!(matches!(result, Err(Error::FileNotFound(_))));
        assert_eq!(tried, 1);
    }
}
