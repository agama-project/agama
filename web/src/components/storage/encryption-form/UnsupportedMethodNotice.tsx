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
import { Button, Flex, Icon } from "@patternfly/react-core";
import InfoCircleIcon from "@patternfly/react-icons/dist/esm/icons/info-circle-icon";
import Text from "~/components/core/Text";
import { withForm } from "~/hooks/form";
import { _ } from "~/i18n";
import { defaultOptions } from "./fields";

/**
 * Notice for a method the form cannot configure, such as LUKS1, offering to
 * choose another one. Once chosen, it says that accepting replaces the method.
 */
type UnsupportedMethodNoticeProps = {
  /** Id for the notice text, so a control can be described by it. */
  textId?: string;
};

const UnsupportedMethodNotice = withForm({
  ...defaultOptions,
  props: {} as UnsupportedMethodNoticeProps,
  render: function Render({ form, textId }) {
    return (
      <form.AppField name="isKeepingMethod">
        {(field) => (
          <Flex gap={{ default: "gapSm" }} flexWrap={{ default: "nowrap" }}>
            <Icon status="info">
              <InfoCircleIcon />
            </Icon>
            <Flex
              direction={{ default: "column" }}
              alignItems={{ default: "alignItemsFlexStart" }}
              gap={{ default: "gapSm" }}
            >
              <Text id={textId} isBold>
                {field.state.value
                  ? // TRANSLATORS: the settings use a method this form does not offer, such as LUKS1
                    _("An encryption method that cannot be configured here is in use.")
                  : // TRANSLATORS: shown after choosing to replace that method
                    _(
                      "Accepting replaces an already set encryption method that cannot be configured here.",
                    )}
              </Text>
              {field.state.value && (
                <Button variant="secondary" onClick={() => field.handleChange(false)}>
                  {
                    // TRANSLATORS: button to choose one of the methods this form offers
                    _("Choose another method")
                  }
                </Button>
              )}
            </Flex>
          </Flex>
        )}
      </form.AppField>
    );
  },
});

export default UnsupportedMethodNotice;
