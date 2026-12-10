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

import React, { useId } from "react";
import { useNavigate } from "react-router";
import { ActionGroup, Alert, Divider, Flex, Form } from "@patternfly/react-core";
import { SubtleContent } from "~/components/core";
import Page from "~/components/layout/Page";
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
import { defaultOptions } from "./fields";
import { buildPayload, isTpmLost, toFormValues } from "./transformations";
import { validate } from "./validations";
import { useUsesUnsupportedMethod } from "./queries";
import EncryptionFields from "./EncryptionFields";
import UnsupportedMethodNotice from "./UnsupportedMethodNotice";

import type { ConfigModel } from "~/model/storage/config-model";

/**
 * Query data frozen on mount to protect the form from mid-interaction refetches.
 *
 * @see withFrozenQuery
 */
type EncryptionFormContentQuery = {
  config: ConfigModel.Config | null;
  isTpmAvailable: boolean;
  usesUnsupportedMethod: boolean;
};

function useEncryptionFormContentQuery(): EncryptionFormContentQuery {
  const config = useConfigModel();
  const isTpmAvailable = useIsTpmAvailable();
  // A TPM that is not available cannot be offered, so it is kept like LUKS1.
  const isTpmUnsupported = isTpmLost(config?.encryption, isTpmAvailable);

  return {
    config,
    isTpmAvailable,
    usesUnsupportedMethod: useUsesUnsupportedMethod() || isTpmUnsupported,
  };
}

/**
 * Form for choosing whether and how to encrypt the new file systems.
 *
 * Receives frozen query data as props via withFrozenQuery. Mutation hooks and
 * navigation are called internally and intentionally not frozen.
 */
function EncryptionFormContent({
  config,
  isTpmAvailable,
  usesUnsupportedMethod,
}: EncryptionFormContentQuery) {
  const noticeId = useId();
  const navigate = useNavigate();
  const setEncryption = useSetEncryption();

  const { onSubmitAsync, AlertSubscribe, formSubmitHandler } = useFormSubmit<
    typeof defaultOptions.defaultValues
  >({
    scrollOnSuccess: false,
    onSubmit: async (values) => {
      // Keeping a method the form cannot configure leaves the settings as they are.
      if (values.isKeepingMethod) {
        navigate(-1);
        return { noChanges: true };
      }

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
    ...mergeFormDefaults(
      defaultOptions,
      toFormValues(config?.encryption, isTpmAvailable, usesUnsupportedMethod),
    ),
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

        <form.Subscribe selector={(s) => s.values.isKeepingMethod}>
          {(isKeepingMethod) =>
            isKeepingMethod ? (
              <UnsupportedMethodNotice form={form} />
            ) : (
              <>
                <EncryptionFields
                  form={form}
                  config={config}
                  isTpmAvailable={isTpmAvailable}
                  // Shown on demand after the notice, so it takes the focus the button leaves.
                  isFocusedOnMount={usesUnsupportedMethod}
                />
                {/* Once another method is chosen, next to the actions it is about. */}
                {usesUnsupportedMethod && <UnsupportedMethodNotice form={form} textId={noticeId} />}
              </>
            )
          }
        </form.Subscribe>

        <ActionGroup>
          <form.Subscribe selector={(s) => s.values.isKeepingMethod}>
            {(isKeepingMethod) => (
              <form.SubmitButton
                label={_("Accept")}
                // The notice below the fields says what accepting does, but focus skips it.
                aria-describedby={usesUnsupportedMethod && !isKeepingMethod ? noticeId : undefined}
              />
            )}
          </form.Subscribe>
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
          <SubtleContent>
            {
              // TRANSLATORS: description of the encryption settings page
              _(
                "Protection for the information stored at the new file systems, including data, \
programs, and system files.",
              )
            }
          </SubtleContent>
          <Divider />
          <FrozenEncryptionFormContent />
        </Flex>
      </Page.Content>
    </Page>
  );
}
