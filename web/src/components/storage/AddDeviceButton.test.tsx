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

import React from "react";
import { screen, within } from "@testing-library/react";
import { installerRender } from "~/test-utils";
import { _ } from "~/i18n";
import type { Storage } from "~/model/proposal";
import type { ConfigModel } from "~/model/storage/config-model";
import AddDeviceButton from "./AddDeviceButton";

const vda: Storage.Device = {
  sid: 59,
  class: "drive",
  name: "/dev/vda",
  drive: { type: "disk", info: { sdCard: false, boss: false } },
  block: {
    start: 1,
    size: 1e12,
    systems: ["Windows 11", "openSUSE Leap 15.2"],
    shrinking: { supported: false },
  },
};

const vdb: Storage.Device = {
  sid: 60,
  class: "drive",
  name: "/dev/vdb",
  drive: { type: "disk", info: { sdCard: false, boss: false } },
  block: {
    start: 1,
    size: 1e6,
    systems: [],
    shrinking: { supported: false },
  },
};

const md0: Storage.Device = {
  sid: 61,
  class: "mdRaid",
  name: "/dev/md0",
  description: "MD RAID 0",
  md: { level: "raid1", devices: [59, 60] },
  block: {
    start: 0,
    size: 2e12,
    encrypted: false,
    systems: [],
    shrinking: { supported: false },
  },
};

const vg0: Storage.Device = {
  sid: 62,
  class: "volumeGroup",
  name: "/dev/vg0",
  volumeGroup: { size: 1e12, physicalVolumes: [59] },
  logicalVolumes: [],
};

const vdaDrive: ConfigModel.Drive = {
  name: "/dev/vda",
  spacePolicy: "delete",
  partitions: [],
};

const vdbDrive: ConfigModel.Drive = {
  name: "/dev/vdb",
  spacePolicy: "delete",
  partitions: [],
};

const mockAddDrive = jest.fn();
const mockAddReusedMdRaid = jest.fn();
const mockUseModel = jest.fn();
const mockUseAvailableDevices = jest.fn();

jest.mock("~/hooks/model/system/storage", () => ({
  ...jest.requireActual("~/hooks/model/system/storage"),
  useAvailableDevices: () => mockUseAvailableDevices(),
  useDevices: () => [],
  useFlattenDevices: () => [],
}));

jest.mock("~/hooks/model/storage/config-model", () => ({
  ...jest.requireActual("~/hooks/model/storage/config-model"),
  useConfigModel: () => mockUseModel(),
  useAddDrive: () => mockAddDrive,
  useAddMdRaid: () => mockAddReusedMdRaid,
  useAddVolumeGroup: () => jest.fn(),
}));

