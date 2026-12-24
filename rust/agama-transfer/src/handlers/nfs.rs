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

use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

use percent_encoding::percent_decode_str;
use url::Url;

use crate::{Error, TransferResult};

/// Directory where the temporary mount points are created.
const MOUNT_BASE_PATH: &str = "/run/agama";

/// Mount options to try, in order (the same ones used by YaST).
const MOUNT_OPTIONS: [&str; 2] = ["ro,noatime,nolock", "ro,noatime,vers=4"];

/// Handler for the nfs: scheme.
///
/// It mounts the export that contains the file, copies the file and unmounts the export.
/// This is the same approach used by YaST.
#[derive(Default)]
pub struct NfsHandler {}

impl NfsHandler {
    pub fn get(&self, url: Url, out_fd: &mut impl Write) -> TransferResult<()> {
        let location = NfsLocation::from_url(&url)?;

        std::fs::create_dir_all(MOUNT_BASE_PATH)?;
        let mount_point = tempfile::Builder::new()
            .prefix("nfs-")
            .tempdir_in(MOUNT_BASE_PATH)?;

        let mount = NfsMount::mount(&location.export(), mount_point.path())?;
        let result = copy_file(&mount.path().join(&location.file_name), out_fd);
        let umount_result = mount.umount();
        if umount_result.is_err() {
            // Do not remove the directory: it might still be mounted and removing it would try
            // to delete the content of the remote export.
            let _ = mount_point.keep();
        }

        // Report the copy error first, if any.
        result?;
        umount_result
    }
}

/// Copies the file to the writer, mapping a missing file to Error::FileNotFound.
fn copy_file(path: &Path, out_fd: &mut impl Write) -> TransferResult<()> {
    let mut file = File::open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::FileNotFound(path.display().to_string()),
        _ => Error::IO(e),
    })?;
    std::io::copy(&mut file, out_fd)?;
    Ok(())
}

/// Elements of an NFS URL needed to retrieve the file.
#[derive(Debug, PartialEq)]
struct NfsLocation {
    host: String,
    directory: String,
    file_name: String,
}

impl NfsLocation {
    /// Extracts the host, the exported directory and the file name from the URL.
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
            directory: directory.to_string(),
            file_name: file_name.to_string(),
        })
    }

    /// Source for the mount command (e.g., "server:/exports" or "[::1]:/exports").
    fn export(&self) -> String {
        format!("{}:{}", self.host, self.directory)
    }
}

/// An NFS export mounted in a given mount point.
struct NfsMount {
    export: String,
    mount_point: PathBuf,
}

impl NfsMount {
    /// Mounts the export, trying each set of mount options until one works.
    fn mount(export: &str, mount_point: &Path) -> TransferResult<Self> {
        for options in MOUNT_OPTIONS {
            let output = Command::new("mount")
                .args(["-t", "nfs", "-o", options, export])
                .arg(mount_point)
                .output()?;
            if output.status.success() {
                return Ok(Self {
                    export: export.to_string(),
                    mount_point: mount_point.to_path_buf(),
                });
            }
        }
        Err(Error::FileSystemMount(export.to_string()))
    }

    fn path(&self) -> &Path {
        &self.mount_point
    }

    fn umount(self) -> TransferResult<()> {
        let output = Command::new("umount").arg(&self.mount_point).output()?;
        if !output.status.success() {
            return Err(Error::FileSystemUmount(self.export));
        }
        Ok(())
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
        assert_eq!(location.export(), "server.example.net:/exports/profiles");
        assert_eq!(location.file_name, "autoinst.json");
    }

    #[test]
    fn test_location_in_root() {
        let location = location("nfs://server/autoinst.json").unwrap();
        assert_eq!(location.export(), "server:/");
        assert_eq!(location.file_name, "autoinst.json");
    }

    #[test]
    fn test_location_ipv6() {
        let location = location("nfs://[2001:db8::1]/exports/autoinst.json").unwrap();
        assert_eq!(location.export(), "[2001:db8::1]:/exports");
    }

    #[test]
    fn test_location_percent_encoded() {
        let location = location("nfs://server/my%20exports/auto%20inst.json").unwrap();
        assert_eq!(location.export(), "server:/my exports");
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

    #[test]
    fn test_mount_options() {
        assert_eq!(MOUNT_OPTIONS[0], "ro,noatime,nolock");
        assert_eq!(MOUNT_OPTIONS[1], "ro,noatime,vers=4");
    }

    #[test]
    fn test_copy_file_missing() {
        let dir = tempfile::tempdir().unwrap();
        let mut out = Vec::new();
        let result = copy_file(&dir.path().join("missing"), &mut out);
        assert!(matches!(result, Err(Error::FileNotFound(_))));
    }

    #[test]
    fn test_copy_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        std::fs::write(&path, b"content").unwrap();
        let mut out = Vec::new();
        copy_file(&path, &mut out).unwrap();
        assert_eq!(out, b"content");
    }
}
