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
import { Flex, FlexItem, Icon } from "@patternfly/react-core";
import PFWarningIcon from "@patternfly/react-icons/dist/esm/icons/exclamation-triangle-icon";

/**
 * A compact warning with an icon and a bold text.
 *
 * The text can also contain elements, e.g. a link built with `<Interpolate>`.
 */
export default function SmallWarning({ text }: { text: React.ReactNode }) {
  return (
    // do not wrap, otherwise a long text is moved below the icon instead of
    // being wrapped next to it
    <Flex
      alignItems={{ default: "alignItemsFlexStart" }}
      gap={{ default: "gapXs" }}
      flexWrap={{ default: "nowrap" }}
    >
      <FlexItem>
        <Icon status="warning">
          <PFWarningIcon />
        </Icon>
      </FlexItem>
      <FlexItem>
        <strong>{text}</strong>
      </FlexItem>
    </Flex>
  );
}
