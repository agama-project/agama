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
import type { Storage } from "~/model/system";
import DeviceSelectorModal from "./DeviceSelectorModal";

jest.mock("~/hooks/model/system/storage", () => ({
  ...jest.requireActual("~/hooks/model/system/storage"),
  useDevices: () => [],
  useFlattenDevices: () => [],
}));

const sda: Storage.Device = {
  sid: 59,
  class: "drive",
  name: "/dev/sda",
  description: "SDA drive",
  drive: {
    model: "Micron 1100 SATA",
    vendor: "Micron",
    bus: "IDE",
    busId: "",
    transport: "usb",
    drivers: ["ahci", "mmcblk"],
    info: { boss: false, sdCard: true },
  },
  block: {
    start: 1,
    size: 1024,
    encrypted: false,
    systems: [],
    shrinking: { supported: false },
  },
};

const sdb: Storage.Device = {
  sid: 62,
  class: "drive",
  name: "/dev/sdb",
  description: "SDB drive",
  drive: {
    model: "Samsung Evo 8 Pro",
    vendor: "Samsung",
    bus: "IDE",
    busId: "",
    transport: "",
    info: { boss: false, sdCard: false },
  },
  block: {
    start: 1,
    size: 2048,
    encrypted: false,
    systems: [],
    shrinking: { supported: false },
  },
};

const md0: Storage.Device = {
  sid: 70,
  class: "mdRaid",
  name: "/dev/md0",
  description: "MD RAID 0",
  md: { level: "raid1", devices: [1, 2] },
  block: {
    start: 0,
    size: 10240,
    encrypted: false,
    systems: [],
    shrinking: { supported: false },
  },
};

const vg0: Storage.Device = {
  sid: 80,
  class: "volumeGroup",
  name: "/dev/vg0",
  description: "Volume group 0",
  volumeGroup: { size: 51200, physicalVolumes: [1, 2] },
  logicalVolumes: [],
};

const onCancelMock = jest.fn();
const onConfirmMock = jest.fn();

