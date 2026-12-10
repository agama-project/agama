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

import { ENCRYPTION_MODE } from "./fields";

import type { FormFields } from "./fields";

import { validate } from "./validations";

const fields = (values: Partial<FormFields>): FormFields => ({
  mode: ENCRYPTION_MODE.LUKS2,
  password: "secret",
  passwordConfirmation: "secret",
  isKeepingMethod: false,
  ...values,
});

describe("validate", () => {
  it("returns undefined when encryption is disabled, whatever the passwords", () => {
    const result = validate(
      fields({ mode: ENCRYPTION_MODE.DISABLED, password: "", passwordConfirmation: "other" }),
    );
    expect(result).toBeUndefined();
  });

  it("returns undefined while keeping a method the form cannot configure", () => {
    expect(validate(fields({ isKeepingMethod: true, password: "" }))).toBeUndefined();
  });

  describe.each([ENCRYPTION_MODE.LUKS2, ENCRYPTION_MODE.LUKS2_TPM])("when mode is %s", (mode) => {
    it("returns an error for an empty password", () => {
      const result = validate(fields({ mode, password: "", passwordConfirmation: "" }));
      expect(result?.fields?.password).toBe("Must not be empty.");
    });

    it("returns an error when the confirmation does not match", () => {
      const result = validate(fields({ mode, passwordConfirmation: "other" }));
      expect(result?.fields?.passwordConfirmation).toBe("Must match the password.");
    });

    it("returns undefined when the passwords match", () => {
      expect(validate(fields({ mode }))).toBeUndefined();
    });
  });
});
