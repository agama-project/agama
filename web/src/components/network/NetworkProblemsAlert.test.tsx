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

import React from "react";
import { screen } from "@testing-library/react";
import { installerRender, plainRender } from "~/test-utils";
import NetworkProblemsAlert from "~/components/network/NetworkProblemsAlert";
import type { NetworkProblem } from "~/types/network";

const activationFailed: NetworkProblem = {
  class: "activationFailed",
  description: "The connection eth0 could not be activated",
  details: "No carrier",
  connection: "eth0",
  device: "eth0",
};

const removeFailed: NetworkProblem = {
  class: "removeFailed",
  description: "The connection eth1 could not be removed",
  connection: "eth1",
};

const configNotApplied: NetworkProblem = {
  class: "configNotApplied",
  description: "The network configuration could not be applied",
  details: "Checkpoint failed",
};

const activationFailedOn = (id: string): NetworkProblem => ({
  class: "activationFailed",
  description: `The connection ${id} could not be activated`,
  connection: id,
});

describe("NetworkProblemsAlert", () => {
  it("renders nothing when there are no problems", () => {
    const { container } = plainRender(<NetworkProblemsAlert problems={[]} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("links a single problem to its connection in the summary, leaving its details to it", () => {
    installerRender(<NetworkProblemsAlert problems={[activationFailed]} isSummary />);
    const link = screen.getByRole("link", { name: "The connection eth0 could not be activated" });
    expect(link).toHaveAttribute("href", "/network/connections/eth0/details");
    expect(screen.queryByRole("button", { name: /details/i })).toBeNull();
  });

  it("keeps the details of a single configuration problem in the summary", () => {
    installerRender(<NetworkProblemsAlert problems={[configNotApplied]} isSummary />);
    screen.getByText("The network configuration could not be applied");
    screen.getByRole("button", { name: /details/i });
  });

  it("uses the description of a single problem as the title, with its details", () => {
    plainRender(<NetworkProblemsAlert problems={[activationFailed]} />);
    screen.getByText("The connection eth0 could not be activated");
    screen.getByRole("button", { name: /details/i });
  });

  it("lists several problems under a common title", () => {
    plainRender(<NetworkProblemsAlert problems={[activationFailed, removeFailed]} />);
    screen.getByText("2 connections could not be applied");
    screen.getByText("The connection eth0 could not be activated");
    screen.getByText("The connection eth1 could not be removed");
  });

  describe("when summarizing", () => {
    it("counts the connections that could not be applied in the title", () => {
      installerRender(
        <NetworkProblemsAlert problems={[activationFailed, removeFailed]} isSummary />,
      );
      screen.getByText("2 connections could not be applied");
    });

    it("links the problems to their connections, leaving their details to it", () => {
      installerRender(
        <NetworkProblemsAlert problems={[activationFailed, removeFailed]} isSummary />,
      );
      const link = screen.getByRole("link", {
        name: "The connection eth0 could not be activated",
      });
      expect(link).toHaveAttribute("href", "/network/connections/eth0/details");
      expect(screen.queryByRole("button", { name: /details/i })).toBeNull();
    });

    it("lists the configuration problems first, with their details", () => {
      installerRender(
        <NetworkProblemsAlert problems={[activationFailed, configNotApplied]} isSummary />,
      );
      screen.getByText("Part of the network configuration was not applied");
      const items = screen.getAllByRole("listitem");
      expect(items[0]).toHaveTextContent("The network configuration could not be applied");
      screen.getByRole("button", { name: /details/i });
    });

    it("starts collapsed when there are many problems", async () => {
      const problems = ["eth0", "eth1", "eth2", "eth3"].map(activationFailedOn);
      const { user } = installerRender(<NetworkProblemsAlert problems={problems} isSummary />);
      expect(screen.queryByText("The connection eth0 could not be activated")).toBeNull();

      await user.click(screen.getByRole("button", { name: "List of problems" }));
      screen.getByText("The connection eth0 could not be activated");
    });

    it("does not collapse a few problems", () => {
      const problems = ["eth0", "eth1", "eth2"].map(activationFailedOn);
      installerRender(<NetworkProblemsAlert problems={problems} isSummary />);
      screen.getByText("The connection eth0 could not be activated");
    });
  });
});
