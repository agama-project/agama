/*
 * Copyright (c) [2025-2026] SUSE LLC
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
import { createFilesystem, createSize } from "~/model/storage/config-model/utils";
import type { ConfigModel, Data } from "~/model/storage/config-model";

function findIndex(volumeGroup: ConfigModel.VolumeGroup, mountPath: string): number {
  return (volumeGroup.logicalVolumes || []).findIndex((l) => l.mountPath === mountPath);
}

function generateName(mountPath: string): string {
  return mountPath === "/" ? "root" : mountPath.split("/").pop();
}

function create(data: Data.LogicalVolume): ConfigModel.LogicalVolume {
  return {
    ...data,
    filesystem: data.filesystem ? createFilesystem(data.filesystem) : undefined,
    size: data.size ? createSize(data.size) : undefined,
  };
}

function add(
  config: ConfigModel.Config,
  vgIndex: number,
  data: Data.LogicalVolume,
): ConfigModel.Config {
  config = configModel.clone(config);

  const volumeGroup = configModel.volumeGroup.find(config, vgIndex);
  if (!volumeGroup) return config;

  const logicalVolume = create(data);

  volumeGroup.logicalVolumes ||= [];
  volumeGroup.logicalVolumes.push(logicalVolume);

  return config;
}

function edit(
  config: ConfigModel.Config,
  vgIndex: number,
  lvMountPath: string,
  data: Data.LogicalVolume,
): ConfigModel.Config {
  config = configModel.clone(config);

  const volumeGroup = configModel.volumeGroup.find(config, vgIndex);
  if (!volumeGroup) return config;

  const lvIndex = findIndex(volumeGroup, lvMountPath);
  if (lvIndex === -1) return config;

  const oldLogicalVolume = volumeGroup.logicalVolumes[lvIndex];
  const newLogicalVolume = { ...oldLogicalVolume, ...create(data) };

  volumeGroup.logicalVolumes.splice(lvIndex, 1, newLogicalVolume);

  // If the edited logical volume now reuses an existing device, drop any other entry referring to
  // the same device (e.g., an entry only specifying it must be resized).
  if (newLogicalVolume.name) {
    volumeGroup.logicalVolumes = volumeGroup.logicalVolumes.filter(
      (l) => l === newLogicalVolume || l.name !== newLogicalVolume.name,
    );
  }

  return config;
}

function remove(config: ConfigModel.Config, vgName: string, mountPath: string): ConfigModel.Config {
  config = configModel.clone(config);

  const vgIndex = configModel.volumeGroup.findIndex(config, vgName);
  if (vgIndex === -1) return config;

  const volumeGroup = config.volumeGroups[vgIndex];

  const lvIndex = findIndex(volumeGroup, mountPath);
  if (lvIndex === -1) return config;

  volumeGroup.logicalVolumes.splice(lvIndex, 1);

  return config;
}

function convertToPartition(lv: ConfigModel.LogicalVolume): ConfigModel.Partition {
  return {
    mountPath: lv.mountPath,
    filesystem: lv.filesystem,
    size: lv.size,
  };
}

export default {
  generateName,
  create,
  add,
  edit,
  remove,
  convertToPartition,
};
