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
import { HelperText, HelperTextItem } from "@patternfly/react-core";
import NestedContent from "~/components/core/NestedContent";
import Text from "~/components/core/Text";
import FieldNestedContent from "~/components/form/FieldNestedContent";
import PasswordCheck from "~/components/users/PasswordCheck";
import { withForm } from "~/hooks/form";
import configModel from "~/model/storage/config-model";
import bootloaderSystem from "~/model/system/bootloader";
import { _ } from "~/i18n";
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

/** What the given mode does, short enough to compare the options at a glance. */
function modeDescription(mode: EncryptionMode): string {
  switch (mode) {
    case ENCRYPTION_MODE.DISABLED:
      // TRANSLATORS: description for disabled encryption mode
      return _("Keep the new file systems unencrypted");
    case ENCRYPTION_MODE.LUKS2:
      // TRANSLATORS: description for LUKS2 encryption mode
      return _("Encrypt and ask for the password on every boot");
    case ENCRYPTION_MODE.LUKS2_TPM:
      // TRANSLATORS: description for LUKS2 with TPM encryption mode
      return _("Encrypt and unlock with the TPM, using the password only as a fallback");
  }
}

/** What the chosen mode does, longer than its description where needed. */
function modeExplanation(mode: EncryptionMode): string {
  if (mode === ENCRYPTION_MODE.LUKS2_TPM) {
    // TRANSLATORS: explanation for LUKS2 with TPM encryption mode
    return _(
      "Encrypt and unlock with the TPM, a security chip built into this computer, using the \
password only as a fallback",
    );
  }

  return modeDescription(mode);
}

/**
 * Whether the TPM needs the new system to boot directly on its first run,
 * which is the case unless the bootloader follows BLS.
 */
function needsDirectBoot(config: ConfigModel.Config | null): boolean {
  const bootloader = config ? configModel.getBootloader(config) : null;

  return !bootloader || !bootloaderSystem.isBls(bootloader);
}

/**
 * Why the TPM is not used, when the config used it but no TPM is available
 * anymore.
 */
function tpmLostNote(mode: EncryptionMode, { config, isTpmAvailable }: EncryptionFieldsProps) {
  if (mode !== ENCRYPTION_MODE.LUKS2 || !isTpmLost(config?.encryption, isTpmAvailable)) return null;

  // TRANSLATORS: shown when the settings used the TPM to unlock the encryption, but this system
  // has no TPM that can do it
  return _("The settings used the TPM, which is not available on this system.");
}

/** What the TPM needs from the first boot, if anything. */
function firstBootNotice(mode: EncryptionMode, config: ConfigModel.Config | null) {
  if (mode !== ENCRYPTION_MODE.LUKS2_TPM || !needsDirectBoot(config)) return null;

  // TRANSLATORS: The word 'directly' is key here. For example, booting to the installer media and
  // then choosing 'Boot from Hard Disk' from there will not work. Keep it short (this is a hint in a
  // form) but keep it clear.
  return _("On its first run, the new system must boot directly from its disk.");
}

type ModeHelpProps = {
  /** What the chosen mode does. */
  explanation: string;
  /** More about the chosen mode, if any. */
  note: string | null;
  /** Something the user has to do for the chosen mode to work, if any. */
  notice: string | null;
};

/**
 * The help under the mode selector: what the chosen mode does, followed by
 * its note and its notice, if any.
 */
function ModeHelp({ explanation, note, notice }: ModeHelpProps) {
  return (
    <FieldNestedContent>
      <Text isBold textStyle="textColorSubtle">
        {explanation}
      </Text>
      {note && <Text textStyle={["fontSizeSm", "textColorSubtle"]}>{note}</Text>}
      {notice && (
        <HelperText>
          <HelperTextItem variant="warning">{notice}</HelperTextItem>
        </HelperText>
      )}
    </FieldNestedContent>
  );
}

/** Options for the mode selector, LUKS2 with TPM only when a TPM is available. */
function modeOptions(isTpmAvailable: boolean): DropdownOption<EncryptionMode>[] {
  const options: DropdownOption<EncryptionMode>[] = [
    {
      value: ENCRYPTION_MODE.DISABLED,
      // TRANSLATORS: encryption mode option
      label: _("Disabled"),
      description: modeDescription(ENCRYPTION_MODE.DISABLED),
    },
    {
      value: ENCRYPTION_MODE.LUKS2,
      // TRANSLATORS: encryption mode option, LUKS2 is an encryption format
      label: _("LUKS2"),
      description: modeDescription(ENCRYPTION_MODE.LUKS2),
    },
  ];

  if (!isTpmAvailable) return options;

  return [
    ...options,
    {
      value: ENCRYPTION_MODE.LUKS2_TPM,
      // TRANSLATORS: encryption mode option, TPM is a security chip (Trusted Platform Module)
      label: _("LUKS2 with TPM"),
      description: modeDescription(ENCRYPTION_MODE.LUKS2_TPM),
    },
  ];
}

/** The mode selector with its help, and the password fields when the mode encrypts. */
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
              {(mode) => (
                <ModeHelp
                  explanation={modeExplanation(mode)}
                  note={tpmLostNote(mode, { config, isTpmAvailable })}
                  notice={firstBootNotice(mode, config)}
                />
              )}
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
