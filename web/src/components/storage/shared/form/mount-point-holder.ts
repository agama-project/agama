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
import { baseName, formattedPath } from "~/components/storage/utils";
import { _ } from "~/i18n";

import type { ConfigModel, MountPathHolder } from "~/model/storage/config-model";
import type { MountPointFields } from "./fields";

/** A holder that can give its mount point up: a partition or a logical volume. */
export type ReleasableHolder = Exclude<MountPathHolder, { kind: "device" }>;

/**
 * What else holds a mount point, when the mount point is taken and its holder
 * can give it up. A disk or RAID used as a whole cannot, so it is left to the
 * mount point validation.
 *
 * @param usedMountPoints - Mount points other devices use.
 */
export function mountPointHolder(
  config: ConfigModel.Config | null | undefined,
  usedMountPoints: string[],
  mountPoint: string,
): ReleasableHolder | null {
  if (!config || !usedMountPoints.includes(mountPoint)) return null;

  const holder = configModel.findMountPathHolder(config, mountPoint);
  return configModel.canReleaseMountPath(holder) ? holder : null;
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
export function holderTitle(mountPoint: string, holder: ReleasableHolder) {
  switch (holder.kind) {
    case "newPartition":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a disk (e.g. "sda").
        _("%1$s is already assigned to a new partition on %2$s"),
        formattedPath(mountPoint),
        baseName(holder.deviceName),
      );
    case "existingPartition":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a partition (e.g. "sda2").
        _("%1$s is already assigned to %2$s"),
        formattedPath(mountPoint),
        baseName(holder.partitionName),
      );
    case "newLogicalVolume":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a volume group (e.g. "system").
        _("%1$s is already assigned to a new logical volume in %2$s"),
        formattedPath(mountPoint),
        holder.deviceName,
      );
    case "existingLogicalVolume":
      return sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a logical volume (e.g. "home"), %3$s its
        // volume group (e.g. "system").
        _("%1$s is already assigned to the logical volume %2$s in %3$s"),
        formattedPath(mountPoint),
        baseName(holder.logicalVolumeName),
        holder.deviceName,
      );
  }
}
