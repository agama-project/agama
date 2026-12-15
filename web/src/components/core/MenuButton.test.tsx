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

import React, { LegacyRef } from "react";
import { screen, within } from "@testing-library/react";
import { Divider } from "@patternfly/react-core";
import { installerRender, mockNavigateFn } from "~/test-utils";
import MenuButton, { CustomToggleProps, MenuButtonItem } from "~/components/core/MenuButton";
import { _ } from "~/i18n";

// NOTE: Keyboard navigation tests (arrow keys open menu) are not duplicated here because:
//   - The behavior is comprehensively tested in use-select-keyboard.test.tsx
//   - These tests focus on menu functionality and drilldown behavior

it("toggles the menu state on click", async () => {
  const { user } = installerRender(
    <MenuButton menuProps={{ "aria-label": _("test menu") }}>{"test"}</MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  expect(button).toHaveAttribute("aria-expanded", "false");
  await user.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  await user.click(button);
  expect(button).toHaveAttribute("aria-expanded", "false");
});

it("toggles the menu state on [Enter]", async () => {
  const { user } = installerRender(
    <MenuButton menuProps={{ "aria-label": _("test menu") }}>{"test"}</MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  expect(button).toHaveAttribute("aria-expanded", "false");
  await user.tab();
  expect(button).toHaveFocus();
  await user.keyboard("[Enter]");
  expect(button).toHaveAttribute("aria-expanded", "true");
  await user.keyboard("[Enter]");
  expect(button).toHaveAttribute("aria-expanded", "false");
});

it("closes menu on [Escape]", async () => {
  const { user } = installerRender(
    <MenuButton menuProps={{ "aria-label": _("test menu") }}>{"test"}</MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  expect(button).toHaveAttribute("aria-expanded", "false");
  await user.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  await user.keyboard("[Escape]");
  expect(button).toHaveAttribute("aria-expanded", "false");
});

// Regression test to ensure MenuButton does not open due to unintended keyboard events.
// This issue was caused by reusing the `toggle` callback for the `onOpenChange` prop.
// The `toggle` function is meant for handling onClick events on the menu button,
// while `onOpenChange` is intended for automatically managing the open state.
// Additionally, the two functions receive different argument types:
// `toggle` receives a SyntheticEvent, whereas `onOpenChange` expects a boolean
// representing the next `isOpen` state.
it("does not open the menu on [Tab] when focused", async () => {
  const { user } = installerRender(
    <MenuButton menuProps={{ "aria-label": _("test menu") }}>{"test"}</MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  await user.tab();
  expect(button).toHaveFocus();
  await user.tab();
  expect(button).not.toHaveFocus();
  const menu = screen.queryByRole("menu", { name: "test menu" });
  expect(menu).not.toBeInTheDocument();
});

it("renders all the given menu items", async () => {
  const { user } = installerRender(
    <MenuButton
      items={[
        <MenuButtonItem key="item1">{"item 1"}</MenuButtonItem>,
        <MenuButtonItem key="item2">{"item 2"}</MenuButtonItem>,
        <MenuButtonItem key="item3">{"item 3"}</MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  const menu = screen.getByRole("menu");
  within(menu).getByRole("menuitem", { name: "item 1" });
  within(menu).getByRole("menuitem", { name: "item 2" });
  within(menu).getByRole("menuitem", { name: "item 3" });
});

it("leaves out dividers that separate nothing", async () => {
  const { user } = installerRender(
    <MenuButton
      items={[
        <Divider key="leading" />,
        <MenuButtonItem key="item1">{"item 1"}</MenuButtonItem>,
        <Divider key="first" />,
        false,
        <Divider key="doubled" />,
        <MenuButtonItem key="item2">{"item 2"}</MenuButtonItem>,
        <Divider key="trailing" />,
      ]}
    >
      test
    </MenuButton>,
  );

  await user.click(screen.getByRole("button", { name: "test" }));
  const menu = screen.getByRole("menu");

  expect(within(menu).getAllByRole("separator")).toHaveLength(1);
  const [first, second] = within(menu).getAllByRole("menuitem");
  const separator = within(menu).getByRole("separator");
  expect(first.compareDocumentPosition(separator)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  expect(separator.compareDocumentPosition(second)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
});

it("allows passing props to the toggle", () => {
  installerRender(
    <MenuButton
      toggleProps={{ className: "inline-toggle" }}
      items={[
        <MenuButtonItem key="item1">{"item 1"}</MenuButtonItem>,
        <MenuButtonItem key="item2">{"item 2"}</MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  expect(button).toHaveClass("inline-toggle");
});

it("allows to set accessible menu name via aria-labelledby", async () => {
  const { user } = installerRender(
    <>
      <span id="menu-label">Accessible menu</span>
      <MenuButton
        menuProps={{
          "aria-label": _("test menu"),
          "aria-labelledby": "menu-label",
        }}
        items={[
          <MenuButtonItem
            key="item1"
            items={[
              <MenuButtonItem key="item11">{"item 1-1"}</MenuButtonItem>,
              <MenuButtonItem key="item12">{"item 1-2"}</MenuButtonItem>,
            ]}
          >
            item 1
          </MenuButtonItem>,
        ]}
      >
        test
      </MenuButton>
      ,
    </>,
  );
  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  screen.getByRole("menu", { name: "Accessible menu" });
});

it("allows to drill in", async () => {
  const { user } = installerRender(
    <MenuButton
      menuProps={{ "aria-label": _("test menu") }}
      items={[
        <MenuButtonItem
          key="item1"
          items={[
            <MenuButtonItem key="item11">{"item 1-1"}</MenuButtonItem>,
            <MenuButtonItem key="item12">{"item 1-2"}</MenuButtonItem>,
          ]}
        >
          item 1
        </MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );
  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  const menu = screen.getByRole("menu", { name: "test menu" });
  const item1 = within(menu).getByRole("menuitem", { name: "item 1" });
  // Jsdom does not report correct styles, see https://github.com/jsdom/jsdom/issues/2986.
  // const item11 = within(menu).getByRole("menuitem", { name: "item 1-1" });
  // expect(item11).not.toBeVisible();
  expect(item1).toHaveAttribute("aria-current", "false");
  await user.click(item1);
  expect(item1).toHaveAttribute("aria-current", "true");
});

it("allows to drill out", async () => {
  const { user } = installerRender(
    <MenuButton
      menuProps={{ "aria-label": _("test menu") }}
      items={[
        <MenuButtonItem
          key="item1"
          items={[
            <MenuButtonItem key="item11">{"item 1-1"}</MenuButtonItem>,
            <MenuButtonItem key="item12">{"item 1-2"}</MenuButtonItem>,
          ]}
          upProps={{ label: _("return") }}
        >
          item 1
        </MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );
  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  const menu = screen.getByRole("menu", { name: "test menu" });
  const item1 = within(menu).getByRole("menuitem", { name: "item 1" });
  await user.click(item1);
  expect(item1).toHaveAttribute("aria-current", "true");
  const back = within(menu).getByRole("menuitem", { name: "return" });
  await user.click(back);
  expect(item1).not.toHaveAttribute("aria-current");
});

it("calls the item action on click", async () => {
  const action = jest.fn();
  const { user } = installerRender(
    <MenuButton
      items={[
        <MenuButtonItem key="item1">{"item 1"}</MenuButtonItem>,
        <MenuButtonItem key="item2" onClick={action}>
          item 2
        </MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  const menu = screen.getByRole("menu");
  const item2 = within(menu).getByRole("menuitem", { name: "item 2" });
  await user.click(item2);
  expect(action).toHaveBeenCalled();
});

describe("an item with a description", () => {
  const renderMenu = (item: React.ReactNode) =>
    installerRender(<MenuButton items={[item]}>test</MenuButton>);

  it("is named by its title and described by its description", async () => {
    const { user } = renderMenu(
      <MenuButtonItem key="item" description="Already using all available disks" isAriaDisabled>
        Select another disk
      </MenuButtonItem>,
    );
    await user.click(screen.getByRole("button", { name: "test" }));
    const item = screen.getByRole("menuitem", { name: "Select another disk" });
    expect(item).toHaveAccessibleDescription("Already using all available disks");
  });

  it("keeps an explicit label", async () => {
    const { user } = renderMenu(
      <MenuButtonItem key="item" description="Extra words" aria-label="Custom label">
        Title
      </MenuButtonItem>,
    );
    await user.click(screen.getByRole("button", { name: "test" }));
    const item = screen.getByRole("menuitem", { name: "Custom label" });
    expect(item).not.toHaveAttribute("aria-describedby");
  });

  it("is described also when it drills down", async () => {
    const { user } = renderMenu(
      <MenuButtonItem
        key="item"
        description="More choices"
        items={[<MenuButtonItem key="sub">Sub item</MenuButtonItem>]}
      >
        Drill
      </MenuButtonItem>,
    );
    await user.click(screen.getByRole("button", { name: "test" }));
    const item = screen.getByRole("menuitem", { name: "Drill" });
    expect(item).toHaveAccessibleDescription("More choices");
  });
});

it("allows defining items as link preserving query string", async () => {
  const action = jest.fn();
  const { user } = installerRender(
    <MenuButton
      items={[
        <MenuButtonItem key="item2" to="somewhere" keepQuery onClick={action}>
          item 2
        </MenuButtonItem>,
      ]}
    >
      test
    </MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  await user.click(button);
  const menu = screen.getByRole("menu");
  const item2 = within(menu).getByRole("menuitem", { name: "item 2" });
  await user.click(item2);
  expect(mockNavigateFn).toHaveBeenCalledWith({ pathname: "somewhere", search: expect.anything() });
});

it("allows receiving a fully custom toggle", async () => {
  const LinkToggle = React.forwardRef(
    (props: CustomToggleProps, ref: LegacyRef<HTMLAnchorElement>) => (
      <a ref={ref} href="#" onClick={props.onClick}>
        Link as a custom toggle
      </a>
    ),
  );

  const { user } = installerRender(
    <MenuButton
      menuProps={{ "aria-label": _("test menu") }}
      customToggle={<LinkToggle />}
      items={[
        <MenuButtonItem
          key="item1"
          items={[
            <MenuButtonItem key="item11">{"item 1-1"}</MenuButtonItem>,
            <MenuButtonItem key="item12">{"item 1-2"}</MenuButtonItem>,
          ]}
        >
          item 1
        </MenuButtonItem>,
      ]}
    />,
  );
  const toggle = screen.getByRole("link", { name: "Link as a custom toggle" });
  await user.click(toggle);
  const menu = screen.getByRole("menu", { name: "test menu" });
  const item1 = within(menu).getByRole("menuitem", { name: "item 1" });
  // Jsdom does not report correct styles, see https://github.com/jsdom/jsdom/issues/2986.
  // const item11 = within(menu).getByRole("menuitem", { name: "item 1-1" });
  // expect(item11).not.toBeVisible();
  expect(item1).toHaveAttribute("aria-current", "false");
  await user.click(item1);
  expect(item1).toHaveAttribute("aria-current", "true");
});

it("allows disabling arrow key opening", async () => {
  const { user } = installerRender(
    <MenuButton menuProps={{ "aria-label": _("test menu") }} disableArrowKeyOpen>
      {"test"}
    </MenuButton>,
  );

  const button = screen.getByRole("button", { name: "test" });
  await user.tab();
  expect(button).toHaveFocus();
  await user.keyboard("[ArrowDown]");
  expect(button).toHaveAttribute("aria-expanded", "false");
  const menu = screen.queryByRole("menu", { name: "test menu" });
  expect(menu).not.toBeInTheDocument();
});
