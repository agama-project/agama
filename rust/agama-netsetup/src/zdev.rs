// Copyright (c) [2026] SUSE LLC
//
// All Rights Reserved.
//
// This program is free software; you can redistribute it and/or modify it
// under the terms of version 2 of the GNU General Public License as published
// by the Free Software Foundation.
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

//! Activation of the s390 network devices (OSA, HiperSockets, CTC and LCS).
//!
//! On s390 a network device is made of two or three CCW channels that have to be grouped and set
//! online before NetworkManager can see an interface. It is done with `chzdev`, and `lszdev`
//! tells what is there (both from s390-tools, see lszdev(8) and chzdev(8)).
//!
//! This module only builds the commands and parses their output, so it can be tested without
//! those tools. Running them is up to the backend.

/// Types of s390 network devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CcwType {
    /// OSA-Express and HiperSockets, three channels: read, write and data.
    Qeth,
    /// Channel-to-channel, two channels.
    Ctc,
    /// OSA-Express in LCS mode, two channels.
    Lcs,
}

impl CcwType {
    pub const ALL: [CcwType; 3] = [CcwType::Qeth, CcwType::Ctc, CcwType::Lcs];

    /// Name of the device type for lszdev and chzdev.
    pub fn name(self) -> &'static str {
        match self {
            CcwType::Qeth => "qeth",
            CcwType::Ctc => "ctc",
            CcwType::Lcs => "lcs",
        }
    }

    /// Description for the menus.
    pub fn label(self) -> &'static str {
        match self {
            CcwType::Qeth => "OSA-Express or HiperSockets (qeth)",
            CcwType::Ctc => "Channel-to-channel (ctc)",
            CcwType::Lcs => "OSA-Express in LCS mode (lcs)",
        }
    }

    /// Names of the channels of a device of this type.
    pub fn channel_names(self) -> &'static [&'static str] {
        match self {
            CcwType::Qeth => &["Read channel", "Write channel", "Data channel"],
            CcwType::Ctc | CcwType::Lcs => &["Read channel", "Write channel"],
        }
    }
}

/// A network device as lszdev reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CcwDevice {
    pub kind: CcwType,
    /// Channels joined by colons, e.g. `0.0.1200:0.0.1201:0.0.1202`.
    pub id: String,
    pub online: bool,
    /// Names of the network interfaces it provides.
    pub names: String,
}

/// Request to activate a device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnableRequest {
    pub kind: CcwType,
    /// Channels in the format of [parse_channel].
    pub channels: Vec<String>,
    /// Whether to use layer 2, only for qeth. `None` leaves the default.
    pub layer2: Option<bool>,
}

impl EnableRequest {
    /// Request for an existing device, given its ID as lszdev reports it.
    pub fn for_device(device: &CcwDevice) -> Self {
        Self {
            kind: device.kind,
            channels: device.id.split(':').map(str::to_string).collect(),
            layer2: None,
        }
    }

    /// Device ID, the channels joined by colons.
    pub fn id(&self) -> String {
        self.channels.join(":")
    }

    /// Settings for chzdev as KEY=VALUE.
    fn settings(&self) -> Vec<String> {
        match (self.kind, self.layer2) {
            (CcwType::Qeth, Some(layer2)) => vec![format!("layer2={}", u8::from(layer2))],
            _ => vec![],
        }
    }

    /// Arguments for chzdev.
    ///
    /// Only the active configuration is changed: the device is not kept for the installed system
    /// (that is the job of the installation or of `rd.znet`, see [Self::boot_param]).
    pub fn chzdev_args(&self) -> Vec<String> {
        let mut args: Vec<String> = ["--enable", "--active", "--yes", self.kind.name()]
            .into_iter()
            .map(str::to_string)
            .collect();
        args.push(self.id());
        args.extend(self.settings());
        args
    }

    /// The `rd.znet` boot parameter that does the same in the initrd (see the dracut znet module).
    pub fn boot_param(&self) -> String {
        let mut parts = vec![self.kind.name().to_string()];
        parts.extend(self.channels.iter().cloned());
        parts.extend(self.settings());
        format!("rd.znet={}", parts.join(","))
    }
}

