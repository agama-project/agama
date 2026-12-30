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

import logicalVolume from "./logical-volume";
import type { ConfigModel } from "~/model/storage/config-model";

describe("edit", () => {
  describe("when a new logical volume is edited to reuse an existing one that is resized", () => {
    const config: ConfigModel.Config = {
      volumeGroups: [
        {
          vgName: "system",
          logicalVolumes: [
            {
              name: "/dev/system/data",
              size: { default: false, min: 1024, max: 2048 },
              resize: true,
            },
            {
              lvName: "root",
              mountPath: "/",
              filesystem: { default: false, type: "btrfs" },
              size: { default: true, min: 5120 },
            },
          ],
        },
      ],
    };

    it("drops the resize entry and keeps a single one reusing the existing logical volume", () => {
      const result = logicalVolume.edit(config, 0, "/", {
        name: "/dev/system/data",
        mountPath: "/",
        filesystem: { type: "btrfs" },
      });

      const logicalVolumes = result.volumeGroups[0].logicalVolumes;
      expect(logicalVolumes).toHaveLength(1);
      expect(logicalVolumes[0]).toEqual(
        expect.objectContaining({
          name: "/dev/system/data",
          mountPath: "/",
          filesystem: { default: false, type: "btrfs" },
        }),
      );
      expect(logicalVolumes[0].resize).toBeUndefined();
      expect(logicalVolumes[0].size).toBeUndefined();
    });

    it("does not modify the original config", () => {
      const original = JSON.parse(JSON.stringify(config));
      logicalVolume.edit(config, 0, "/", {
        name: "/dev/system/data",
        mountPath: "/",
        filesystem: { type: "btrfs" },
      });
      expect(config).toEqual(original);
    });
  });
});

describe("when the volume group is not in the config", () => {
  const config: ConfigModel.Config = { volumeGroups: [{ vgName: "system" }] };

  it("add leaves the config unchanged", () => {
    expect(logicalVolume.add(config, 1, { mountPath: "/" })).toEqual(config);
  });

  it("edit leaves the config unchanged", () => {
    expect(logicalVolume.edit(config, 1, "/", { mountPath: "/home" })).toEqual(config);
  });
});
