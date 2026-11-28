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
import { fireEvent, screen } from "@testing-library/react";
import { plainRender } from "~/test-utils";
import ProductLogo from "./ProductLogo";

let mockIsDark = false;

jest.mock("~/context/appearance", () => ({
  ...jest.requireActual("~/context/appearance"),
  useAppearance: () => ({ isDark: mockIsDark }),
}));

const product = {
  id: "Tumbleweed",
  name: "openSUSE Tumbleweed",
  icon: "tumbleweed.svg",
  description: "Tumbleweed description...",
  registration: false,
};

describe("ProductLogo", () => {
  beforeEach(() => {
    mockIsDark = false;
  });

  it("renders nothing when product is null", () => {
    const { container } = plainRender(<ProductLogo product={null} />);

    expect(container).toBeEmptyDOMElement();
  });

  it("renders nothing when product is undefined", () => {
    const { container } = plainRender(<ProductLogo product={undefined} />);

    expect(container).toBeEmptyDOMElement();
  });

  it("renders the logo image with correct src and alt text", () => {
    plainRender(<ProductLogo product={product} />);

    const img = screen.getByRole("img", { hidden: true });
    expect(img).toHaveAttribute("src", "assets/logos/tumbleweed.svg");
    expect(img).toHaveAttribute("alt", "openSUSE Tumbleweed logo");
  });

  it("applies default width of 80px", () => {
    plainRender(<ProductLogo product={product} />);

    const img = screen.getByRole("img", { hidden: true });
    expect(img).not.toHaveAttribute("width");
    expect(img).toHaveStyle({ width: "80px" });
  });

  it("applies custom width when provided", () => {
    plainRender(<ProductLogo product={product} width="120px" />);

    const img = screen.getByRole("img", { hidden: true });
    expect(img).toHaveStyle({ width: "120px" });
  });

  it("applies the themeable vertical align and max size roles", () => {
    plainRender(<ProductLogo product={product} />);

    const img = screen.getByRole("img", { hidden: true });
    expect(img.style.verticalAlign).toBe("var(--agm-t--logo--align, middle)");
    expect(img.style.maxInlineSize).toBe("var(--agm-t--logo--max-size, none)");
  });

  describe("on the dark theme", () => {
    beforeEach(() => {
      mockIsDark = true;
    });

    it("uses the dark variant at first", () => {
      plainRender(<ProductLogo product={{ ...product, icon: "first-dark-case.svg" }} />);

      const img = screen.getByRole("img", { hidden: true });
      expect(img).toHaveAttribute("src", "assets/logos/first-dark-case-dark.svg");
    });

    it("falls back to the light logo when the dark variant fails to load", () => {
      plainRender(<ProductLogo product={{ ...product, icon: "fallback-case.svg" }} />);

      fireEvent.error(screen.getByRole("img", { hidden: true }));

      const img = screen.getByRole("img", { hidden: true });
      expect(img).toHaveAttribute("src", "assets/logos/fallback-case.svg");
    });

    it("starts with the light logo when the dark variant is known to be missing", () => {
      const missing = { ...product, icon: "remount-case.svg" };
      const { unmount } = plainRender(<ProductLogo product={missing} />);
      fireEvent.error(screen.getByRole("img", { hidden: true }));
      unmount();

      plainRender(<ProductLogo product={missing} />);

      const img = screen.getByRole("img", { hidden: true });
      expect(img).toHaveAttribute("src", "assets/logos/remount-case.svg");
    });

    it("still tries the dark variant of other logos", () => {
      const missing = { ...product, icon: "missing-case.svg" };
      const { unmount } = plainRender(<ProductLogo product={missing} />);
      fireEvent.error(screen.getByRole("img", { hidden: true }));
      unmount();

      plainRender(<ProductLogo product={{ ...product, icon: "other-case.svg" }} />);

      const img = screen.getByRole("img", { hidden: true });
      expect(img).toHaveAttribute("src", "assets/logos/other-case-dark.svg");
    });
  });

  it("uses the light logo on the light theme", () => {
    plainRender(<ProductLogo product={{ ...product, icon: "light-case.svg" }} />);

    const img = screen.getByRole("img", { hidden: true });
    expect(img).toHaveAttribute("src", "assets/logos/light-case.svg");
  });
});