/// Result of activating a device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Enabled {
    /// What chzdev printed, if anything.
    pub output: String,
    /// Network interfaces that showed up as a result.
    pub interfaces: Vec<String>,
}

/// Parses a channel as the user types it.
///
/// A device number alone (`1200`) is completed to `0.0.1200`. The result is in lower case, as
/// lszdev reports it.
pub fn parse_channel(text: &str) -> Result<String, String> {
    let text = text.trim().to_lowercase();
    let is_hex = |s: &str, len: usize| {
        !s.is_empty() && s.len() <= len && s.chars().all(|c| c.is_ascii_hexdigit())
    };

    let parts: Vec<&str> = text.split('.').collect();
    match parts.as_slice() {
        [number] if is_hex(number, 4) => Ok(format!("0.0.{number:0>4}")),
        [css, ssid, number] if is_hex(css, 1) && is_hex(ssid, 1) && is_hex(number, 4) => {
            Ok(format!("{css}.{ssid}.{number:0>4}"))
        }
        _ => Err(format!(
            "'{text}' is not a channel, use a device number like 1200 or an ID like 0.0.1200"
        )),
    }
}

/// Parses the output of `lszdev --pairs`: one device per line as `KEY="VALUE"` pairs, with the
/// quotes and backslashes in the values escaped by a backslash.
pub fn parse_pairs(output: &str) -> Vec<Vec<(String, String)>> {
    output
        .lines()
        .map(parse_pairs_line)
        .filter(|pairs| !pairs.is_empty())
        .collect()
}

fn parse_pairs_line(line: &str) -> Vec<(String, String)> {
    let mut pairs = vec![];
    let mut chars = line.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let mut key = String::new();
        while let Some(c) = chars.next_if(|c| *c != '=' && !c.is_whitespace()) {
            key.push(c);
        }
        if key.is_empty() || chars.next() != Some('=') || chars.next() != Some('"') {
            return pairs;
        }
        let mut value = String::new();
        loop {
            match chars.next() {
                Some('\\') => {
                    if let Some(c) = chars.next() {
                        value.push(c);
                    }
                }
                Some('"') | None => break,
                Some(c) => value.push(c),
            }
        }
        pairs.push((key, value));
    }
}

