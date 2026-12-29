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

import { sprintf } from "sprintf-js";
import configModel from "~/model/storage/config-model";
import { baseName, formattedName, formattedPath } from "~/components/storage/utils";
import { _ } from "~/i18n";

import type { ConfigModel, MountPathHolder } from "~/model/storage/config-model";
import type { MountPointFields } from "./fields";

/**
 * What else holds a mount point, when the mount point is taken.
 *
 * @param usedMountPoints - Mount points other devices use.
 */
export function mountPointHolder(
  config: ConfigModel.Config | null | undefined,
  usedMountPoints: string[],
  mountPoint: string,
): MountPathHolder | null {
  if (!config || !usedMountPoints.includes(mountPoint)) return null;

  return configModel.findMountPathHolder(config, mountPoint);
}

/**
 * Whether the user chose to take the mount point over from where it is
 * assigned now. The choice counts only for the mount point it was made for,
 * which is also the one the user finished entering.
 */
export function isReassigning(
  fields: MountPointFields,
  usedMountPoints: string[],
  config?: ConfigModel.Config | null,
) {
  const { mountPoint, committedMountPoint, reassignedMountPoint } = fields;
  if (reassignedMountPoint !== mountPoint || committedMountPoint !== mountPoint) return false;

  return !!mountPointHolder(config, usedMountPoints, mountPoint);
}

/**
 * Says what a mount point is assigned to, one whole sentence per kind of
 * holder so each translates on its own.
 */
export function holderTitle(mountPoint: string, holder: MountPathHolder) {
  switch (holder.kind) {
    case "newPartition":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a disk (e.g. "sda").
        _("%1$s is already assigned to a new partition on %2$s"),
        formattedPath(mountPoint),
        baseName(holder.deviceName),
      );
    case "existingPartition":
    case "device":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a partition or a disk (e.g. "sda2", "sdb").
        _("%1$s is already assigned to %2$s"),
        formattedPath(mountPoint),
        baseName(holder.kind === "device" ? holder.deviceName : holder.partitionName),
      );
    case "newLogicalVolume":
      if (!holder.lvName) {
        return sprintf(
          // TRANSLATORS: %1$s is a mount point, %2$s a volume group (e.g. "system").
          _("%1$s is already assigned to a new logical volume in the volume group %2$s"),
          formattedPath(mountPoint),
          formattedName(holder.deviceName),
        );
      }

      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a logical volume (e.g. "root"), %3$s its
        // volume group (e.g. "system").
        _("%1$s is already assigned to the new logical volume %2$s in the volume group %3$s"),
        formattedPath(mountPoint),
        formattedName(holder.lvName),
        formattedName(holder.deviceName),
      );
    case "existingLogicalVolume":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a logical volume (e.g. "home"), %3$s its
        // volume group (e.g. "system").
        _("%1$s is already assigned to the logical volume %2$s in the volume group %3$s"),
        formattedPath(mountPoint),
        formattedName(baseName(holder.logicalVolumeName)),
        formattedName(holder.deviceName),
      );
  }
}
