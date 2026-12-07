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
import { listify } from "radashi";
import { Flex } from "@patternfly/react-core";
import LabelText from "~/components/form/LabelText";
import { EAP_METHODS, defaultOptions } from "./fields";
import { withForm } from "~/hooks/form";
import { _ } from "~/i18n";

/**
 * EAP method options.
 */
const eapMethodOptions = () => listify(EAP_METHODS, (value, { label }) => ({ value, label }));

/**
 * EAP (802.1X) fields of a WPA Enterprise Wi-Fi network.
 *
 * Changing the EAP method selects its default inner authentication, as the
 * inner authentication methods depend on it.
 *
 * Receives a typed form instance via `withForm`.
 */
const EapFields = withForm({
  ...defaultOptions,
  render: function Render({ form }) {
    return (
      <>
        <Flex alignItems={{ default: "alignItemsFlexStart" }} gap={{ default: "gapMd" }}>
          <form.AppField
            name="eapMethod"
            listeners={{
              onChange: ({ value }) =>
                form.setFieldValue("eapPhase2Auth", EAP_METHODS[value].phase2Auth[0].value),
            }}
          >
            {(field) => (
              <field.DropdownField
                label={
                  // TRANSLATORS: label for the EAP method of a WPA Enterprise Wi-Fi network (e.g., PEAP).
                  _("Authentication")
                }
                options={eapMethodOptions()}
              />
            )}
          </form.AppField>

          <form.Subscribe selector={(s) => s.values.eapMethod}>
            {(eapMethod) => (
              <form.AppField name="eapPhase2Auth">
                {(field) => (
                  <field.DropdownField
                    label={
                      // TRANSLATORS: label for the inner (phase 2) authentication method of a
                      // WPA Enterprise Wi-Fi network.
                      _("Inner authentication")
                    }
                    options={EAP_METHODS[eapMethod].phase2Auth}
                  />
                )}
              </form.AppField>
            )}
          </form.Subscribe>
        </Flex>

        <Flex alignItems={{ default: "alignItemsFlexStart" }} gap={{ default: "gapMd" }}>
          <form.AppField name="eapIdentity">
            {(field) => (
              <field.TextField
                label={
                  // TRANSLATORS: label for the user name of a WPA Enterprise Wi-Fi network.
                  _("User name")
                }
              />
            )}
          </form.AppField>

          <form.AppField name="eapPassword">
            {(field) => (
              <field.MaskedField
                label={
                  // TRANSLATORS: label for the password of a WPA Enterprise Wi-Fi network.
                  _("Password")
                }
              />
            )}
          </form.AppField>
        </Flex>

        <form.AppField name="eapAnonymousIdentity">
          {(field) => (
            <field.TextField
              label={
                // TRANSLATORS: label suffix indicating an optional field.
                <LabelText suffix={_("(optional)")}>
                  {
                    // TRANSLATORS: label for the outer identity of a WPA Enterprise Wi-Fi
                    // network, sent before the secure tunnel is established.
                    _("Anonymous identity")
                  }
                </LabelText>
              }
            />
          )}
        </form.AppField>
      </>
    );
  },
});

export default EapFields;
