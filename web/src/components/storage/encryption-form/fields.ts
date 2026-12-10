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

import { formOptions } from "@tanstack/react-form";

/**
 * How the new file systems are encrypted.
 *
 * - `DISABLED`: not encrypted.
 * - `LUKS2`: encrypted, asking for the password on every boot.
 * - `LUKS2_TPM`: encrypted, unlocked by the TPM, with the password as a fallback.
 */
export const ENCRYPTION_MODE = {
  DISABLED: "disabled",
  LUKS2: "luks2",
  LUKS2_TPM: "luks2Tpm",
} as const;

export type EncryptionMode = (typeof ENCRYPTION_MODE)[keyof typeof ENCRYPTION_MODE];

/** Whether the given mode encrypts, and so needs a password. */
export function isEncrypting(mode: EncryptionMode): boolean {
  return mode !== ENCRYPTION_MODE.DISABLED;
}

/** Form field types */

export type FormFields = {
  mode: EncryptionMode;
  /** Kept when switching to DISABLED, so going back restores it. */
  password: string;
  passwordConfirmation: string;
  /**
   * Whether to keep a method the form cannot configure. Not saved: it only
   * decides what is shown and whether anything is saved.
   */
  isKeepingMethod: boolean;
};

/** Default values */

const defaultValues: FormFields = {
  mode: ENCRYPTION_MODE.DISABLED,
  password: "",
  passwordConfirmation: "",
  isKeepingMethod: false,
};

export const defaultOptions = formOptions({ defaultValues });
