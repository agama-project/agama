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

import React, { useEffect, useState } from "react";
import { Button } from "@patternfly/react-core";
import { useAvailableDevices } from "~/hooks/model/system/storage";
import {
  useConfigModel,
  useAddDrive,
  useAddMdRaid,
  useAddVolumeGroup,
} from "~/hooks/model/storage/config-model";
import { sprintf } from "sprintf-js";
import { _, n_ } from "~/i18n";
import DeviceSelectorModal from "./DeviceSelectorModal";
import { isDrive, isMd, isVolumeGroup } from "~/model/storage/device";
import configModel from "~/model/storage/config-model";
import { Icon } from "../layout";
import { useDeviceDetails } from "~/components/storage/shared/use-device-details";
import type { DetailsCollection } from "~/components/storage/shared/use-device-details";
import type { Storage } from "~/model/system";
import type { TranslatedString } from "~/i18n";

const AddDeviceTitle = ({ withRaids, withLvm, usedCount }) => {
  if (withRaids || withLvm) {
    if (usedCount === 0) return _("Select an existing device");
    return _("Select another existing device");
  }

  if (usedCount === 0) return _("Select a disk");
  return _("Select another disk");
};

const AddDeviceDescription = ({ withRaids, withLvm, usedCount }) => {
  if (usedCount) {
    if (withRaids || withLvm)
      return sprintf(
        n_(
          "Extend the installation beyond the currently selected device",
          "Extend the installation beyond the current %d devices",
          usedCount,
        ),
        usedCount,
      );

    return sprintf(
      n_(
        "Extend the installation beyond the currently selected disk",
        "Extend the installation beyond the current %d disks",
        usedCount,
      ),
      usedCount,
    );
  }

  return _("Start configuring a basic installation");
};

/** An existing device just picked, until the configuration holds it. */
type Picked = { collection: DetailsCollection; name: string };

export type AddDeviceButtonProps = {
  /** The toggle label. */
  label?: TranslatedString;
};

/** Button that opens a popup to pick more devices to configure. */
export default function AddDeviceButton({
  label = _("More devices"),
}: AddDeviceButtonProps): React.ReactNode {
  const [deviceSelectorOpen, setDeviceSelectorOpen] = useState(false);
  const openDeviceSelector = () => setDeviceSelectorOpen(true);
  const closeDeviceSelector = () => setDeviceSelectorOpen(false);

  const { openDetails } = useDeviceDetails();
  const [picked, setPicked] = useState<Picked | null>(null);

  const config = useConfigModel();
  const addDrive = useAddDrive();
  const addMdRaid = useAddMdRaid();
  const addVolumeGroup = useAddVolumeGroup();
  const allDevices = useAvailableDevices();

  const usedDevicesNames = configModel.devices(config).map((d) => d.name);
  const usedDevicesCount = usedDevicesNames.length;
  const availableDevices = allDevices.filter((d) => !usedDevicesNames.includes(d.name));
  const disks = availableDevices.filter(isDrive);
  const mdRaids = availableDevices.filter(isMd);
  const volumeGroups = availableDevices.filter(isVolumeGroup);
  const withRaids = !!allDevices.filter((d) => isMd(d)).length;
  const withLvm = !!allDevices.filter((d) => isVolumeGroup(d)).length;

  const addDevice = (device: Storage.Device) => {
    if (isDrive(device)) {
      addDrive({ name: device.name, spacePolicy: "keep" });
      setPicked({ collection: "drives", name: device.name });
    }

    if (isMd(device)) {
      addMdRaid({ name: device.name, spacePolicy: "keep" });
      setPicked({ collection: "mdRaids", name: device.name });
    }

    if (isVolumeGroup(device)) {
      addVolumeGroup({ name: device.name, spacePolicy: "keep" }, false);
      setPicked({ collection: "volumeGroups", name: device.name });
    }
  };

  /* Opens the panel on a picked device, once the configuration holds it:
     before that, the address would be dropped as stale. */
  useEffect(() => {
    if (!picked) return;

    const index = (config?.[picked.collection] || []).findIndex((e) => e.name === picked.name);
    if (index < 0) return;

    setPicked(null);
    openDetails({ collection: picked.collection, index });
  }, [picked, config, openDetails]);

  const lvmLinkText = allDevices.length
    ? _("Define a new LVM on top of one or several disks")
    : _("Define a new LVM on the disk");

  return (
    <>
      <Button variant="secondary" icon={<Icon name="add_circle" />} onClick={openDeviceSelector}>
        {label}
      </Button>
      {deviceSelectorOpen && (
        <DeviceSelectorModal
          disks={disks}
          mdRaids={mdRaids}
          volumeGroups={volumeGroups}
          title={
            <AddDeviceTitle withRaids={withRaids} withLvm={withLvm} usedCount={usedDevicesCount} />
          }
          intro={
            <AddDeviceDescription
              withRaids={withRaids}
              withLvm={withLvm}
              usedCount={usedDevicesCount}
            />
          }
          tabIntros={{
            disks: _("Choose a disk to define partitions or to mount"),
            mdRaids: _("Choose a RAID device to define partitions or to mount"),
            volumeGroups: _("Choose a volume group to define logical volumes"),
          }}
          newDeviceLinkTexts={{ volumeGroups: lvmLinkText }}
          onCancel={closeDeviceSelector}
          onConfirm={([device]) => {
            addDevice(device);
            closeDeviceSelector();
          }}
        />
      )}
    </>
  );
}
