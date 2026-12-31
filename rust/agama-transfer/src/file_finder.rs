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

use std::{io::Write, path::Path};

use super::{
    file_systems::{FileSystem, FileSystemsList},
    Error, TransferResult,
};

/// Finds a file in a set of file systems and copies its content.
#[derive(Default)]
pub struct FileFinder {}

impl FileFinder {
    /// Searchs for a file in the given file systems and copies its content to the given writer.
    ///
    /// * `file_systems`: file systems to search in.
    /// * `file_name`: file name.
    /// * `writer`: where to write the contents.
    pub fn copy_from_file_systems(
        &self,
        file_systems: &FileSystemsList,
        file_name: &str,
        writer: &mut impl Write,
    ) -> TransferResult<()> {
        let file_systems = file_systems.to_vec();
        for fs in file_systems.iter() {
            if self.copy_from_file_system(fs, file_name, writer).is_ok() {
                return Ok(());
            }
        }
        Err(file_not_found(&file_systems, file_name))
    }

    /// Copies the file from the file system to the given writer.
    ///
    /// * `file_systems`: file systems to search in.
    /// * `file_name`: file name.
    /// * `writer`: where to write the contents.
    pub fn copy_from_file_system(
        &self,
        file_system: &FileSystem,
        file_name: &str,
        writer: &mut impl Write,
    ) -> TransferResult<()> {
        eprintln!("Searching {} in {}", file_name, file_system.source);

        file_system.ensure_mounted(|mount_point: &Path| {
            let file_name = file_name.strip_prefix("/").unwrap_or(file_name);
            let source = mount_point.join(file_name);
            Self::copy_file(source, writer).map_err(|e| match e.kind() {
                // Report the name of the file system and the file, not the temporary path.
                std::io::ErrorKind::NotFound => {
                    file_not_found(std::iter::once(file_system), file_name)
                }
                _ => Error::IO(e),
            })
        })
    }

    /// Reads and write the file content to the given writer.
    fn copy_file<P: AsRef<Path>>(source: P, out_fd: &mut impl Write) -> std::io::Result<()> {
        let mut reader = std::fs::File::open(source)?;
        std::io::copy(&mut reader, out_fd)?;
        Ok(())
    }
}

/// Builds the error for a file that was not found in the given file systems.
///
/// * `file_systems`: file systems where the file was searched for.
/// * `file_name`: name of the file, relative to the file systems.
pub(crate) fn file_not_found<'a>(
    file_systems: impl IntoIterator<Item = &'a FileSystem>,
    file_name: &str,
) -> Error {
    Error::FileNotFound {
        sources: file_systems
            .into_iter()
            .map(|fs| fs.source.to_string())
            .collect(),
        file_name: file_name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copy_from_file_system() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("file"), b"content").unwrap();
        let file_system = FileSystem {
            mount_point: Some(dir.path().to_path_buf()),
            ..FileSystem::device("sda1")
        };

        let mut out = Vec::new();
        FileFinder::default()
            .copy_from_file_system(&file_system, "/file", &mut out)
            .unwrap();
        assert_eq!(out, b"content");
    }

    #[test]
    fn test_copy_from_file_system_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let file_system = FileSystem {
            mount_point: Some(dir.path().to_path_buf()),
            ..FileSystem::device("sda1")
        };

        let mut out = Vec::new();
        let result =
            FileFinder::default().copy_from_file_system(&file_system, "/missing", &mut out);
        let Err(error @ Error::FileNotFound { .. }) = result else {
            panic!("expected Error::FileNotFound, got {result:?}");
        };
        // The temporary mount point must not be part of the message.
        assert_eq!(
            error.to_string(),
            "Could not find file 'missing' in '/dev/sda1'"
        );
    }

    #[test]
    fn test_file_not_found() {
        let file_systems = [
            FileSystem::device("sda1"),
            FileSystem::nfs("server", "/exports"),
        ];
        assert_eq!(
            file_not_found(&file_systems, "file").to_string(),
            "Could not find file 'file' in '/dev/sda1', 'server:/exports'"
        );
        assert_eq!(
            file_not_found(&[] as &[FileSystem], "file").to_string(),
            "Could not find file 'file' in any file system"
        );
    }
}