describe("DeviceSelectorModal", () => {
  it("renders a modal dialog", () => {
    installerRender(
      <DeviceSelectorModal
        disks={[sda, sdb]}
        title="Select a device"
        onCancel={onCancelMock}
        onConfirm={onConfirmMock}
      />,
    );
    screen.getByRole("dialog", { name: "Select a device" });
  });

  it("shows Disks, RAID, and LVM tabs", () => {
    installerRender(
      <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
    );
    screen.getByRole("tab", { name: "Disks" });
    screen.getByRole("tab", { name: "RAID" });
    screen.getByRole("tab", { name: "LVM" });
  });

  it("shows a description hinting at the tabbed layout", () => {
    installerRender(
      <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
    );
    screen.getByText(/Use the tabs to browse/);
  });

  describe("tabs", () => {
    it("does not render the tabs left out", () => {
      installerRender(
        <DeviceSelectorModal
          tabs={["disks", "volumeGroups"]}
          disks={[sda]}
          mdRaids={[md0]}
          volumeGroups={[vg0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByRole("tab", { name: "Disks" });
      screen.getByRole("tab", { name: "LVM" });
      expect(screen.queryByRole("tab", { name: "RAID" })).not.toBeInTheDocument();
      screen.getByText("Use the tabs to browse the available devices.");
    });

    it("renders the tabs in the same order whatever the order they are given in", () => {
      installerRender(
        <DeviceSelectorModal
          tabs={["volumeGroups", "mdRaids", "disks"]}
          disks={[sda]}
          mdRaids={[md0]}
          volumeGroups={[vg0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
        "Disks",
        "RAID",
        "LVM",
      ]);
    });

    it("renders the only tab left as content, with no tab bar", () => {
      installerRender(
        <DeviceSelectorModal
          tabs={["disks"]}
          disks={[sda, sdb]}
          mdRaids={[md0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
      expect(screen.queryByText(/Use the tabs to browse/)).not.toBeInTheDocument();
      screen.getByRole("row", { name: /sda/ });
      expect(screen.queryByRole("row", { name: /md0/ })).not.toBeInTheDocument();
    });

    it("ignores an initial tab that is not rendered", () => {
      installerRender(
        <DeviceSelectorModal
          tabs={["disks", "volumeGroups"]}
          initialTab="mdRaids"
          disks={[sda]}
          mdRaids={[md0]}
          volumeGroups={[vg0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "Disks" })).toHaveAttribute("aria-selected", "true");
    });

    it("selects the first device of the rendered tabs when none is given", () => {
      installerRender(
        <DeviceSelectorModal
          tabs={["volumeGroups"]}
          disks={[sda]}
          volumeGroups={[vg0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByRole("button", { name: /Add vg0/ });
    });

    it("shows the side effects of the tab of the device picked, once the tab is rendered", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          tabs={["disks", "volumeGroups"]}
          disks={[sda]}
          volumeGroups={[vg0]}
          selected={sda}
          sideEffects={{ volumeGroups: "The volume group will be used." }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByText("The volume group will be used.")).not.toBeInTheDocument();
      // Switching to the LVM tab picks its first device, which is not the given one.
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByText("The volume group will be used.");
    });
  });

  it("renders the intro content above the tabs", () => {
    installerRender(
      <DeviceSelectorModal
        intro={<p>Introductory text</p>}
        title="Select"
        onCancel={onCancelMock}
        onConfirm={onConfirmMock}
      />,
    );
    screen.getByText("Introductory text");
  });

  describe("initial tab", () => {
    it("opens the Disks tab by default", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "Disks" })).toHaveAttribute("aria-selected", "true");
    });

    it("opens the tab matching initialTab", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          mdRaids={[md0]}
          initialTab="mdRaids"
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "RAID" })).toHaveAttribute("aria-selected", "true");
    });

    it("opens the tab containing the selected device", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          volumeGroups={[vg0]}
          selected={vg0}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "LVM" })).toHaveAttribute("aria-selected", "true");
    });

    it("opens the tab of the auto-selected device when no device is given", () => {
      installerRender(
        <DeviceSelectorModal
          mdRaids={[md0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "RAID" })).toHaveAttribute("aria-selected", "true");
    });
  });

  describe("sideEffectsAlert", () => {
    it("shows the disks alert in the footer when the selection differs from the given device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          selected={sda}
          sideEffects={{ disks: <p>Disk selection note</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      const sdbRow = screen.getByRole("row", { name: /sdb/ });
      await user.click(within(sdbRow).getByRole("radio"));
      screen.getByText("Disk selection note");
    });

    it("shows the RAID alert in the footer when the selection differs from the given device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          mdRaids={[md0]}
          selected={sda}
          sideEffects={{ mdRaids: <p>RAID selection note</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      const mdRow = screen.getByRole("row", { name: /md0/ });
      await user.click(within(mdRow).getByRole("radio"));
      screen.getByText("RAID selection note");
    });

    it("shows the LVM alert in the footer when the selection differs from the given device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          volumeGroups={[vg0]}
          selected={sda}
          sideEffects={{ volumeGroups: <p>LVM selection note</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      const vgRow = screen.getByRole("row", { name: /vg0/ });
      await user.click(within(vgRow).getByRole("radio"));
      screen.getByText("LVM selection note");
    });

    it("does not show the alert when the selection matches the given device", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          selected={sda}
          sideEffects={{ disks: <p>Disk selection note</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByText("Disk selection note")).toBeNull();
    });
  });

  describe("empty states", () => {
    it("shows an empty state in the Disks tab when no disks are given", () => {
      installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      screen.getByText("No disks found");
    });

    it("shows an empty state in the RAID tab when no RAID devices are given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByText("No RAID devices found");
    });

    it("shows an empty state in the LVM tab when no volume groups are given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByText("No LVM volume groups found");
    });

    it("shows the create link in the empty LVM state when newVolumeGroupLinkText is given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          newDeviceLinkTexts={{ volumeGroups: "Define a new LVM" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByRole("link", { name: "Define a new LVM" });
    });

    it("does not show a create link in the empty LVM state when newVolumeGroupLinkText is not given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      expect(screen.queryByRole("link", { name: /create/i })).toBeNull();
    });

    it("does not show a create link in the empty RAID state", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      expect(screen.queryByRole("link", { name: /create/i })).toBeNull();
    });
  });

  describe("LVM tab with volume groups", () => {
    it("shows the create link when newVolumeGroupLinkText is given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          volumeGroups={[vg0]}
          newDeviceLinkTexts={{ volumeGroups: "Define a new LVM" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByRole("link", { name: "Define a new LVM" });
    });

    it("does not show a create link when newVolumeGroupLinkText is not given", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          volumeGroups={[vg0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      expect(screen.queryByRole("link", { name: /create/i })).toBeNull();
    });
  });

  describe("autoSelectOnTabChange", () => {
    it("auto-selects the first device of the new tab by default", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          mdRaids={[md0]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByRole("button", { name: /Add.*md0/ });
    });

    it("clears the selection when switching to an empty tab by default", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          selected={sda}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByRole("button", { name: "Change" });
    });

    it("keeps the current selection when false", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          mdRaids={[md0]}
          autoSelectOnTabChange={false}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByRole("button", { name: /Add.*sda/ });
    });
  });

  describe("tabIntros", () => {
    it("shows intro text in the Disks tab when devices are present", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          tabIntros={{ disks: <p>Disk intro text</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByText("Disk intro text");
    });

    it("shows intro text in the RAID tab when devices are present", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          mdRaids={[md0]}
          tabIntros={{ mdRaids: <p>RAID intro text</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByText("RAID intro text");
    });

    it("shows intro text in the LVM tab when devices are present", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          volumeGroups={[vg0]}
          tabIntros={{ volumeGroups: <p>LVM intro text</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByText("LVM intro text");
    });

    it("does not show intro text when tab is empty", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          tabIntros={{ mdRaids: <p>RAID intro text</p> }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      expect(screen.queryByText("RAID intro text")).toBeNull();
    });
  });

  describe("custom empty states", () => {
    it("shows custom empty state title for Disks tab", () => {
      installerRender(
        <DeviceSelectorModal
          emptyStateTitles={{ disks: "Custom disk title" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByText("Custom disk title");
    });

    it("shows custom empty state body for RAID tab", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          emptyStateBodies={{ mdRaids: "Custom RAID body text" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByText("Custom RAID body text");
    });

    it("shows custom empty state for LVM tab", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          emptyStateTitles={{ volumeGroups: "No VGs available" }}
          emptyStateBodies={{ volumeGroups: "Cannot format volume groups" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByText("No VGs available");
      screen.getByText("Cannot format volume groups");
    });

    it("falls back to default empty state when custom not provided", () => {
      installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      screen.getByText("No disks found");
      screen.getByText("No disks are available for selection.");
    });
  });

  describe("newDeviceLinkTexts", () => {
    // RAID device creation is not yet implemented (no STORAGE.mdRaid.add route exists)
    it.skip("shows create link for RAID in empty state", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          newDeviceLinkTexts={{ mdRaids: "Create new RAID" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByRole("link", { name: "Create new RAID" });
    });

    it("shows create link for LVM in empty state", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          newDeviceLinkTexts={{ volumeGroups: "Create new LVM" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByRole("link", { name: "Create new LVM" });
    });

    // RAID device creation is not yet implemented (no STORAGE.mdRaid.add route exists)
    it.skip("shows create link for RAID when devices exist", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          mdRaids={[md0]}
          newDeviceLinkTexts={{ mdRaids: "Add another RAID" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      screen.getByRole("link", { name: "Add another RAID" });
    });

    it("shows both tabIntros and newDeviceLinkTexts together", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          volumeGroups={[vg0]}
          tabIntros={{ volumeGroups: <p>Choose a volume group</p> }}
          newDeviceLinkTexts={{ volumeGroups: "Create new VG" }}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("tab", { name: "LVM" }));
      screen.getByText("Choose a volume group");
      screen.getByRole("link", { name: "Create new VG" });
    });
  });

  describe("selectionMode multiple", () => {
    const rowCheckbox = (name: RegExp) =>
      within(screen.getByRole("row", { name })).getByRole("checkbox");

    beforeEach(() => {
      onConfirmMock.mockClear();
    });

    it("lets the user pick devices with checkboxes", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryAllByRole("radio")).toHaveLength(0);
      expect(screen.getAllByRole("checkbox")).toHaveLength(2);
    });

    it("does not select any device on the user's behalf", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(rowCheckbox(/sda/)).not.toBeChecked();
      expect(rowCheckbox(/sdb/)).not.toBeChecked();
    });

    it("starts with the given devices selected", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          selected={[sdb]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(rowCheckbox(/sda/)).not.toBeChecked();
      expect(rowCheckbox(/sdb/)).toBeChecked();
    });

    it("opens the tab of the first given device", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda]}
          mdRaids={[md0]}
          selected={[md0, sda]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.getByRole("tab", { name: "RAID" })).toHaveAttribute("aria-selected", "true");
    });

    it("confirms the picked devices", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(rowCheckbox(/sdb/));
      await user.click(rowCheckbox(/sda/));
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sdb, sda]);
    });

    it("confirms the given devices when they are left as they are", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          selected={[sda]}
          title="Select"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sda]);
      expect(onCancelMock).not.toHaveBeenCalled();
    });

    it("lets the user unselect a device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          selected={[sda, sdb]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(rowCheckbox(/sda/));
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sdb]);
    });

    it("keeps the selection when switching tabs, and confirms devices of every tab", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda]}
          mdRaids={[md0]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(rowCheckbox(/sda/));
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      // Nothing is selected in the new tab on the user's behalf either
      expect(rowCheckbox(/md0/)).not.toBeChecked();
      await user.click(rowCheckbox(/md0/));
      await user.click(screen.getByRole("tab", { name: "Disks" }));
      expect(rowCheckbox(/sda/)).toBeChecked();
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sda, md0]);
    });

    it("lets the user pick devices of the tabs rendered, leaving the others out", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          tabs={["disks", "mdRaids"]}
          disks={[sda]}
          mdRaids={[md0]}
          volumeGroups={[vg0]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByRole("tab", { name: "LVM" })).not.toBeInTheDocument();
      await user.click(rowCheckbox(/sda/));
      await user.click(screen.getByRole("tab", { name: "RAID" }));
      await user.click(rowCheckbox(/md0/));
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sda, md0]);
    });

    it("lets the user pick devices when a single tab is left, with no tab bar", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          tabs={["disks"]}
          disks={[sda, sdb]}
          mdRaids={[md0]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
      expect(screen.getAllByRole("checkbox")).toHaveLength(2);
      await user.click(rowCheckbox(/sdb/));
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([sdb]);
    });

    it("can be confirmed with no device selected", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda]}
          selected={[sda]}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(rowCheckbox(/sda/));
      expect(screen.getByRole("button", { name: "Accept" })).toBeEnabled();
      await user.click(screen.getByRole("button", { name: "Accept" }));
      expect(onConfirmMock).toHaveBeenCalledWith([]);
    });

    it("does not show the hint to select a device", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByText("Select a device")).toBeNull();
    });

    it("does not show the side effects of the selection", () => {
      installerRender(
        <DeviceSelectorModal
          selectionMode="multiple"
          disks={[sda, sdb]}
          selected={[sda]}
          sideEffects={{ disks: "Something will happen" }}
          title="Select devices"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      expect(screen.queryByText("Something will happen")).toBeNull();
    });
  });

  describe("actions", () => {
    it("triggers onCancel when user selects Cancel", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("button", { name: "Cancel" }));
      expect(onCancelMock).toHaveBeenCalled();
    });

    it("shows 'Add' when there is no prior device", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda]}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByRole("button", { name: /Add/ });
    });

    it("shows 'Keep' when the selection matches the given device", () => {
      installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          selected={sda}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      screen.getByRole("button", { name: /Keep/ });
    });

    it("closes without confirming when the user keeps the given device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          selected={sda}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      await user.click(screen.getByRole("button", { name: /Keep/ }));
      expect(onCancelMock).toHaveBeenCalled();
      expect(onConfirmMock).not.toHaveBeenCalled();
    });

    it("shows 'Change to' when the selection differs from the given device", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          selected={sda}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      const sdbRow = screen.getByRole("row", { name: /sdb/ });
      await user.click(within(sdbRow).getByRole("radio"));
      screen.getByRole("button", { name: /Change to/ });
    });

    it("shows a 'Select a device' hint when no devices are available", () => {
      installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      screen.getByText("Select a device");
    });

    it("keeps 'Add' focusable but inert when no device is selected", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal title="Select" onCancel={onCancelMock} onConfirm={onConfirmMock} />,
      );
      const add = screen.getByRole("button", { name: "Add" });
      expect(add).toHaveAttribute("aria-disabled", "true");
      expect(add).toHaveAccessibleDescription(/Select a device/);
      await user.click(add);
      expect(onConfirmMock).not.toHaveBeenCalled();
    });

    it("triggers onConfirm with the selected device when the user confirms", async () => {
      const { user } = installerRender(
        <DeviceSelectorModal
          disks={[sda, sdb]}
          selected={sda}
          title="Select a device"
          onCancel={onCancelMock}
          onConfirm={onConfirmMock}
        />,
      );
      const sdbRow = screen.getByRole("row", { name: /sdb/ });
      await user.click(within(sdbRow).getByRole("radio"));
      await user.click(screen.getByRole("button", { name: /Change to/ }));
      expect(onConfirmMock).toHaveBeenCalledWith([sdb]);
    });
  });
});
