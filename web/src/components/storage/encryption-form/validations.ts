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
 * Validation for the encryption form.
 *
 * The exported validate function is wired into the form's onSubmitAsync
 * validator, following the submit-only validation convention.
 */

import { isEmpty, shake } from "radashi";
import { requiredString } from "~/components/form/validation-helpers";
import { isEncrypting } from "./fields";
import { _ } from "~/i18n";

import type { ValidationResult } from "~/components/form/validation-helpers";
import type { FormFields } from "./fields";

/**
 * Validates the passwords, only when the mode encrypts and no method is kept.
 *
 * @returns Validation result with field errors, or undefined if valid.
 */
export function validate(fields: FormFields): ValidationResult<FormFields> {
  if (fields.isKeepingMethod || !isEncrypting(fields.mode)) return undefined;

  const fieldErrors = shake({
    // TRANSLATORS: error shown under the encryption password field
    password: requiredString(fields.password, _("Must not be empty.")),
    passwordConfirmation:
      fields.passwordConfirmation === fields.password
        ? undefined
        : // TRANSLATORS: error shown under the encryption password confirmation field
          _("Must match the password."),
  });

  return isEmpty(fieldErrors) ? undefined : { fields: fieldErrors };
}
