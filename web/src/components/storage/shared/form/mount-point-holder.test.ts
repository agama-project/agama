/*
 * Copyright (c) [2026] SUSE LLC
 *
 * All Rights Reserved.
 *
 * This program is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License as published by the Free
 * Software Foundation; either version 2 of the License, or (at your option)
 * any later version.
 *
 * This program is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for
 * more details.
 *
 * You should have received a copy of the GNU General Public License along
 * with this program; if not, contact SUSE LLC.
 *
 * To contact SUSE LLC about this file by physical or electronic mail, you may
 * find current contact information at www.suse.com.
 */

import type { ConfigModel, MountPathHolder } from "~/model/storage/config-model";
import { holderTitle, mountPointHolder } from "./mount-point-holder";

type Releasable = Exclude<MountPathHolder, { kind: "device" }>;

const newPartition = (entry: ConfigModel.Partition): Releasable => ({
  kind: "newPartition",
  collection: "drives",
  index: 0,
  deviceName: "/dev/vda",
  entry,
});

const reusedPartition = (entry: ConfigModel.Partition): Releasable => ({
  kind: "existingPartition",
  collection: "drives",
  index: 0,
  deviceName: "/dev/vda",
  partitionName: "/dev/vda2",
  entry,
});

describe("mountPointHolder", () => {
  const config: ConfigModel.Config = {
    drives: [{ name: "/dev/vda", partitions: [{ mountPath: "/home" }] }],
  };

  it("finds what holds a mount point other devices use", () => {
    expect(mountPointHolder(config, ["/home"], "/home")).toMatchObject({ kind: "newPartition" });
  });

  it("finds nothing for a mount point no other device uses", () => {
    // e.g. the partition being edited already has it
    expect(mountPointHolder(config, [], "/home")).toBeNull();
  });

  it("finds a whole device that holds it", () => {
    const withDevice: ConfigModel.Config = { drives: [{ name: "/dev/sdb", mountPath: "/srv" }] };
    expect(mountPointHolder(withDevice, ["/srv"], "/srv")).toMatchObject({
      kind: "device",
      deviceName: "/dev/sdb",
    });
  });

  it("finds nothing without a config", () => {
    expect(mountPointHolder(null, ["/home"], "/home")).toBeNull();
  });
});

describe("holderTitle", () => {
  it("names each kind of holder", () => {
    expect(holderTitle("/home", newPartition({}))).toBe(
      '"/home" is already assigned to a new partition on vda',
    );
    expect(holderTitle("/home", reusedPartition({}))).toBe('"/home" is already assigned to vda2');
    expect(
      holderTitle("/home", {
        kind: "device",
        collection: "drives",
        index: 1,
        deviceName: "/dev/sdb",
      }),
    ).toBe('"/home" is already assigned to sdb');
    expect(
      holderTitle("/home", { kind: "newLogicalVolume", index: 0, deviceName: "system", entry: {} }),
    ).toBe('"/home" is already assigned to a new logical volume in system');
    expect(
      holderTitle("/home", {
        kind: "existingLogicalVolume",
        index: 0,
        deviceName: "system",
        logicalVolumeName: "/dev/system/home",
        entry: {},
      }),
    ).toBe('"/home" is already assigned to the logical volume home in system');
  });
});
