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

import configModel from "~/model/storage/config-model";
import type { ConfigModel } from "~/model/storage/config-model";

describe("convertToDrive", () => {
  it("moves the new partitions to the other drive", () => {
    const config: ConfigModel.Config = {
      drives: [{ name: "/dev/sda", partitions: [{ mountPath: "/" }] }],
    };

    const result = configModel.partitionable.convertToDrive(config, "/dev/sda", {
      name: "/dev/sdb",
    });

    expect(result.drives).toEqual([{ name: "/dev/sdb", partitions: [{ mountPath: "/" }] }]);
  });

  it("replaces a drive that has no partitions", () => {
    const config: ConfigModel.Config = { drives: [{ name: "/dev/sda" }] };

    const result = configModel.partitionable.convertToDrive(config, "/dev/sda", {
      name: "/dev/sdb",
    });

    expect(result.drives).toEqual([{ name: "/dev/sdb", partitions: [] }]);
  });
});

describe("isUsed", () => {
  it("returns false for a device that is not in the config", () => {
    const config: ConfigModel.Config = { drives: [{ name: "/dev/vda", mountPath: "/" }] };
    expect(configModel.partitionable.isUsed(config, "/dev/vdb")).toBe(false);
  });
});

describe("convertToMdRaid", () => {
  it("creates the collection of RAIDs if the config has none", () => {
    const config: ConfigModel.Config = {
      drives: [{ name: "/dev/vda", mountPath: "/", filesystem: { default: true } }],
    };

    const result = configModel.partitionable.convertToMdRaid(config, "/dev/vda", {
      name: "/dev/md0",
    });
    expect(result.mdRaids).toEqual([expect.objectContaining({ name: "/dev/md0", mountPath: "/" })]);
  });
});
