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
import { installerRender, outsideLiveRegions } from "~/test-utils";
import { _ } from "~/i18n";
import FieldNotice from "./FieldNotice";

describe("FieldNotice", () => {
  it("renders the title", () => {
    installerRender(<FieldNotice title={_("/data is already assigned")} />);
    screen.getByText("/data is already assigned", outsideLiveRegions);
  });

  it("announces the title to screen readers", async () => {
    installerRender(<FieldNotice title={_("/data is already assigned")} />);
    await screen.findByText("/data is already assigned", { selector: "[aria-live]" });
  });

  it("renders its content in order", () => {
    installerRender(
      <FieldNotice title={_("/data is already assigned")}>
        <p>Currently XFS</p>
        <button>Take it over</button>
      </FieldNotice>,
    );
    const info = screen.getByText("Currently XFS");
    const button = screen.getByRole("button", { name: "Take it over" });
    expect(info.compareDocumentPosition(button)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });
});
