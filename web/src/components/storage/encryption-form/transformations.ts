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
 * Conversions between the encryption config and the form values.
 */

import { ENCRYPTION_MODE } from "./fields";

import type { ConfigModel } from "~/model/storage/config-model";
import type { EncryptionMode, FormFields } from "./fields";

/** The mode for the given config, LUKS2 if it uses a TPM that is not available. */
function toMode(encryption: ConfigModel.Encryption | undefined, isTpmAvailable: boolean) {
  if (!encryption) return ENCRYPTION_MODE.DISABLED;
  if (encryption.tpm && isTpmAvailable) return ENCRYPTION_MODE.LUKS2_TPM;

  return ENCRYPTION_MODE.LUKS2;
}

/** Initial form values for the given config, with the stored password in both fields. */
export function toFormValues(
  encryption: ConfigModel.Encryption | undefined,
  isTpmAvailable: boolean,
  usesUnsupportedMethod: boolean,
): FormFields {
  const password = encryption?.password ?? "";

  return {
    mode: toMode(encryption, isTpmAvailable),
    password,
    passwordConfirmation: password,
    isKeepingMethod: usesUnsupportedMethod,
  };
}

/** Whether the given config uses the TPM, but no TPM is available. */
export function isTpmLost(
  encryption: ConfigModel.Encryption | undefined,
  isTpmAvailable: boolean,
): boolean {
  return !!encryption?.tpm && !isTpmAvailable;
}

/** The encryption config for the given form values, `undefined` to disable it. */
export function buildPayload({
  mode,
  password,
}: {
  mode: EncryptionMode;
  password: string;
}): ConfigModel.Encryption | undefined {
  if (mode === ENCRYPTION_MODE.DISABLED) return undefined;

  return { password, tpm: mode === ENCRYPTION_MODE.LUKS2_TPM };
}