describe("AddDeviceButton", () => {
  beforeEach(() => {
    mockUseModel.mockReturnValue({ drives: [], mdRaids: [], volumeGroups: [] });
    mockUseAvailableDevices.mockReturnValue([vda, vdb]);
  });

  it("keeps its own wording where the caller has nothing to add", () => {
    installerRender(<AddDeviceButton />);

    screen.getByRole("button", { name: "More devices" });
  });

  it("takes the words its surroundings need", () => {
    installerRender(<AddDeviceButton label={_("Add more devices")} />);

    screen.getByRole("button", { name: "Add more devices" });
    expect(screen.queryByRole("button", { name: "More devices" })).not.toBeInTheDocument();
  });

  it("is a button, not a menu", async () => {
    const { user } = installerRender(<AddDeviceButton />);
    const button = screen.getByRole("button", { name: "More devices" });
    expect(button).not.toHaveAttribute("aria-haspopup");
    expect(button).not.toHaveAttribute("aria-expanded");
    await user.click(button);
    expect(screen.queryByRole("menu")).toBeNull();
    const dialog = screen.getByRole("dialog");
    ["Disks", "RAID", "LVM"].forEach((name) => within(dialog).getByRole("tab", { name }));
  });

  describe("LVM tab", () => {
    it("links to the volume group creation page when there are no volume groups", async () => {
      const { user } = installerRender(<AddDeviceButton />);
      await user.click(screen.getByRole("button", { name: "More devices" }));
      const dialog = screen.getByRole("dialog");
      await user.click(within(dialog).getByRole("tab", { name: "LVM" }));
      const link = within(dialog).getByRole("link", { name: /Define a new LVM/ });
      expect(link).toHaveAttribute("href", "/storage/volume-groups/add");
    });

    it("links to the volume group creation page when there are volume groups", async () => {
      mockUseAvailableDevices.mockReturnValue([vda, vg0]);
      const { user } = installerRender(<AddDeviceButton />);
      await user.click(screen.getByRole("button", { name: "More devices" }));
      const dialog = screen.getByRole("dialog");
      await user.click(within(dialog).getByRole("tab", { name: "LVM" }));
      within(dialog).getByRole("row", { name: /vg0/ });
      const link = within(dialog).getByRole("link", { name: /Define a new LVM/ });
      expect(link).toHaveAttribute("href", "/storage/volume-groups/add");
    });
  });

  describe("when there are unused disks", () => {
    describe("and no disks have been configured yet", () => {
      it("allows users to add a new drive", async () => {
        const { user } = installerRender(<AddDeviceButton />);
        await user.click(screen.getByRole("button", { name: /More devices/ }));
        const dialog = screen.getByRole("dialog", { name: /Select a disk/ });
        const confirmButton = screen.getByRole("button", { name: /Add/ });
        const vdaItemRow = within(dialog).getByRole("row", { name: /vda/ });
        await user.click(within(vdaItemRow).getByRole("radio"));
        await user.click(confirmButton);
        expect(mockAddDrive).toHaveBeenCalledWith({ name: "/dev/vda", spacePolicy: "keep" });
      });

      it("shows intro text in the device selector", async () => {
        const { user } = installerRender(<AddDeviceButton />);
        await user.click(screen.getByRole("button", { name: /More devices/ }));
        within(screen.getByRole("dialog")).getByText("Start configuring a basic installation");
      });

      it("allows canceling the device selector without adding any device", async () => {
        const { user } = installerRender(<AddDeviceButton />);
        await user.click(screen.getByRole("button", { name: /More devices/ }));
        await user.click(screen.getByRole("button", { name: "Cancel" }));
        expect(screen.queryByRole("dialog")).toBeNull();
        expect(mockAddDrive).not.toHaveBeenCalled();
      });
    });

    describe("but some disks are already configured", () => {
      beforeEach(() => {
        mockUseModel.mockReturnValue({ drives: [vdaDrive], mdRaids: [], volumeGroups: [] });
      });

      it("allows users to add a new drive to an unused disk", async () => {
        const { user } = installerRender(<AddDeviceButton />);
        await user.click(screen.getByRole("button", { name: /More devices/ }));
        const dialog = screen.getByRole("dialog", { name: /Select another disk/ });
        const confirmButton = screen.getByRole("button", { name: /Add/ });
        expect(screen.queryByRole("row", { name: /vda/ })).toBeNull();
        const vdbItemRow = within(dialog).getByRole("row", { name: /vdb/ });
        await user.click(within(vdbItemRow).getByRole("radio"));
        await user.click(confirmButton);
        expect(mockAddDrive).toHaveBeenCalledWith({ name: "/dev/vdb", spacePolicy: "keep" });
      });
    });
  });

  describe("when there are no more unused disks", () => {
    beforeEach(() => {
      mockUseModel.mockReturnValue({ drives: [vdaDrive, vdbDrive], mdRaids: [], volumeGroups: [] });
    });

    it("keeps the button enabled and opens the popup", async () => {
      const { user } = installerRender(<AddDeviceButton />);
      const button = screen.getByRole("button", { name: /More devices/ });
      expect(button).toBeEnabled();
      await user.click(button);
      const dialog = screen.getByRole("dialog");
      expect(within(dialog).queryByRole("row", { name: /vd/ })).toBeNull();
      await user.click(within(dialog).getByRole("tab", { name: "LVM" }));
      within(dialog).getByRole("link", { name: /Define a new LVM/ });
    });
  });

  describe("when there are MD RAID devices available", () => {
    beforeEach(() => {
      mockUseAvailableDevices.mockReturnValue([vda, md0]);
    });

    it("allows adding an MD RAID device", async () => {
      const { user } = installerRender(<AddDeviceButton />);
      await user.click(screen.getByRole("button", { name: /More devices/ }));
      const dialog = screen.getByRole("dialog");
      await user.click(within(dialog).getByRole("tab", { name: "RAID" }));
      await user.click(screen.getByRole("button", { name: /Add/ }));
      expect(mockAddReusedMdRaid).toHaveBeenCalledWith({ name: "/dev/md0", spacePolicy: "keep" });
    });
  });
});
