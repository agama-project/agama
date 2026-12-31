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

//! File transfer API for Agama.
//!
//! Implement a file transfer API which, at this point, partially supports Agama specific URLs. Check the
//! YaST document about [URL handling in the
//! installer](https://github.com/yast/yast-installation/blob/master/doc/url.md) for further
//! information.
//!
//! This API supports the following URLs from YaST: `device:`, `usb:`, `label:`, `hd:`, `dvd:`,
//! `cd:` and `nfs:`. The support for well-known URLs (e.g., `file:`, `http:`, `https:`, `ftp:`,
//! etc.) is implemented using CURL.
//!
//! ## SSL
//!
//! YaST support for HTTPS used a custom certificate which was located in
//! `/etc/sssl/clientcerts/client-cert.pem`. Agama does not use such a certificate and it only
//! relies on those that are installed in the installation media.
//!
//! ## Examples
//! Requires working localectl.
//!
//! ```no_run
//! use agama_transfer::Transfer;
//! Transfer::get("label://OEMDRV/autoinst.xml", &mut std::io::stdout(), false).unwrap();
//! ````

use std::io::Write;

use url::Url;

mod file_finder;
mod file_systems;
mod handlers;

use handlers::{DeviceHandler, GenericHandler, HdHandler, LabelHandler, NfsHandler};

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Could not retrieve the file")]
    CurlError(#[from] curl::Error),
    #[error("Could not retrieve '{0}'")]
    CurlTransferError(String, #[source] curl::Error),
    #[error("Could not parse the URL {0}")]
    ParseError(String, #[source] url::ParseError),
    /// The file was not found. `sources` are the places where it was searched for (e.g.,
    /// "/dev/sda1" or "server:/exports"), and `file_name` is the name of the file.
    #[error("Could not find file '{file_name}' in {}", describe_sources(.sources))]
    FileNotFound {
        sources: Vec<String>,
        file_name: String,
    },
    #[error("IO error: {0}")]
    IO(#[from] std::io::Error),
    #[error("Could not mount the file system {file_system}{}", details(.message))]
    FileSystemMount {
        file_system: String,
        message: String,
    },
    #[error("Missing file path '{0}'")]
    MissingPath(Url),
    #[error("Could not unmount the file system {file_system}{}", details(.message))]
    FileSystemUmount {
        file_system: String,
        message: String,
    },
    #[error("Missing host '{0}'")]
    MissingHost(Url),
    #[error("Missing device '{0}'")]
    MissingDevice(Url),
    #[error("Missing file system label '{0}'")]
    MissingLabel(Url),
}
/// Formats the message reported by an external command (e.g., `mount`) to append it to an error.
fn details(message: &str) -> String {
    if message.is_empty() {
        String::new()
    } else {
        format!(": {message}")
    }
}

/// Formats the places where a file was searched for to be used in an error message.
fn describe_sources(sources: &[String]) -> String {
    if sources.is_empty() {
        return "any file system".to_string();
    }

    sources
        .iter()
        .map(|source| format!("'{source}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub type TransferResult<T> = Result<T, Error>;

/// File transfer API
pub struct Transfer {}

impl Transfer {
    /// Retrieves and writes the data from an URL
    ///
    /// * `url`: URL to get the data from.
    /// * `out_fd`: where to write the data.
    /// * `insecure`: ignore SSL problems in HTTPS downloads.
    pub fn get(url: &str, out_fd: &mut impl Write, insecure: bool) -> TransferResult<()> {
        let url = Url::parse(url).map_err(|e| Error::ParseError(url.to_string(), e))?;
        match url.scheme() {
            "device" | "usb" => DeviceHandler::default().get(url, out_fd),
            "label" => LabelHandler::default().get(url, out_fd),
            "cd" | "dvd" | "hd" => HdHandler::default().get(url, out_fd),
            "nfs" => NfsHandler::default().get(url, out_fd),
            _ => GenericHandler::default().get(url, out_fd, insecure),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn test_mount_error_includes_the_details() {
        let error = Error::FileSystemMount {
            file_system: "server:/exports".to_string(),
            message: "access denied".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "Could not mount the file system server:/exports: access denied"
        );

        let error = Error::FileSystemMount {
            file_system: "server:/exports".to_string(),
            message: "".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "Could not mount the file system server:/exports"
        );
    }

    #[test]
    fn test_umount_error_includes_the_details() {
        let error = Error::FileSystemUmount {
            file_system: "server:/exports".to_string(),
            message: "target is busy".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "Could not unmount the file system server:/exports: target is busy"
        );
    }
}
