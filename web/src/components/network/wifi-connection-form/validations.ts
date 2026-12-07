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

/**
 * Validation for the Wi-Fi connection form.
 *
 * Builds on the field definitions from fields.ts and the reusable rules from
 * form/validation-helpers.ts. The exported validate function is wired into the
 * form's onSubmitAsync validator, following the submit-only validation
 * convention.
 */

import { shake } from "radashi";

import { requiredString } from "~/components/form/validation-helpers";
import { _ } from "~/i18n";

import type {
  ValidationResult,
  FieldsValidationResult,
} from "~/components/form/validation-helpers";
import type { EapFormFields, FormFields } from "./fields";

/**
 * Validates the EAP fields, only shown for WPA Enterprise networks.
 */
const validateEapFields = (fields: FormFields): FieldsValidationResult<EapFormFields> => {
  if (fields.security !== "wpa-eap") return {};

  return {
    // TRANSLATORS: validation error for the user name of a WPA Enterprise Wi-Fi network.
    eapIdentity: requiredString(fields.eapIdentity, _("User name is required")),
    // TRANSLATORS: validation error for the password of a WPA Enterprise Wi-Fi network.
    eapPassword: requiredString(fields.eapPassword, _("Password is required")),
  };
};

/**
 * Validates the Wi-Fi connection form fields.
 *
 * Returns a map of field errors when validation fails, or undefined when all
 * values are valid.
 */
export const validate = (fields: FormFields): ValidationResult<FormFields> => {
  const fieldErrors = shake({
    ...validateEapFields(fields),
  });

  return Object.keys(fieldErrors).length > 0 ? { fields: fieldErrors } : undefined;
};
