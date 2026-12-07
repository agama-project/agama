/*
 * Copyright (c) [2022-2026] SUSE LLC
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
import { screen } from "@testing-library/react";
import { getAnnouncements, installerRender, mockNavigateFn } from "~/test-utils";
import { Connection, ConnectionMethod, WifiNetworkStatus, Wireless } from "~/types/network";
import WifiConnectionForm from "./Form";

import type { UserEvent } from "@testing-library/user-event";

const mockUpdateConnection = jest.fn();
const mockUseWifiNetworks = jest.fn();

jest.mock("~/hooks/model/config/network", () => ({
  ...jest.requireActual("~/hooks/model/config/network"),
  useConnectionMutation: () => ({
    mutateAsync: mockUpdateConnection,
  }),
}));

jest.mock("~/hooks/model/system/network", () => ({
  ...jest.requireActual("~/hooks/model/system/network"),
  useNetworkChanges: jest.fn(),
  useWifiNetworks: () => mockUseWifiNetworks(),
}));

const visibleNetwork = {
  ssid: "Visible Network",
  hidden: false,
  deviceName: "wlan0",
  status: WifiNetworkStatus.NOT_CONFIGURED,
  hwAddress: "00:EB:D8:17:6B:56",
  security: ["WPA2", "PSK"],
  strength: 85,
};

const publicNetwork = {
  ...visibleNetwork,
  ssid: "Public Network",
  security: [],
};

const enterpriseNetwork = {
  ...visibleNetwork,
  ssid: "Enterprise Network",
  security: ["WPA2", "802.1X"],
};

const mixedNetwork = {
  ...visibleNetwork,
  ssid: "Mixed Network",
  security: ["WPA2", "PSK", "802.1X"],
};

/** Opens the dropdown with the given label and chooses the given option. */
const choose = async (user: UserEvent, label: string, option: string) => {
  await user.click(screen.getByLabelText(label));
  await user.click(screen.getByRole("option", { name: option }));
};

