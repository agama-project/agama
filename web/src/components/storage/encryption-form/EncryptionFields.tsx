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
import NestedContent from "~/components/core/NestedContent";
import Text from "~/components/core/Text";
import FieldNestedContent from "~/components/form/FieldNestedContent";
import PasswordCheck from "~/components/users/PasswordCheck";
import { withForm } from "~/hooks/form";
import configModel from "~/model/storage/config-model";
import bootloaderSystem from "~/model/system/bootloader";
import { _, N_ } from "~/i18n";
import { ENCRYPTION_MODE, defaultOptions, isEncrypting } from "./fields";
import { isTpmLost } from "./transformations";

import type { ConfigModel } from "~/model/storage/config-model";
import type { DropdownOption } from "~/components/form/DropdownField";
import type { EncryptionMode } from "./fields";

type EncryptionFieldsProps = {
  /** The storage config the form starts from. */
  config: ConfigModel.Config | null;
  /** Whether a TPM can unlock the encryption with the configured bootloader. */
  isTpmAvailable: boolean;
};

// TRANSLATORS: description of the option for not encrypting the new file systems
const DISABLED_DESCRIPTION = N_("Keep the new file systems unencrypted");

const TPM_EXPLANATION = N_(
  "The password will not be needed to boot and access the data if the TPM can verify the \
integrity of the system.",
);

// TRANSLATORS: The word 'directly' is key here. For example, booting to the installer media and
// then choosing 'Boot from Hard Disk' from there will not work. Keep it short (this is a hint in a
// form) but keep it clear.
const TPM_FDE_INSTRUCTIONS = N_(
  "TPM sealing requires the new system to be booted directly on its first run.",
);

/**
 * What unlocking with the TPM means for the given config.
 *
 * Booting directly on the first run is needed unless the bootloader follows
 * the Boot Loader Specification (BLS).
 */
function tpmExplanation(config: ConfigModel.Config | null): string {
  const bootloader = config ? configModel.getBootloader(config) : null;

  if (bootloader && bootloaderSystem.isBls(bootloader)) return _(TPM_EXPLANATION);

  return [_(TPM_EXPLANATION), _(TPM_FDE_INSTRUCTIONS)].join(" ");
}

/**
 * The help shown under the mode selector, if any.
 *
 * - Disabled: what it means, since nothing else follows.
 * - LUKS2: only when the config used the TPM but no TPM is available anymore.
 * - LUKS2 with TPM: what unlocking with the TPM means.
 */
function modeHelp(mode: EncryptionMode, { config, isTpmAvailable }: EncryptionFieldsProps) {
  switch (mode) {
    case ENCRYPTION_MODE.DISABLED:
      return _(DISABLED_DESCRIPTION);
    case ENCRYPTION_MODE.LUKS2:
      if (!isTpmLost(config?.encryption, isTpmAvailable)) return null;
      // TRANSLATORS: shown when the settings used the TPM to unlock the encryption, but this
      // system has no TPM that can do it
      return _("The TPM is not available, so the password will be needed on every boot.");
    case ENCRYPTION_MODE.LUKS2_TPM:
      return tpmExplanation(config);
  }
}

/** Options for the mode selector, LUKS2 with TPM only when a TPM is available. */
function modeOptions(isTpmAvailable: boolean): DropdownOption<EncryptionMode>[] {
  const options: DropdownOption<EncryptionMode>[] = [
    {
      value: ENCRYPTION_MODE.DISABLED,
      // TRANSLATORS: encryption mode option
      label: _("Disabled"),
      description: _(DISABLED_DESCRIPTION),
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
 * The encryption mode selector, with help about the chosen mode, and the
 * password fields when the mode encrypts.
 */
const EncryptionFields = withForm({
  ...defaultOptions,
  props: { config: null, isTpmAvailable: false } as EncryptionFieldsProps,
  render: function Render({ form, config, isTpmAvailable }) {
    return (
      <>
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
            >
              {(mode) => {
                const help = modeHelp(mode, { config, isTpmAvailable });
                if (!help) return null;

                return (
                  <FieldNestedContent>
                    <Text textStyle="textColorSubtle">{help}</Text>
                  </FieldNestedContent>
                );
              }}
            </field.DropdownField>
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
      </>
    );
  },
});

export default EncryptionFields;
