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
 * Query hooks for the encryption form.
 */

import { intersects, isObject } from "radashi";
import { useConfig } from "~/hooks/model/config";

/** Methods the form can configure. The TPM method for BLS bootloaders is written as `luks2`. */
const CONFIGURABLE_METHODS = ["luks2", "tpmFde"];

/** Every `encryption` value found in the given part of the storage config. */
function encryptionsIn(value: unknown): unknown[] {
  if (Array.isArray(value)) return value.flatMap(encryptionsIn);
  if (!isObject(value)) return [];

  return Object.entries(value).flatMap(([key, child]) =>
    key === "encryption" ? [child] : encryptionsIn(child),
  );
}

/**
 * Whether any device is encrypted with a method the form cannot configure,
 * such as LUKS1. Swap encryptions, written as plain names, are not counted.
 */
export function usesUnsupportedMethod(storageConfig: unknown): boolean {
  return encryptionsIn(storageConfig).some(
    (encryption) =>
      isObject(encryption) && !intersects(Object.keys(encryption), CONFIGURABLE_METHODS),
  );
}

/** {@link usesUnsupportedMethod} for the current storage config. */
export function useUsesUnsupportedMethod(): boolean {
  return usesUnsupportedMethod(useConfig()?.storage);
}
