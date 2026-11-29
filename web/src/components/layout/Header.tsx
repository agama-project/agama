/*
 * Copyright (c) [2024-2026] SUSE LLC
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
import {
  Flex,
  FlexItem,
  Masthead,
  MastheadContent,
  MastheadMain,
  Toolbar,
  ToolbarContent,
  ToolbarGroup,
  ToolbarItem,
} from "@patternfly/react-core";
import Breadcrumbs from "~/components/core/Breadcrumbs";
import Text from "~/components/core/Text";
import ProductLogo from "~/components/product/ProductLogo";
import { SkipTo } from "~/components/core";
import { TERMINAL_STOP_ID, useTerminal } from "~/context/terminal";
import { useProductInfo } from "~/hooks/model/config/product";
import { ROOT } from "~/routes/paths";
import { _ } from "~/i18n";

import type { BreadcrumbProps } from "~/components/core/Breadcrumbs";

import spacingStyles from "@patternfly/react-styles/css/utilities/Spacing/spacing";
import textStyles from "@patternfly/react-styles/css/utilities/Text/text";

/**
 * Props for the Header component.
 *
 * The layout follows a horizontal structure where the heading (the
 * breadcrumbs) sits on the leading edge and the additional content is grouped
 * at the trailing edge of the toolbar:
 *
 * [Breadcrumbs].................................[additionalContent]
 *
 * openSUSE Tumbleweed..........................Option v | English/US
 */
export type HeaderProps = {
  /**
   * Breadcrumb navigation items, where the final item is the current page and
   * acts as the main heading (h1).
   */
  breadcrumbs?: BreadcrumbProps[];

  /**
   * Whether to omit the leading "Installation" breadcrumb that links back to
   * the main summary page.
   *
   * Set it on the summary page itself, where linking back to it would be
   * redundant and the breadcrumb only needs to name the current location.
   */
  hideSummaryLink?: boolean;

  /**
   * Content rendered at the trailing edge of the header, opposite the heading.
   *
   * A flexible container for any node (selectors, status indicators, menus,
   * buttons...).
   */
  additionalContent?: React.ReactNode;

  /** Whether to hide the "Skip to content" accessibility link. */
  hideSkipToContent?: boolean;
};

/**
 * Main breadcrumb navigation for the page, shown together with the product
 * logo and name.
 *
 * The last breadcrumb item is the current page and acts as the heading (h1).
 * A leading "Installation" item linking back to the main page is prepended
 * unless `hideSummaryLink` is set.
 */
function MainBreadcrumbs({
  breadcrumbs,
  hideSummaryLink,
}: Pick<HeaderProps, "breadcrumbs" | "hideSummaryLink">) {
  const product = useProductInfo();

  // Assemble the breadcrumb items first, so rendering only needs to know that
  // the first item never shows a leading divider.
  const items: BreadcrumbProps[] = [];

  // Prepend the link back to the main summary page, unless hideSummaryLink is
  // set or there is no product and breadcrumbs to accompany it.
  if (product && breadcrumbs && !hideSummaryLink) {
    items.push({
      isEditorial: true,
      path: ROOT.root,
      // TRANSLATORS: First breadcrumb item, linking back to the main page
      // where the whole installation can be reviewed.
      label: _("Installation"),
    });
  }

  breadcrumbs?.forEach((item, index) =>
    items.push({
      ...item,
      isEditorial: index === 0,
      isCurrent: index === breadcrumbs.length - 1,
    }),
  );

  return (
    // The logo keeps the leading edge whatever the trail does: the row never
    // wraps, so a trail spilling onto a second line grows downwards next to the
    // logo instead of pushing itself below it.
    <Flex
      alignItems={{ default: "alignItemsFlexStart" }}
      gap={{ default: "gapSm" }}
      flexWrap={{ default: "nowrap" }}
      className="agm-header-heading"
    >
      <FlexItem flex={{ default: "flexNone" }} alignSelf={{ default: "alignSelfCenter" }}>
        <ProductLogo product={product} width="var(--agm-t--logo--size--header, 35px)" />
      </FlexItem>
      <Flex direction={{ default: "column" }} gap={{ default: "gapNone" }}>
        {product && (
          <Text textStyle="textColorSubtle" className={textStyles.fontSizeXs}>
            {product.name}
          </Text>
        )}
        <Breadcrumbs>
          {items.map((item, index) => (
            <Breadcrumbs.Item key={index} {...item} hideDivider={index === 0 || item.hideDivider} />
          ))}
        </Breadcrumbs>
      </Flex>
    </Flex>
  );
}

/**
 * Page header (masthead) with the heading on the leading edge and the
 * additional content on the trailing edge.
 *
 * The heading is the main breadcrumb navigation with the product logo and name.
 *
 * Built on top of {@link https://www.patternfly.org/components/masthead | PF/Masthead}
 */
export default function Header({
  breadcrumbs,
  hideSummaryLink = false,
  additionalContent,
  hideSkipToContent = false,
}: HeaderProps): React.ReactNode {
  const { isOpen: isTerminalOpen, restore: restoreTerminal } = useTerminal();

  return (
    <Masthead>
      <MastheadMain className={spacingStyles.pXs}>
        {!hideSkipToContent && <SkipTo />}
        {!hideSkipToContent && isTerminalOpen && (
          // The terminal sits at the very end of the page, after everything
          // else, so reaching it with the keyboard takes a long walk. A
          // collapsed panel is expanded on the way, so the link always lands
          // on a terminal that can be stepped into.
          // TRANSLATORS: link that moves the focus to the terminal
          <SkipTo contentId={TERMINAL_STOP_ID} onSkip={restoreTerminal} icon="terminal">
            {_("Skip to terminal")}
          </SkipTo>
        )}
        <MainBreadcrumbs breadcrumbs={breadcrumbs} hideSummaryLink={hideSummaryLink} />
      </MastheadMain>
      <MastheadContent>
        <Toolbar isFullHeight>
          <ToolbarContent>
            <ToolbarGroup align={{ default: "alignEnd" }} columnGap={{ default: "columnGapXs" }}>
              {additionalContent && (
                <ToolbarItem columnGap={{ default: "columnGapXs" }}>
                  {additionalContent}
                </ToolbarItem>
              )}
            </ToolbarGroup>
          </ToolbarContent>
        </Toolbar>
      </MastheadContent>
    </Masthead>
  );
}
