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
import { useNavigate } from "react-router";
import { isEmpty } from "radashi";
import {
  ActionGroup,
  Alert,
  Content,
  EmptyState,
  Form,
  HelperText,
  HelperTextItem,
} from "@patternfly/react-core";
import Icon from "~/components/layout/Icon";
import Page from "~/components/layout/Page";
import NestedContent from "~/components/core/NestedContent";
import FieldNestedContent from "~/components/form/FieldNestedContent";
import { withFrozenQuery } from "~/components/form/with-frozen-query";
import { useAnnounce } from "~/context/announcer";
import { useConnectionMutation } from "~/hooks/model/config/network";
import { SYSTEM_QUERY_KEY } from "~/hooks/model/system";
import { useWifiNetworks } from "~/hooks/model/system/network";
import { useAppForm, mergeFormDefaults } from "~/hooks/form";
import { useFormSubmit } from "~/hooks/use-form-submit";
import { NETWORK } from "~/routes/paths";
import { wifiSecurityLabel } from "~/utils/network";

import EapFields from "./EapFields";
import { useSortedWifiNetworks, useWifiConnectionFormContentQuery } from "./queries";
import { buildPayload, securityFrom, toFormValues } from "./transformations";
import { validate } from "./validations";
import { defaultOptions, SUPPORTED_SECURITIES } from "./fields";
import { _ } from "~/i18n";

import type { WifiConnectionFormContentQuery } from "./queries";

type FormValues = typeof defaultOptions.defaultValues;

/**
 * Hint about connecting to a WPA Enterprise network, whose identity (its
 * certificate) is not verified.
 */
const unverifiedNetworkHint = () =>
  // TRANSLATORS: hint shown below the Wi-Fi security selector when WPA Enterprise is selected.
  _("The identity of the network cannot be verified. Connect only if you trust it.");

const PublicNetworkAlert = () => {
  return (
    <Alert isInline title={_("Not protected network")} variant="warning">
      <Content component="p">
        {_("You will connect to a public network without encryption. Your data may not be secure.")}
      </Content>
    </Alert>
  );
};

/**
 * Inner form for connecting to a Wi-Fi network.
 *
 * Receives the network to pre-select as a frozen prop via withFrozenQuery, so
 * refetches never reset the form. The list of networks, the mutation hook and
 * the navigation are called internally and are intentionally not frozen: the
 * list keeps up with the networks found while the form is open.
 *
 * ## Patterns Used
 *
 * ### withFrozenQuery (see with-frozen-query.tsx)
 * Wraps this component so it receives frozen initial data as props.
 *
 * ### useFormSubmit (see use-form-submit.tsx)
 * Encapsulates the submit lifecycle for forms that navigate away:
 * - Validation error alerts via refs + Subscribe (no extra re-renders)
 * - Server error handling
 * - Clean error state management
 *
 * ### Field validation
 * Stays in useAppForm's validators.onSubmitAsync where TanStack Form expects
 * it. useFormSubmit's onSubmit is only called after field validation passes.
 */
