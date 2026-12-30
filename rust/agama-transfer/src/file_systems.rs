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

/// Module to search for file systems.
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use regex::Regex;

use tempfile::TempDir;

use super::{Error, TransferResult};

/// Directory where the temporary mount points are created.
const MOUNT_BASE_PATH: &str = "/run/agama";

/// Where a file system comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum FileSystemSource {
    /// A block device, identified by its kernel name (e.g., "sda1").
    Device(String),
    /// An exported directory of an NFS server.
    Nfs { host: String, export: String },
}

impl fmt::Display for FileSystemSource {
    /// Writes the source as it is given to the mount command.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(name) => write!(f, "/dev/{name}"),
            Self::Nfs { host, export } => write!(f, "{host}:{export}"),
        }
    }
}

/// Represents a file system from the underlying system or from a server.
///
/// It only includes the elements that are relevant for the transfer API.
#[derive(Clone, Debug)]
pub struct FileSystem {
    pub source: FileSystemSource,
    pub fstype: Option<String>,
    pub mount_point: Option<PathBuf>,
    pub transport: Option<String>,
    pub label: Option<String>,
    /// Extra mount options (e.g., "noatime,nolock"). The file system is always mounted read-only.
    pub mount_options: Option<String>,
}

impl FileSystem {
    /// Creates a file system for a block device.
    ///
    /// * `name`: kernel name of the block device (e.g., "sda1").
    pub fn device(name: &str) -> Self {
        Self::new(FileSystemSource::Device(name.to_string()), None)
    }

    /// Creates a file system for an exported directory of an NFS server.
    ///
    /// * `host`: server host name or address (IPv6 addresses must be wrapped in brackets).
    /// * `export`: exported directory.
    pub fn nfs(host: &str, export: &str) -> Self {
        let source = FileSystemSource::Nfs {
            host: host.to_string(),
            export: export.to_string(),
        };
        Self::new(source, Some("nfs".to_string()))
    }

    fn new(source: FileSystemSource, fstype: Option<String>) -> Self {
        Self {
            source,
            fstype,
            mount_point: None,
            transport: None,
            label: None,
            mount_options: None,
        }
    }

    /// Sets the extra mount options.
    pub fn with_mount_options(mut self, options: &str) -> Self {
        self.mount_options = Some(options.to_string());
        self
    }

    /// Mounts the file system and runs the given function.
    ///
    /// It does not try to mount the file system if it is already mounted. Otherwise, it
    /// mounts the file system in a unique temporary directory, so a leftover mount or a
    /// concurrent transfer cannot interfere. The file system is unmounted afterwards.
    ///
    /// If the file system cannot be unmounted, the temporary directory is kept, because removing
    /// it could delete the content of the file system.
    ///
    /// * `func`: function to run. It receives the mount point.
    ///
    /// TODO: TransferResult and Error should not be visible from this
    /// struct.
    pub fn ensure_mounted<F>(&self, func: F) -> TransferResult<()>
    where
        F: FnOnce(&Path) -> TransferResult<()>,
    {
        if let Some(mount_point) = &self.mount_point {
            return func(mount_point);
        }

        let mount_point = temporary_mount_point("mount-")?;

        self.mount(mount_point.path())?;
        let result = func(mount_point.path());
        let umount_result = self.umount(mount_point.path());
        if umount_result.is_err() {
            let _ = mount_point.keep();
        }

        // Report the error of the function first, if any.
        result?;
        umount_result
    }

    /// Whether the file system can be mounted.
    ///
    /// File systems that cannot be mounted are ignored.
    fn can_be_mounted(&self) -> bool {
        let Some(fstype) = &self.fstype else {
            return false;
        };

        !matches!(fstype.as_str(), "" | "crypto_LUKS" | "swap")
    }

    /// Mounts file system from the given mount point.
    fn mount(&self, mount_point: &Path) -> TransferResult<()> {
        std::fs::create_dir_all(mount_point)?;

        let mut command = Command::new("mount");
        if matches!(self.source, FileSystemSource::Nfs { .. }) {
            command.args(["-t", "nfs"]);
        }
        let options = match &self.mount_options {
            Some(options) => format!("ro,{options}"),
            None => "ro".to_string(),
        };
        let output = command
            .args(["-o", &options, &self.source.to_string()])
            .arg(mount_point)
            .output()?;
        if !output.status.success() {
            return Err(Error::FileSystemMount {
                file_system: self.source.to_string(),
                message: error_message(&output),
            });
        }
        Ok(())
    }

    /// Umounts file system from the given mount point.
    fn umount(&self, mount_point: &Path) -> TransferResult<()> {
        let output = Command::new("umount")
            .arg(mount_point.display().to_string())
            .output()?;
        if !output.status.success() {
            return Err(Error::FileSystemUmount {
                file_system: self.source.to_string(),
                message: error_message(&output),
            });
        }
        Ok(())
    }
}

