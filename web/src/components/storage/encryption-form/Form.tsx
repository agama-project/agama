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
import { useNavigate } from "react-router";
import { ActionGroup, Alert, Content, Divider, Flex, Form } from "@patternfly/react-core";
import NestedContent from "~/components/core/NestedContent";
import Page from "~/components/layout/Page";
import PasswordCheck from "~/components/users/PasswordCheck";
import { withFrozenQuery } from "~/components/form/with-frozen-query";
import { useAppForm, mergeFormDefaults } from "~/hooks/form";
import { useFormSubmit } from "~/hooks/use-form-submit";
import {
  useConfigModel,
  useIsTpmAvailable,
  useSetEncryption,
} from "~/hooks/model/storage/config-model";
import { STORAGE } from "~/routes/paths";
import { _ } from "~/i18n";
import { ENCRYPTION_MODE, defaultOptions, isEncrypting } from "./fields";
import { buildPayload, toFormValues } from "./transformations";
import { validate } from "./validations";

import type { ConfigModel } from "~/model/storage/config-model";
import type { DropdownOption } from "~/components/form/DropdownField";
import type { EncryptionMode } from "./fields";

/** Options for the mode selector, LUKS2 with TPM only when a TPM is available. */
function modeOptions(isTpmAvailable: boolean): DropdownOption<EncryptionMode>[] {
  const options: DropdownOption<EncryptionMode>[] = [
    {
      value: ENCRYPTION_MODE.DISABLED,
      // TRANSLATORS: encryption mode option
      label: _("Disabled"),
      // TRANSLATORS: description of the option for not encrypting
      description: _("Keep the new file systems unencrypted"),
    },
    {
      value: ENCRYPTION_MODE.LUKS2,
      // TRANSLATORS: encryption mode option, LUKS2 is an encryption format
      label: _("LUKS2"),
      // TRANSLATORS: description of the option for encrypting with a password
      description: _("Encrypt and ask for the password on every boot"),
    },
  ];

  if (!isTpmAvailable) return options;

  return [
    ...options,
    {
      value: ENCRYPTION_MODE.LUKS2_TPM,
      // TRANSLATORS: encryption mode option, TPM is a security chip (Trusted Platform Module)
      label: _("LUKS2 with TPM"),
      // TRANSLATORS: description of the option for encrypting with a password and the TPM
      description: _("Encrypt and unlock with the TPM, using the password only as a fallback"),
    },
  ];
}

/**
 * Query data frozen on mount to protect the form from mid-interaction refetches.
 *
 * @see withFrozenQuery
 */
type EncryptionFormContentQuery = {
  config: ConfigModel.Config | null;
  isTpmAvailable: boolean;
};

function useEncryptionFormContentQuery(): EncryptionFormContentQuery {
  return {
    config: useConfigModel(),
    isTpmAvailable: useIsTpmAvailable(),
  };
}

/**
 * Form for choosing whether and how to encrypt the new file systems.
 *
 * Receives frozen query data as props via withFrozenQuery. Mutation hooks and
 * navigation are called internally and intentionally not frozen.
 */
function EncryptionFormContent({ config, isTpmAvailable }: EncryptionFormContentQuery) {
  const navigate = useNavigate();
  const setEncryption = useSetEncryption();

  const { onSubmitAsync, AlertSubscribe, formSubmitHandler } = useFormSubmit<
    typeof defaultOptions.defaultValues
  >({
    scrollOnSuccess: false,
    onSubmit: async (values) => {
      try {
        setEncryption(buildPayload(values));
        navigate(-1);
        return { patched: true as const };
      } catch (error) {
        return { error: error instanceof Error ? error.message : String(error) };
      }
    },
  });

  const form = useAppForm({
    ...mergeFormDefaults(defaultOptions, toFormValues(config?.encryption, isTpmAvailable)),
    validators: {
      onSubmitAsync: async (ctx) => {
        const fieldErrors = validate(ctx.value);
        if (fieldErrors) return fieldErrors;

        return onSubmitAsync(ctx, form);
      },
    },
  });

  return (
    <form.AppForm>
      <Form onSubmit={formSubmitHandler(form)}>
        <form.Subscribe selector={(s) => s.errorMap.onSubmit?.form}>
          {(serverError) =>
            serverError && (
              <Alert
                isInline
                variant="danger"
                // TRANSLATORS: alert title when saving the encryption fails
                title={_("Encryption could not be configured")}
              >
                {serverError}
              </Alert>
            )
          }
        </form.Subscribe>

        <AlertSubscribe form={form} />

        <form.AppField
          name="mode"
          listeners={{
            // The errors of the mode left behind do not apply anymore.
            onChange: () => form.setErrorMap({ onSubmit: { fields: {} } }),
          }}
        >
          {(field) => (
            <field.DropdownField
              // TRANSLATORS: label for the encryption mode selector
              label={_("Encryption")}
              options={modeOptions(isTpmAvailable)}
            />
          )}
        </form.AppField>

        <form.Subscribe selector={(s) => s.values.mode}>
          {(mode) =>
            isEncrypting(mode) && (
              <NestedContent margin="mxLg">
                <form.AppField name="password">
                  {(field) => <field.MaskedField label={_("Password")} />}
                </form.AppField>
                <form.AppField name="passwordConfirmation">
                  {(field) => (
                    <field.MaskedField
                      label={_("Password confirmation")}
                      hideReminders={["keymap", "capslock"]}
                    />
                  )}
                </form.AppField>
                <form.Subscribe selector={(s) => s.values.password}>
                  {(password) => <PasswordCheck password={password} />}
                </form.Subscribe>
              </NestedContent>
            )
          }
        </form.Subscribe>

        <ActionGroup>
          <form.SubmitButton label={_("Accept")} />
          <form.CancelButton />
        </ActionGroup>
      </Form>
    </form.AppForm>
  );
}

/**
 * Memoized, refetch-protected wrapper around {@link EncryptionFormContent}.
 */
const FrozenEncryptionFormContent = withFrozenQuery(
  useEncryptionFormContentQuery,
  EncryptionFormContent,
);

/**
 * Page for choosing whether and how to encrypt the new file systems.
 */
export default function EncryptionForm() {
  return (
    <Page
      breadcrumbs={[
        // TRANSLATORS: breadcrumb label for the storage configuration section
        { label: _("Storage"), path: STORAGE.root },
        // TRANSLATORS: breadcrumb label for the encryption settings form
        { label: _("Configure encryption") },
      ]}
    >
      <Page.Content>
        <Flex direction={{ default: "column" }} gap={{ default: "gapMd" }}>
          <Content isEditorial>
            {
              // TRANSLATORS: description of the encryption settings page
              _(
                "Protection for the information stored at the new file systems, including data, \
programs, and system files.",
              )
            }
          </Content>
          <Divider />
          <FrozenEncryptionFormContent />
        </Flex>
      </Page.Content>
    </Page>
  );
}