function WifiConnectionFormContent({ initialNetwork }: WifiConnectionFormContentQuery) {
  const navigate = useNavigate();
  const networks = useSortedWifiNetworks();
  const { mutateAsync: updateConnection } = useConnectionMutation();
  const announce = useAnnounce();

  const findNetwork = (ssid: string) => networks.find((n) => n.ssid === ssid);
  // Securities supported by the network with the given SSID, none for a public one.
  const supportedSecurities = (ssid: string) => findNetwork(ssid)?.security ?? [];

  // useFormSubmit is initialized before useAppForm so we can pass onSubmitAsync
  // directly into the validators option — no mutation, no two-phase wiring.
  const { onSubmitAsync, AlertSubscribe, formSubmitHandler } = useFormSubmit<FormValues>({
    scrollOnSuccess: false,
    onSubmit: async (values) => {
      try {
        await updateConnection(buildPayload(values, findNetwork(values.ssid)?.settings));
        navigate(NETWORK.root);
        return { patched: true as const };
      } catch (e) {
        return { error: e.message };
      }
    },
  });

  const form = useAppForm({
    ...mergeFormDefaults(defaultOptions, toFormValues(initialNetwork)),
    validators: {
      onSubmitAsync: async (ctx) => {
        // Field validation runs first. If it fails, TanStack Form reports
        // errors per field and onSubmitAsync (business logic) is not called.
        const fieldErrors = validate(ctx.value);
        if (fieldErrors) return fieldErrors;

        // Business logic: payload building + API call.
        return onSubmitAsync(ctx, form);
      },
    },
  });

  return (
    <form.AppForm>
      <Form onSubmit={formSubmitHandler(form)}>
        {/* Server error alert */}
        <form.Subscribe selector={(s) => s.errorMap.onSubmit?.form}>
          {(serverError) =>
            serverError && (
              <Alert
                isInline
                title={
                  // TRANSLATORS: title of an error for a failed network connection save.
                  // Do not end with a period.
                  _("The connection could not be saved")
                }
                variant="danger"
              >
                {serverError}
              </Alert>
            )
          }
        </form.Subscribe>

        {/* Validation error alert — managed by useFormSubmit */}
        <AlertSubscribe form={form} />

        <form.AppField
          name="ssid"
          listeners={{
            onChange: ({ value }) =>
              form.setFieldValue("security", securityFrom(supportedSecurities(value))),
          }}
        >
          {(field) => (
            <field.DropdownField
              label={
                // TRANSLATORS: label for the Wi-Fi network (SSID) to connect to.
                _("Network")
              }
              options={networks.map(({ ssid }) => ({ value: ssid, label: ssid }))}
            />
          )}
        </form.AppField>

        <form.Subscribe selector={(s) => s.values.ssid}>
          {(ssid) =>
            isEmpty(supportedSecurities(ssid)) ? (
              <PublicNetworkAlert />
            ) : (
              <form.AppField
                name="security"
                listeners={{
                  // The hint below the selector is announced, as it shows up
                  // without moving the focus.
                  onChange: ({ value }) => {
                    if (value === "wpa-eap") announce(unverifiedNetworkHint());
                  },
                }}
              >
                {(field) => (
                  <field.DropdownField
                    label={
                      // TRANSLATORS: label for the Wi-Fi security (password protected or not).
                      _("Security")
                    }
                    options={SUPPORTED_SECURITIES.map((security) => ({
                      value: security,
                      label: wifiSecurityLabel(security),
                    }))}
                  >
                    {(security) =>
                      security === "wpa-eap" && (
                        <FieldNestedContent>
                          <HelperText>
                            <HelperTextItem variant="warning">
                              {unverifiedNetworkHint()}
                            </HelperTextItem>
                          </HelperText>
                        </FieldNestedContent>
                      )
                    }
                  </field.DropdownField>
                )}
              </form.AppField>
            )
          }
        </form.Subscribe>

        <form.Subscribe selector={(s) => s.values.security}>
          {(security) =>
            security !== "none" && (
              <NestedContent margin="mxLg">
                {security === "wpa-psk" && (
                  <form.AppField name="password">
                    {(field) => (
                      <field.MaskedField
                        label={
                          // TRANSLATORS: label for the password of a WPA Personal Wi-Fi network.
                          _("WPA Password")
                        }
                      />
                    )}
                  </form.AppField>
                )}
                {security === "wpa-eap" && <EapFields form={form} />}
              </NestedContent>
            )
          }
        </form.Subscribe>

        <ActionGroup>
          <form.SubmitButton
            label={
              // TRANSLATORS: button label, connect to a Wi-Fi network.
              _("Connect")
            }
          />
          <form.CancelButton />
        </ActionGroup>
      </Form>
    </form.AppForm>
  );
}

/**
 * Memoized, refetch-protected wrapper around {@link WifiConnectionFormContent}.
 *
 * Freezes the result of {@link useWifiConnectionFormContentQuery} on mount and
 * passes it as props. Query refetches update the outer wrapper but never reach
 * the form's defaults.
 */
const FrozenWifiConnectionFormContent = withFrozenQuery(
  useWifiConnectionFormContentQuery,
  WifiConnectionFormContent,
);

function NoNetworksFound() {
  return (
    <EmptyState
      headingLevel="h2"
      titleText={_("No Wi-Fi networks were found")}
      icon={() => <Icon name="error" />}
    />
  );
}

/**
 * Page shell for connecting to a Wi-Fi network.
 *
 * Owns the breadcrumbs and the guard for when no networks are found.
 * Delegates the actual form to {@link FrozenWifiConnectionFormContent}, which
 * is protected from refetches.
 *
 * Server errors are reported via TanStack Form's `validators.onSubmitAsync`.
 * This is the recommended pattern for forms where the server acts as the
 * validator: the call lives in the async validator, which returns `{ form:
 * message }` on failure. TanStack then exposes the message via
 * `state.errorMap.onSubmit.form` without throwing, keeping the button
 * re-enabled for a retry.
 *
 * @see https://tanstack.com/form/latest/docs/framework/react/guides/validation
 * @see https://github.com/TanStack/form/discussions/623#discussioncomment-13026699
 */
export default function WifiConnectionForm() {
  const networks = useWifiNetworks();

  return (
    <Page
      breadcrumbs={[
        // TRANSLATORS: breadcrumb label for the network configuration section.
        { label: _("Network"), path: NETWORK.root },
        // TRANSLATORS: breadcrumb label for the Wi-Fi connection form.
        { label: _("New Wi-Fi connection") },
      ]}
      progress={{ scope: "network", awaitQueriesRefetch: [SYSTEM_QUERY_KEY] }}
    >
      <Page.Content>
        {isEmpty(networks) ? <NoNetworksFound /> : <FrozenWifiConnectionFormContent />}
      </Page.Content>
    </Page>
  );
}
