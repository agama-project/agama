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
import { buildPayload, isTpmLost, toFormValues } from "./transformations";

describe("toFormValues", () => {
  it("returns disabled mode and empty passwords when there is no encryption", () => {
    expect(toFormValues(undefined, true, false)).toEqual({
      mode: ENCRYPTION_MODE.DISABLED,
      password: "",
      passwordConfirmation: "",
      isKeepingMethod: false,
    });
  });

  it("returns luks2 with both passwords prefilled when the TPM is not used", () => {
    expect(toFormValues({ password: "secret", tpm: false }, true, false)).toEqual({
      mode: ENCRYPTION_MODE.LUKS2,
      password: "secret",
      passwordConfirmation: "secret",
      isKeepingMethod: false,
    });
  });

  it("returns luks2Tpm when the TPM is used and available", () => {
    const values = toFormValues({ password: "secret", tpm: true }, true, false);
    expect(values.mode).toBe(ENCRYPTION_MODE.LUKS2_TPM);
  });

  it("falls back to luks2 when the TPM is used but not available", () => {
    const values = toFormValues({ password: "secret", tpm: true }, false, false);
    expect(values.mode).toBe(ENCRYPTION_MODE.LUKS2);
  });

  it("keeps a method the form cannot configure", () => {
    const values = toFormValues({ password: "secret", tpm: false }, true, true);
    expect(values.isKeepingMethod).toBe(true);
  });
});

describe("isTpmLost", () => {
  it("returns true when the TPM is used but not available", () => {
    expect(isTpmLost({ password: "secret", tpm: true }, false)).toBe(true);
  });

  it("returns false when the TPM is available", () => {
    expect(isTpmLost({ password: "secret", tpm: true }, true)).toBe(false);
  });

  it("returns false when the TPM is not used", () => {
    expect(isTpmLost({ password: "secret", tpm: false }, false)).toBe(false);
  });

  it("returns false when there is no encryption", () => {
    expect(isTpmLost(undefined, false)).toBe(false);
  });
});

describe("buildPayload", () => {
  it("returns undefined when encryption is disabled", () => {
    expect(buildPayload({ mode: ENCRYPTION_MODE.DISABLED, password: "secret" })).toBeUndefined();
  });

  it("returns a config without TPM for luks2", () => {
    expect(buildPayload({ mode: ENCRYPTION_MODE.LUKS2, password: "secret" })).toEqual({
      password: "secret",
      tpm: false,
    });
  });

  it("returns a config with TPM for luks2Tpm", () => {
    expect(buildPayload({ mode: ENCRYPTION_MODE.LUKS2_TPM, password: "secret" })).toEqual({
      password: "secret",
      tpm: true,
    });
  });
});
