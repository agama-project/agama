/*
 * Copyright (c) [2025] SUSE LLC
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
import ConnectionDetails from "~/components/network/ConnectionDetails";
import {
  BondMode,
  Connection,
  ConnectionMethod,
  ConnectionState,
  Device,
  DeviceState,
  WifiNetwork,
  Wireless,
} from "~/types/network";
import { CONNECTION_TYPE } from "~/utils/network";

jest.mock("~/components/network/InstallationOnlySwitch", () => () => (
  <div>InstallationOnlySwitch mock</div>
));

const mockDevice: Device = {
  name: "enp1s0",
  connection: "Network #1",
  type: CONNECTION_TYPE.ETHERNET,
  state: DeviceState.CONNECTED,
  addresses: [{ address: "192.168.69.201", prefix: 24 }],
  nameservers: ["192.168.69.100"],
  dnsSearchList: ["example.com"],
  gateway4: "192.168.69.4",
  gateway6: "192.168.69.6",
  method4: ConnectionMethod.AUTO,
  method6: ConnectionMethod.AUTO,
  macAddress: "AA:11:22:33:44::FF",
  routes4: [],
  routes6: [],
};
const mockAnotherDevice: Device = {
  name: "enp1s1",
  connection: "Network #1",
  type: CONNECTION_TYPE.ETHERNET,
  state: DeviceState.CONNECTED,
  addresses: [{ address: "192.168.69.101", prefix: 24 }],
  nameservers: ["192.168.69.50"],
  dnsSearchList: ["another.example.com"],
  gateway4: "192.168.69.70",
  gateway6: "192.168.69.80",
  method4: ConnectionMethod.AUTO,
  method6: ConnectionMethod.AUTO,
  macAddress: "47:3F:0C:DB:D9:71",
  // FIXME: provice a valid route for testing purpose
  // routes4: ["108.109.107.106"],
  routes4: [],
  routes6: [],
};

const mockConnection: Connection = new Connection("Network #1", {
  state: ConnectionState.ACTIVATED,
  iface: "enp1s0",
  method4: ConnectionMethod.AUTO,
  method6: ConnectionMethod.AUTO,
});

let mockNetworkDevices = [mockDevice];
const networkDevices = () => mockNetworkDevices;

jest.mock("~/hooks/model/system/network", () => ({
  ...jest.requireActual("~/hooks/model/system/network"),
  useDevices: () => networkDevices(),
  useWifiNetworks: (): WifiNetwork[] => [],
}));

describe("ConnectionDetails", () => {
  describe("Settings", () => {
    it("renders the connection settings (DCHP)", () => {
      installerRender(<ConnectionDetails connection={mockConnection} />);
      const section = screen.getByRole("region", { name: "Settings" });

      within(section).getByText("IPv4 auto");
      within(section).getByText("IPv6 auto");
      // None other settings set
      within(section).queryAllByText("None set");
    });

    it("renders 'None set' for IPv4 and IPv6 when no method is set", () => {
      const connection = new Connection("Network #1", {
        state: ConnectionState.ACTIVATED,
        iface: "enp1s0",
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Settings" });

      within(section).getByText("IPv4 None set");
      within(section).getByText("IPv6 None set");
    });

    it("renders the connection settings (static)", () => {
      installerRender(
        <ConnectionDetails
          connection={
            new Connection("Network #1", {
              state: ConnectionState.ACTIVATED,
              iface: "enp1s0",
              addresses: [{ address: "192.168.0.0", prefix: "24" }, { address: "192.168.20.20" }],
              gateway4: "100.100.100.4",
              gateway6: "200.200.200.6",
              nameservers: ["4.4.4.4"],
            })
          }
        />,
      );

      const section = screen.getByRole("region", { name: "Settings" });
      // IPs
      within(section).getByText("192.168.0.0/24");
      within(section).getByText("192.168.20.20");
      // Gateway 4
      within(section).getByText("100.100.100.4");
      // Gateway 6
      within(section).getByText("200.200.200.6");
      // DNS
      within(section).getByText("4.4.4.4");
    });

    it("renders the switch for making connection available only during installation", () => {
      installerRender(<ConnectionDetails connection={mockConnection} />);
      const section = screen.getByRole("region", { name: "Settings" });
      within(section).getByText("InstallationOnlySwitch mock");
    });

    it("renders link for editing connection", () => {
      installerRender(<ConnectionDetails connection={mockConnection} />);
      const section = screen.getByRole("region", { name: "Settings" });
      const editLink = within(section).getByRole("link", { name: "Edit connection settings" });
      expect(editLink).toHaveAttribute("href", "/network/connections/Network%20%231/edit");
    });
  });

  describe("Binding information in Settings", () => {
    it("renders information about the binding mode (all)", () => {
      installerRender(<ConnectionDetails connection={new Connection("Network #1")} />);
      const section = screen.getByRole("region", { name: "Settings" });
      within(section).getByText("Connection is available to all devices.");
    });

    it("renders information about the binding mode (to MAC)", () => {
      installerRender(
        <ConnectionDetails
          connection={new Connection("Network #1", { macAddress: "AA:11:22:33:44:FF" })}
        />,
      );
      const section = screen.getByRole("region", { name: "Settings" });
      within(section).getByText("Connection is bound to MAC address AA:11:22:33:44:FF.");
    });

    it("renders information about the binding mode (to device)", () => {
      installerRender(
        <ConnectionDetails connection={new Connection("Network #1", { iface: "enp1s0" })} />,
      );
      const section = screen.getByRole("region", { name: "Settings" });
      within(section).getByText("Connection is bound to device enp1s0.");
    });
  });

  describe("Network details", () => {
    it("renders the label of the Wi-Fi security", () => {
      const connection = new Connection("wlan0", {
        wireless: new Wireless({ ssid: "Office", security: "wpa-eap" }),
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Network" });

      within(section).getByText("Office");
      within(section).getByText("WPA & WPA2 Enterprise");
    });

    it("renders the Wi-Fi security as it is when it has no label", () => {
      const connection = new Connection("wlan0", {
        wireless: new Wireless({ ssid: "Office", security: "sae" }),
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Network" });

      within(section).getByText("sae");
    });
  });

  describe("Bridge details", () => {
    it("renders bridge details when STP is enabled", () => {
      const connection = new Connection("br0", {
        bridge: {
          stp: true,
          priority: 16384,
          forwardDelay: 10,
          helloTime: 2,
          maxAge: 20,
          ports: ["enp1s0", "enp1s1"],
        },
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Bridge" });

      within(section).getByText("Enabled");
      within(section).getByText("16384");
      within(section).getByText("10");
      within(section).getByText("2");
      within(section).getByText("20");
      within(section).getByText("enp1s0");
      within(section).getByText("enp1s1");
    });

    it("renders bridge details when STP is disabled", () => {
      const connection = new Connection("br0", {
        bridge: {
          stp: false,
          ports: ["enp1s0"],
          priority: 32768,
          forwardDelay: 15,
          helloTime: 2,
          maxAge: 20,
        },
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Bridge" });

      within(section).getByText("Disabled");
      within(section).getByText("enp1s0");

      // STP-related fields should be hidden
      expect(within(section).queryByText("Priority")).not.toBeInTheDocument();
      expect(within(section).queryByText("Forward delay")).not.toBeInTheDocument();
      expect(within(section).queryByText("Hello time")).not.toBeInTheDocument();
      expect(within(section).queryByText("Max message age")).not.toBeInTheDocument();

      // Values should also not be present
      expect(within(section).queryByText("32768")).not.toBeInTheDocument();
      expect(within(section).queryByText("15")).not.toBeInTheDocument();
      expect(within(section).queryByText("2")).not.toBeInTheDocument();
      expect(within(section).queryByText("20")).not.toBeInTheDocument();
    });

    it("renders 'None set' for optional fields when missing", () => {
      const connection = new Connection("br0", {
        bridge: {
          stp: false,
          ports: [],
        },
      });
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Bridge" });

      within(section).queryAllByText("None set");
    });
  });

  describe("Ports of a bond", () => {
    const port = new Connection("Port 1", { iface: "eth1" });
    const connection = new Connection("Bond 1", {
      iface: "bond0",
      bond: { mode: BondMode.ACTIVE_BACKUP, options: "", ports: [port, "eth2"] },
    });

    it("links each port that is a connection to its details", () => {
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Bond" });

      const link = within(section).getByRole("link", { name: "eth1" });
      expect(link).toHaveAttribute("href", "/network/connections/Port%201/details");
    });

    it("renders a port given only by name as plain text", () => {
      installerRender(<ConnectionDetails connection={connection} />);
      const section = screen.getByRole("region", { name: "Bond" });

      within(section).getByText("eth2");
      expect(within(section).queryByRole("link", { name: "eth2" })).not.toBeInTheDocument();
    });
  });

  describe("when the connection is a port", () => {
    const controller = new Connection("Bond 1", {
      iface: "bond0",
      bond: { mode: BondMode.ACTIVE_BACKUP, options: "", ports: [] },
    });

    it("links its controller from the settings", () => {
      installerRender(<ConnectionDetails connection={mockConnection} controller={controller} />);
      const section = screen.getByRole("region", { name: "Settings" });

      within(section).getByText("Controller");
      const link = within(section).getByRole("link", { name: "bond0" });
      expect(link).toHaveAttribute("href", "/network/connections/Bond%201/details");
    });

    it("does not render the IP settings, which a port does not have", () => {
      installerRender(<ConnectionDetails connection={mockConnection} controller={controller} />);
      const section = screen.getByRole("region", { name: "Settings" });

      expect(within(section).queryByText("Mode")).not.toBeInTheDocument();
      expect(within(section).queryByText("IP Addresses")).not.toBeInTheDocument();
      expect(within(section).queryByText("DNS")).not.toBeInTheDocument();
      within(section).getByText("Binding");
      within(section).getByRole("link", { name: "Edit connection settings" });
    });

    describe("and a device uses it", () => {
      beforeEach(() => {
        mockNetworkDevices = [mockDevice];
      });

      it("does not render the IP settings of the device either", () => {
        installerRender(<ConnectionDetails connection={mockConnection} controller={controller} />);
        const section = screen.getByRole("region", { name: "Connected device" });

        within(section).getByText("enp1s0");
        within(section).getByText(DeviceState.CONNECTED);
        within(section).getByText("AA:11:22:33:44::FF");
        expect(within(section).queryByText("Gateway")).not.toBeInTheDocument();
        expect(within(section).queryByText("IP Addresses")).not.toBeInTheDocument();
        expect(within(section).queryByText("192.168.69.201/24")).not.toBeInTheDocument();
        expect(within(section).queryByText("DNS")).not.toBeInTheDocument();
        expect(within(section).queryByText("DNS search domains")).not.toBeInTheDocument();
        expect(within(section).queryByText("Routes")).not.toBeInTheDocument();
      });
    });
  });

  describe("when the connection is not a port", () => {
    it("does not render any controller", () => {
      installerRender(<ConnectionDetails connection={mockConnection} />);
      const section = screen.getByRole("region", { name: "Settings" });

      expect(within(section).queryByText("Controller")).not.toBeInTheDocument();
      within(section).getByText("Mode");
    });
  });

  describe("Connected devices", () => {
    describe("when there is none device connected", () => {
      beforeEach(() => {
        mockNetworkDevices = [];
      });

      it("renders information about no devices using the connection", () => {
        installerRender(<ConnectionDetails connection={mockConnection} />);
        const section = screen.getByRole("region", { name: "Connected devices" });
        within(section).getByText("No device is currently using this connection.");
      });
    });

    describe("when there is only one device connected", () => {
      beforeEach(() => {
        mockNetworkDevices = [mockDevice];
      });

      it("renders title in singluar along with device data", () => {
        installerRender(<ConnectionDetails connection={mockConnection} />);
        const section = screen.getByRole("region", { name: "Connected device" });
        within(section).getByText("enp1s0");
        within(section).getByText("AA:11:22:33:44::FF");
        within(section).getByText("192.168.69.100");
        within(section).getByText("192.168.69.4");
        within(section).getByText("192.168.69.6");
        within(section).getByText("AA:11:22:33:44::FF");
      });
    });

    describe("when there are multiple devices connected", () => {
      beforeEach(() => {
        mockNetworkDevices = [mockDevice, mockAnotherDevice];
      });

      it("renders title in plurarl and devices data in tabs", async () => {
        const { user } = installerRender(<ConnectionDetails connection={mockConnection} />);
        const section = screen.getByRole("region", { name: "Connected devices" });
        const enp1s0DeviceTab = within(section).getByRole("tab", { name: "enp1s0" });
        const enp1s1DeviceTab = within(section).getByRole("tab", { name: "enp1s1" });

        const enp1s0panel = within(section).getByRole("tabpanel", { name: "enp1s0" });
        within(enp1s0panel).getByText("enp1s0");
        within(enp1s0panel).getByText("192.168.69.201/24");
        within(enp1s0panel).getByText("192.168.69.100");
        within(enp1s0panel).getByText("192.168.69.4");
        within(enp1s0panel).getByText("192.168.69.6");
        within(enp1s0panel).getByText("AA:11:22:33:44::FF");

        await user.click(enp1s1DeviceTab);
        const enp1s1panel = within(section).getByRole("tabpanel", { name: "enp1s1" });

        within(enp1s1panel).getByText("enp1s1");
        within(enp1s1panel).getByText("192.168.69.101/24");
        within(enp1s1panel).getByText("192.168.69.70");
        within(enp1s1panel).getByText("192.168.69.80");
        within(enp1s1panel).getByText("47:3F:0C:DB:D9:71");

        await user.click(enp1s0DeviceTab);

        within(enp1s0panel).getByText("enp1s0");
        within(enp1s0panel).getByText("192.168.69.201/24");
        within(enp1s0panel).getByText("192.168.69.100");
        within(enp1s0panel).getByText("192.168.69.4");
        within(enp1s0panel).getByText("192.168.69.6");
        within(enp1s0panel).getByText("AA:11:22:33:44::FF");
      });
    });
  });
});