describe("WifiConnectionForm", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    mockUpdateConnection.mockResolvedValue(undefined);
    mockUseWifiNetworks.mockReturnValue([
      visibleNetwork,
      publicNetwork,
      enterpriseNetwork,
      mixedNetwork,
    ]);
  });

  it("renders an empty state when no networks are found", () => {
    mockUseWifiNetworks.mockReturnValue([]);
    installerRender(<WifiConnectionForm />);
    screen.getByText("No Wi-Fi networks were found");
  });

  it("pre-selects the first network", () => {
    installerRender(<WifiConnectionForm />);
    expect(screen.getByLabelText("Network")).toHaveTextContent("Visible Network");
  });

  it("lists the connected and configured networks first", async () => {
    mockUseWifiNetworks.mockReturnValue([
      { ...visibleNetwork, strength: 90 },
      { ...mixedNetwork, status: WifiNetworkStatus.CONFIGURED },
      { ...enterpriseNetwork, status: WifiNetworkStatus.CONNECTED },
    ]);
    const { user } = installerRender(<WifiConnectionForm />);
    await user.click(screen.getByLabelText("Network"));
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Enterprise Network",
      "Mixed Network",
      "Visible Network",
    ]);
  });

  describe("when a public network is selected", () => {
    it("warns the user about connecting to an unprotected network", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Public Network");
      screen.getByText("Warning alert:");
      screen.getByText("Not protected network");
    });

    it("does not render the security selector", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Public Network");
      expect(screen.queryByLabelText("Security")).toBeNull();
    });
  });

  describe("when a protected network is selected", () => {
    it("pre-selects the security based on network supported protocols", () => {
      installerRender(<WifiConnectionForm />);
      expect(screen.getByLabelText("Security")).toHaveTextContent("WPA & WPA2 Personal");
      screen.getByLabelText("WPA Password");
    });

    it("pre-selects WPA & WPA2 Personal when the network supports Enterprise too", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Mixed Network");
      expect(screen.getByLabelText("Security")).toHaveTextContent("WPA & WPA2 Personal");
    });

    it("announces the warning of Enterprise when it is chosen", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      expect(getAnnouncements()).toEqual([]);
      await choose(user, "Security", "WPA & WPA2 Enterprise");
      expect(getAnnouncements()).toContain(
        "The identity of the network cannot be verified. Connect only if you trust it.",
      );
    });
  });

  describe("when an enterprise network is selected", () => {
    it("pre-selects WPA & WPA2 Enterprise and renders its fields", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Enterprise Network");
      expect(screen.getByLabelText("Security")).toHaveTextContent("WPA & WPA2 Enterprise");
      screen.getByLabelText("Authentication");
      expect(screen.queryByLabelText("WPA Password")).toBeNull();
    });

    it("warns that the identity of the network cannot be verified", async () => {
      const hint = "The identity of the network cannot be verified. Connect only if you trust it.";
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Enterprise Network");
      screen.getByText(hint, { ignore: "[aria-live]" });
      expect(getAnnouncements()).toContain(hint);
    });

    it("submits the 802.1X settings", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Enterprise Network");
      await user.type(screen.getByLabelText("User name"), "alice");
      await user.type(screen.getByLabelText("Password"), "secret");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      expect(mockUpdateConnection).toHaveBeenCalledWith(
        expect.objectContaining({
          wireless: expect.objectContaining({ ssid: "Enterprise Network", security: "wpa-eap" }),
          ieee8021x: {
            eap: ["peap"],
            phase2Auth: "mschapv2",
            identity: "alice",
            password: "secret",
          },
        }),
      );
      const [connection] = mockUpdateConnection.mock.calls[0];
      expect(connection.wireless.password).toBeUndefined();
    });

    it("requires the user name and the password", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await choose(user, "Network", "Enterprise Network");
      await user.type(screen.getByLabelText("User name"), "alice");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      screen.getByText("Password is required");
      expect(screen.queryByText("User name is required")).not.toBeInTheDocument();
      expect(mockUpdateConnection).not.toHaveBeenCalled();
    });
  });

  describe("when the form is submitted", () => {
    it("triggers a mutation and navigates to the network page", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await user.type(screen.getByLabelText("WPA Password"), "wifi-password");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      expect(mockUpdateConnection).toHaveBeenCalledWith(
        expect.objectContaining({
          wireless: expect.objectContaining({
            ssid: "Visible Network",
            security: "wpa-psk",
            password: "wifi-password",
          }),
        }),
      );
      expect(mockNavigateFn).toHaveBeenCalledWith("/network");
    });

    it("shows the error returned by server when the mutation fails", async () => {
      mockUpdateConnection.mockRejectedValueOnce(new Error("Connection failed"));
      const { user } = installerRender(<WifiConnectionForm />);
      await user.type(screen.getByLabelText("WPA Password"), "wifi-password");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      await screen.findByText("Connection failed");
      expect(mockNavigateFn).not.toHaveBeenCalled();
    });

    it("keeps the settings of the existing connection that the form does not show", async () => {
      mockUseWifiNetworks.mockReturnValue([
        {
          ...enterpriseNetwork,
          status: WifiNetworkStatus.CONFIGURED,
          settings: new Connection("Office", {
            method4: ConnectionMethod.MANUAL,
            wireless: new Wireless({ ssid: "Enterprise Network", security: "wpa-eap" }),
            ieee8021x: { eap: ["peap"], identity: "bob", peapVersion: "1", peapLabel: true },
          }),
        },
      ]);
      const { user } = installerRender(<WifiConnectionForm />);
      await user.type(screen.getByLabelText("User name"), "alice");
      await user.type(screen.getByLabelText("Password"), "secret");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      expect(mockUpdateConnection).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "Office",
          method4: ConnectionMethod.MANUAL,
          ieee8021x: {
            eap: ["peap"],
            phase2Auth: "mschapv2",
            identity: "alice",
            password: "secret",
            peapVersion: "1",
            peapLabel: true,
          },
        }),
      );
    });

    it("does not send the WPA password when the security no longer needs it", async () => {
      const { user } = installerRender(<WifiConnectionForm />);
      await user.type(screen.getByLabelText("WPA Password"), "wifi-password");
      await choose(user, "Security", "None");
      await user.click(screen.getByRole("button", { name: "Connect" }));
      const [connection] = mockUpdateConnection.mock.calls[0];
      expect(connection.wireless.password).toBeUndefined();
    });
  });
});
