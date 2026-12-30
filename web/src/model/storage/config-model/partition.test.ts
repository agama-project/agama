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

import partition from "./partition";
import type { ConfigModel } from "~/model/storage/config-model";

describe("edit", () => {
  describe("when a new partition is edited to reuse an existing partition that is resized", () => {
    const config: ConfigModel.Config = {
      drives: [
        {
          name: "/dev/vda",
          spacePolicy: "custom",
          partitions: [
            {
              name: "/dev/vda2",
              size: { default: false, min: 1024, max: 2048 },
              resize: true,
            },
            {
              mountPath: "/",
              filesystem: { default: false, type: "btrfs" },
              size: { default: true, min: 5120 },
            },
          ],
        },
      ],
    };

    it("drops the resize entry and keeps a single one reusing the existing partition", () => {
      const result = partition.edit(config, "drives", 0, "/", {
        name: "/dev/vda2",
        mountPath: "/",
        filesystem: { type: "btrfs" },
      });

      const partitions = result.drives[0].partitions;
      expect(partitions).toHaveLength(1);
      expect(partitions[0]).toEqual({
        name: "/dev/vda2",
        mountPath: "/",
        filesystem: { default: false, type: "btrfs" },
      });
      expect(partitions[0].resize).toBeUndefined();
    });

    it("does not modify the original config", () => {
      const original = JSON.parse(JSON.stringify(config));
      partition.edit(config, "drives", 0, "/", {
        name: "/dev/vda2",
        mountPath: "/",
        filesystem: { type: "btrfs" },
      });
      expect(config).toEqual(original);
    });
  });
});

describe("when the device is not in the config", () => {
  const config: ConfigModel.Config = { drives: [{ name: "/dev/vda", partitions: [] }] };

  it("add leaves the config unchanged", () => {
    expect(partition.add(config, "drives", 1, { mountPath: "/" })).toEqual(config);
  });

  it("edit leaves the config unchanged", () => {
    expect(partition.edit(config, "drives", 1, "/", { mountPath: "/home" })).toEqual(config);
  });

  it("remove leaves the config unchanged", () => {
    expect(partition.remove(config, "drives", 1, "/")).toEqual(config);
  });
});

describe("remove", () => {
  it("leaves the partitions unchanged if none has the given mount path", () => {
    const config: ConfigModel.Config = {
      drives: [
        {
          name: "/dev/vda",
          partitions: [
            { mountPath: "/", filesystem: { default: true } },
            { mountPath: "/home", filesystem: { default: true } },
          ],
        },
      ],
    };

    const result = partition.remove(config, "drives", 0, "/var");
    expect(result.drives[0].partitions).toEqual(config.drives[0].partitions);
  });
});

describe("add", () => {
  it("adds the first partition of a device without partitions", () => {
    const config: ConfigModel.Config = { drives: [{ name: "/dev/vda" }] };

    const result = partition.add(config, "drives", 0, { mountPath: "/" });
    expect(result.drives[0].partitions).toEqual([expect.objectContaining({ mountPath: "/" })]);
  });
});