/// Returns the devices in the output of `lszdev TYPE --pairs --columns ID,ON,NAMES`.
///
/// * `kind`: type the output is about.
pub fn parse_devices(kind: CcwType, output: &str) -> Vec<CcwDevice> {
    parse_pairs(output)
        .into_iter()
        .filter_map(|pairs| {
            let get = |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str())
            };
            Some(CcwDevice {
                kind,
                id: get("ID")?.to_string(),
                online: get("ON") == Some("yes"),
                names: get("NAMES").unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// Arguments for lszdev to list the devices of a type.
pub fn lszdev_args(kind: CcwType) -> Vec<String> {
    [kind.name(), "--pairs", "--columns", "ID,ON,NAMES"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_channel() {
        assert_eq!(parse_channel("1200").unwrap(), "0.0.1200");
        assert_eq!(parse_channel(" A0 ").unwrap(), "0.0.00a0");
        assert_eq!(parse_channel("0.0.BDF0").unwrap(), "0.0.bdf0");
        assert_eq!(parse_channel("0.1.1200").unwrap(), "0.1.1200");
        assert!(parse_channel("").is_err());
        assert!(parse_channel("12345").is_err());
        assert!(parse_channel("0.0.xyz").is_err());
        assert!(parse_channel("0.0.0.1200").is_err());
        assert!(parse_channel("00.0.1200").is_err());
    }

    #[test]
    fn test_parse_pairs() {
        let output = concat!(
            "ID=\"0.0.1200:0.0.1201:0.0.1202\" ON=\"no\" NAMES=\"encbdf0\"\n",
            "\n",
            "ID=\"0.0.1300:0.0.1301:0.0.1302\" ON=\"yes\" NAMES=\"\"\n",
            "NAMES=\"a \\\"quoted\\\" \\\\ name\" ID=\"x\"\n",
        );
        let pairs = parse_pairs(output);
        assert_eq!(pairs.len(), 3);
        assert_eq!(pairs[0][2], ("NAMES".to_string(), "encbdf0".to_string()));
        assert_eq!(pairs[1][2], ("NAMES".to_string(), String::new()));
        assert_eq!(pairs[2][0].1, "a \"quoted\" \\ name");
    }

    #[test]
    fn test_parse_pairs_ignores_garbage() {
        assert!(parse_pairs("no devices found").is_empty());
        assert!(parse_pairs("").is_empty());
        // truncated line: what could be read is kept
        assert_eq!(parse_pairs("ID=\"0.0.1200\" ON=").len(), 1);
    }

    #[test]
    fn test_parse_devices() {
        let output = concat!(
            "ID=\"0.0.1200:0.0.1201:0.0.1202\" ON=\"yes\" NAMES=\"encbdf0\"\n",
            "ID=\"0.0.1300:0.0.1301:0.0.1302\" ON=\"no\" NAMES=\"\"\n",
            "ON=\"yes\" NAMES=\"without id\"\n",
        );
        let devices = parse_devices(CcwType::Qeth, output);
        assert_eq!(
            devices,
            vec![
                CcwDevice {
                    kind: CcwType::Qeth,
                    id: "0.0.1200:0.0.1201:0.0.1202".to_string(),
                    online: true,
                    names: "encbdf0".to_string(),
                },
                CcwDevice {
                    kind: CcwType::Qeth,
                    id: "0.0.1300:0.0.1301:0.0.1302".to_string(),
                    online: false,
                    names: String::new(),
                },
            ]
        );
    }

    fn qeth(layer2: Option<bool>) -> EnableRequest {
        EnableRequest {
            kind: CcwType::Qeth,
            channels: ["0.0.1200", "0.0.1201", "0.0.1202"]
                .map(str::to_string)
                .to_vec(),
            layer2,
        }
    }

    #[test]
    fn test_chzdev_args() {
        assert_eq!(
            qeth(Some(true)).chzdev_args(),
            [
                "--enable",
                "--active",
                "--yes",
                "qeth",
                "0.0.1200:0.0.1201:0.0.1202",
                "layer2=1"
            ]
        );
        assert_eq!(qeth(Some(false)).chzdev_args().last().unwrap(), "layer2=0");
        assert_eq!(qeth(None).chzdev_args().len(), 5);
    }

    #[test]
    fn test_layer2_is_only_for_qeth() {
        let ctc = EnableRequest {
            kind: CcwType::Ctc,
            channels: vec!["0.0.1300".to_string(), "0.0.1301".to_string()],
            layer2: Some(true),
        };
        assert_eq!(
            ctc.chzdev_args(),
            ["--enable", "--active", "--yes", "ctc", "0.0.1300:0.0.1301"]
        );
        assert_eq!(ctc.boot_param(), "rd.znet=ctc,0.0.1300,0.0.1301");
    }

    #[test]
    fn test_boot_param() {
        assert_eq!(
            qeth(Some(true)).boot_param(),
            "rd.znet=qeth,0.0.1200,0.0.1201,0.0.1202,layer2=1"
        );
        assert_eq!(
            qeth(None).boot_param(),
            "rd.znet=qeth,0.0.1200,0.0.1201,0.0.1202"
        );
    }

    #[test]
    fn test_request_for_an_existing_device() {
        let device = CcwDevice {
            kind: CcwType::Lcs,
            id: "0.0.1300:0.0.1301".to_string(),
            online: false,
            names: String::new(),
        };
        let request = EnableRequest::for_device(&device);
        assert_eq!(request.channels, ["0.0.1300", "0.0.1301"]);
        assert_eq!(request.id(), device.id);
    }

    #[test]
    fn test_lszdev_args() {
        assert_eq!(
            lszdev_args(CcwType::Qeth),
            ["qeth", "--pairs", "--columns", "ID,ON,NAMES"]
        );
    }
}