/// Returns the error message that a command wrote to the standard error.
fn error_message(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

/// Creates a unique temporary directory to be used as a mount point.
///
/// The directory is removed when the returned value is dropped. If something is mounted there
/// and it cannot be unmounted, call `TempDir::keep` to avoid removing the content of the mounted
/// file system.
///
/// * `prefix`: prefix for the directory name.
fn temporary_mount_point(prefix: &str) -> TransferResult<TempDir> {
    std::fs::create_dir_all(MOUNT_BASE_PATH)?;
    let mount_point = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(MOUNT_BASE_PATH)?;
    Ok(mount_point)
}

/// Holds a list of file systems.
///
/// It offers a set of convenience method to search within the list.
#[derive(Debug, Default)]
pub struct FileSystemsList {
    file_systems: Vec<FileSystem>,
}

impl FileSystemsList {
    /// Creates a list of file systems.
    pub fn new(file_systems: Vec<FileSystem>) -> Self {
        Self { file_systems }
    }

    /// Creates a list for the file systems in the underlying system.
    pub fn from_system() -> Self {
        let file_systems = FileSystemsReader::read_from_system();
        Self::new(file_systems)
    }

    pub fn to_vec(&self) -> Vec<FileSystem> {
        self.file_systems.clone()
    }

    /// Returns the file system with the given block device name.
    ///
    /// * `name`: block device name.
    pub fn find_by_name(&self, name: &str) -> Option<&FileSystem> {
        self.file_systems
            .iter()
            .find(|fs| matches!(&fs.source, FileSystemSource::Device(device) if device == name))
    }

    /// Returns the file systems with the given label name.
    ///
    /// * `label`: device label.
    pub fn with_label(&mut self, label: &str) -> Self {
        let label = Some(label.to_string());
        let file_systems = self
            .file_systems
            .iter()
            .filter(|fs| fs.label == label)
            .cloned()
            .collect();

        FileSystemsList { file_systems }
    }

    /// Returns the file systems using the given transport.
    ///
    /// * `transport`: transport of the device (e.g., "usb").
    pub fn with_transport(&mut self, transport: &str) -> Self {
        let transport = Some(transport.to_string());
        let file_systems = self
            .file_systems
            .iter()
            .filter(|fs| fs.transport == transport)
            .cloned()
            .collect();

        FileSystemsList { file_systems }
    }
}

/// Implements the logic to read the file systems from the underlying system.
///
/// This struct relies on lsblk to find the file systems. It is extracted to
/// a separate struct to make testing easier.
struct FileSystemsReader {}

impl FileSystemsReader {
    /// Returns the file systems from the underlying system.
    pub fn read_from_system() -> Vec<FileSystem> {
        let lsblk = Command::new("lsblk")
            .args([
                "--output",
                "KNAME,FSTYPE,MOUNTPOINTS,TRAN,LABEL",
                "--pairs",
                "--path",
            ])
            .output()
            .unwrap();
        let output = String::from_utf8_lossy(&lsblk.stdout);
        Self::read_from_string(&output)
    }

    /// Turns the output of lsblk into a list of file systems.
    pub fn read_from_string(lsblk_string: &str) -> Vec<FileSystem> {
        let mut file_systems = vec![];
        let mut parent_transport: Option<String> = None;
        let re =
            Regex::new(r#"KNAME="(.+)" FSTYPE="(.*)" MOUNTPOINTS="(.*)" TRAN="(.*)" LABEL="(.*)""#)
                .unwrap();

        for (_, [block_device, fstype, mount_points, transport, label]) in
            re.captures_iter(lsblk_string).map(|c| c.extract())
        {
            // Use the shorter path as the canonical mount point.
            let mount_point = if mount_points.is_empty() {
                None
            } else {
                let mut mounts = mount_points.split("\\x0a").collect::<Vec<_>>();
                mounts.sort_by_key(|a| a.len());
                mounts.first().map(PathBuf::from)
            };

            let device = block_device.strip_prefix("/dev/").unwrap_or(block_device);
            let mut file_system = FileSystem {
                fstype: if fstype.is_empty() {
                    None
                } else {
                    Some(fstype.to_string())
                },
                mount_point,
                transport: if transport.is_empty() {
                    None
                } else {
                    Some(transport.to_string())
                },
                label: if label.is_empty() {
                    None
                } else {
                    Some(label.to_string())
                },
                ..FileSystem::device(device)
            };
            if file_system.transport.is_none() {
                file_system.transport = parent_transport.clone();
            } else {
                parent_transport = file_system.transport.clone();
            }
            if file_system.can_be_mounted() {
                file_systems.push(file_system);
            }
        }

        file_systems
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{FileSystem, FileSystemSource, FileSystemsList, FileSystemsReader};

    fn build_file_systems() -> Vec<FileSystem> {
        let vda1 = FileSystem {
            fstype: Some("ext4".to_string()),
            mount_point: Some(PathBuf::from("/")),
            ..FileSystem::device("vda1")
        };
        let vdb1 = FileSystem {
            fstype: Some("xfs".to_string()),
            mount_point: Some(PathBuf::from("/home")),
            ..FileSystem::device("vdb1")
        };
        let usb = FileSystem {
            fstype: Some("vfat".to_string()),
            transport: Some("usb".to_string()),
            label: Some("OEMDRV".to_string()),
            ..FileSystem::device("sr0")
        };
        vec![vda1, vdb1, usb]
    }

    #[test]
    fn test_find_file_system_by_name() {
        let file_systems = build_file_systems();
        let list = FileSystemsList::new(file_systems);
        let vdb1 = list.find_by_name("vdb1").unwrap();
        assert_eq!(vdb1.source, FileSystemSource::Device("vdb1".to_string()));
    }

    #[test]
    fn test_find_file_system_by_label() {
        let file_systems = build_file_systems();
        let mut list = FileSystemsList::new(file_systems);
        let found = list.with_label("OEMDRV").to_vec();
        let usb = found.first().unwrap();
        assert_eq!(usb.source, FileSystemSource::Device("sr0".to_string()));
    }

    #[test]
    fn test_find_file_system_by_transport() {
        let file_systems = build_file_systems();
        let mut list = FileSystemsList::new(file_systems);
        let found = list.with_transport("usb").to_vec();
        let usb = found.first().unwrap();
        assert_eq!(usb.source, FileSystemSource::Device("sr0".to_string()));
    }

    #[test]
    fn test_find_all() {
        let file_systems = build_file_systems();
        let finder = FileSystemsList::new(file_systems);
        let all = finder.to_vec();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_parse_file_systems() {
        let lsblk = r#"KNAME="sda" FSTYPE="" MOUNTPOINT="" TRAN="usb" LABEL=""
KNAME="/dev/sda1" FSTYPE="iso9660" MOUNTPOINTS="/run/media/user/agama-installer" TRAN="" LABEL="agama-installer"
KNAME="/dev/sda2" FSTYPE="vfat" MOUNTPOINTS="" TRAN="" LABEL="BOOT"
KNAME="/dev/nvme0n1" FSTYPE="" MOUNTPOINTS="" TRAN="nvme" LABEL=""
KNAME="/dev/nvme0n1p1" FSTYPE="vfat" MOUNTPOINTS="/boot/efi" TRAN="nvme" LABEL=""
KNAME="/dev/nvme0n1p2" FSTYPE="crypto_LUKS" MOUNTPOINT="" TRAN="nvme" LABEL=""
KNAME="/dev/dm-0" FSTYPE="btrfs" MOUNTPOINTS="/home\x0a/\x0a/var" TRAN="" LABEL=""
KNAME="/dev/nvme0n1p3" FSTYPE="crypto_LUKS" MOUNTPOINTS="" TRAN="nvme" LABEL=""
KNAME="/dev/dm-1" FSTYPE="swap" MOUNTPOINTS="[SWAP]" TRAN="" LABEL=""
"#;
        let file_systems = FileSystemsReader::read_from_string(lsblk);
        assert_eq!(file_systems.len(), 4);

        let dm0 = file_systems
            .iter()
            .find(|fs| fs.source == FileSystemSource::Device("dm-0".to_string()))
            .unwrap();
        assert_eq!(dm0.mount_point.as_ref().unwrap(), &PathBuf::from("/"));

        let sda2 = file_systems
            .iter()
            .find(|fs| fs.source == FileSystemSource::Device("sda2".to_string()))
            .unwrap();
        assert_eq!(sda2.mount_point, None);
    }

    #[test]
    fn test_source_display() {
        assert_eq!(FileSystem::device("sda1").source.to_string(), "/dev/sda1");
        assert_eq!(
            FileSystem::nfs("server", "/exports").source.to_string(),
            "server:/exports"
        );
        assert_eq!(
            FileSystem::nfs("[2001:db8::1]", "/exports")
                .source
                .to_string(),
            "[2001:db8::1]:/exports"
        );
    }

    #[test]
    fn test_with_mount_options() {
        let fs = FileSystem::nfs("server", "/exports").with_mount_options("noatime,nolock");
        assert_eq!(fs.mount_options.as_deref(), Some("noatime,nolock"));
        assert_eq!(FileSystem::device("sda1").mount_options, None);
    }
}
