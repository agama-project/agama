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

use std::io::Write;

use curl::easy::Easy;
use url::Url;

use crate::{Error, TransferResult};

/// Generic handler to retrieve any URL.
///
/// It uses curl under the hood.
#[derive(Default)]
pub struct GenericHandler {}

impl GenericHandler {
    pub fn get(&self, url: Url, out_fd: &mut impl Write, insecure: bool) -> TransferResult<()> {
        let mut handle = Easy::new();
        handle.follow_location(true)?;
        handle.fail_on_error(true)?;
        handle.url(url.as_ref())?;

        if insecure {
            // allow self-signed certificate, ignore verification failures
            handle.ssl_verify_peer(false)?;
            // allow not matching hostname
            handle.ssl_verify_host(false)?;
        }

        // Returning 0 signals to curl that write failed so it aborts the transfer;
        // stash the inner I/O error to report it instead of curl's generic transfer error.
        let mut write_err = None;
        let mut transfer = handle.transfer();
        transfer.write_function(|buf| match out_fd.write_all(buf) {
            Ok(()) => Ok(buf.len()),
            Err(e) => {
                write_err = Some(e);
                Ok(0)
            }
        })?;
        let res = transfer.perform();
        drop(transfer);
        res.map_err(|e| {
            write_err
                .map(Error::IO)
                .unwrap_or_else(|| Error::CurlTransferError(url.to_string(), e))
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use tempfile::NamedTempFile;

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::StorageFull, "disk full"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct PartialWriter(Vec<u8>);

    impl Write for PartialWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let n = std::cmp::min(2, buf.len());
            self.0.extend_from_slice(&buf[..n]);
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_get_write_error() {
        let temp_file = NamedTempFile::new().unwrap();
        std::fs::write(temp_file.path(), b"test content").unwrap();

        let url = Url::from_file_path(temp_file.path()).unwrap();
        let mut writer = FailingWriter;
        let result = GenericHandler::default().get(url, &mut writer, false);

        match result {
            Err(Error::IO(e)) => assert_eq!(e.kind(), io::ErrorKind::StorageFull),
            other => panic!("expected Error::IO, got {other:?}"),
        }
    }

    #[test]
    fn test_get_partial_writer() {
        let temp_file = NamedTempFile::new().unwrap();
        std::fs::write(temp_file.path(), b"test content").unwrap();

        let url = Url::from_file_path(temp_file.path()).unwrap();
        let mut writer = PartialWriter(Vec::new());
        let result = GenericHandler::default().get(url, &mut writer, false);

        assert!(result.is_ok());
        assert_eq!(writer.0, b"test content");
    }
}
