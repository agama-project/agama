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
import { screen, waitFor } from "@testing-library/react";
import { installerRender, mockHistoryIndex, mockNavigateFn } from "~/test-utils";

import type { UserEvent } from "@testing-library/user-event";
import type { ConfigModel } from "~/model/storage/config-model";

const mockUseConfigModel = jest.fn();
const mockSetEncryption = jest.fn();
const mockUseIsTpmAvailable = jest.fn();

jest.mock("~/components/users/PasswordCheck", () => ({ id }: { id: string }) => (
  <div id={id}>PasswordCheck Mock</div>
));

jest.mock("~/hooks/model/storage/config-model", () => ({
  useConfigModel: () => mockUseConfigModel(),
  useSetEncryption: () => mockSetEncryption,
  useIsTpmAvailable: () => mockUseIsTpmAvailable(),
}));

import EncryptionForm from "./Form";

const noEncryptionConfig: ConfigModel.Config = {};
const luks2Config: ConfigModel.Config = { encryption: { password: "12345", tpm: false } };
const tpmConfig: ConfigModel.Config = { encryption: { password: "12345", tpm: true } };

/** The option names include their descriptions, so they are matched by start. */
const OPTION = {
  disabled: /^Disabled/,
  luks2: /^Enabled Encrypt/,
  luks2Tpm: /^Enabled with TPM unlocking/,
};

async function chooseMode(user: UserEvent, option: RegExp) {
  await user.click(screen.getByRole("button", { name: /^Encryption/ }));
  await user.click(screen.getByRole("option", { name: option }));
}

async function fillPasswords(user: UserEvent, password: string, confirmation: string) {
  await user.type(screen.getByLabelText("Password"), password);
  await user.type(screen.getByLabelText("Password confirmation"), confirmation);
}

describe("EncryptionForm", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    mockUseConfigModel.mockReturnValue(noEncryptionConfig);
    mockUseIsTpmAvailable.mockReturnValue(true);
  });

  afterEach(() => {
    mockHistoryIndex(undefined);
  });

  it("names the page in the breadcrumbs", () => {
    installerRender(<EncryptionForm />);
    screen.getByText("Configure encryption");
  });

  it("describes what encryption protects", () => {
    installerRender(<EncryptionForm />);
    screen.getByText(/Protection for the information stored at the new file systems/);
  });

  describe("when there is no encryption", () => {
    it("starts with encryption disabled and no password fields", () => {
      installerRender(<EncryptionForm />);
      expect(screen.getByRole("button", { name: /^Encryption/ })).toHaveTextContent("Disabled");
      expect(screen.queryByLabelText("Password")).toBeNull();
    });

    it("saves LUKS2 encryption with the typed password and goes back", async () => {
      mockHistoryIndex(1);
      const { user } = installerRender(<EncryptionForm />);
      await chooseMode(user, OPTION.luks2);
      await fillPasswords(user, "12345", "12345");
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await waitFor(() =>
        expect(mockSetEncryption).toHaveBeenCalledWith({ password: "12345", tpm: false }),
      );
      expect(mockNavigateFn).toHaveBeenCalledWith(-1);
    });

    it("does not save an empty password", async () => {
      const { user } = installerRender(<EncryptionForm />);
      await chooseMode(user, OPTION.luks2);
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await screen.findByText("Must not be empty.");
      expect(mockSetEncryption).not.toHaveBeenCalled();
    });

    it("does not save a confirmation that does not match", async () => {
      const { user } = installerRender(<EncryptionForm />);
      await chooseMode(user, OPTION.luks2);
      await fillPasswords(user, "12345", "54321");
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await screen.findByText("Must match the password.");
      expect(mockSetEncryption).not.toHaveBeenCalled();
    });
  });

  describe("when encryption is configured", () => {
    it("starts with the stored password in both fields", () => {
      mockUseConfigModel.mockReturnValue(luks2Config);
      installerRender(<EncryptionForm />);
      expect(screen.getByLabelText("Password")).toHaveValue("12345");
      expect(screen.getByLabelText("Password confirmation")).toHaveValue("12345");
    });

    it("ties the message about the password to its field", () => {
      mockUseConfigModel.mockReturnValue(luks2Config);
      installerRender(<EncryptionForm />);
      expect(screen.getByLabelText("Password")).toHaveAccessibleDescription("PasswordCheck Mock");
    });

    it("disables encryption when choosing Disabled", async () => {
      mockUseConfigModel.mockReturnValue(luks2Config);
      const { user } = installerRender(<EncryptionForm />);
      await chooseMode(user, OPTION.disabled);
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await waitFor(() => expect(mockSetEncryption).toHaveBeenCalledWith(undefined));
    });

    it("keeps the TPM when it is used and available", async () => {
      mockUseConfigModel.mockReturnValue(tpmConfig);
      const { user } = installerRender(<EncryptionForm />);
      expect(screen.getByRole("button", { name: /^Encryption/ })).toHaveTextContent(
        "Enabled with TPM unlocking",
      );
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await waitFor(() =>
        expect(mockSetEncryption).toHaveBeenCalledWith({ password: "12345", tpm: true }),
      );
    });

    it("falls back to LUKS2 when the TPM is used but not available", async () => {
      mockUseConfigModel.mockReturnValue(tpmConfig);
      mockUseIsTpmAvailable.mockReturnValue(false);
      const { user } = installerRender(<EncryptionForm />);
      expect(screen.getByRole("button", { name: /^Encryption/ })).toHaveTextContent(/^Enabled$/);
      await user.click(screen.getByRole("button", { name: "Accept" }));
      await waitFor(() =>
        expect(mockSetEncryption).toHaveBeenCalledWith({ password: "12345", tpm: false }),
      );
    });
  });

  describe("LUKS2 with TPM option", () => {
    it("is offered when a TPM is available", async () => {
      const { user } = installerRender(<EncryptionForm />);
      await user.click(screen.getByRole("button", { name: /^Encryption/ }));
      screen.getByRole("option", { name: OPTION.luks2Tpm });
    });

    it("is not offered when no TPM is available", async () => {
      mockUseIsTpmAvailable.mockReturnValue(false);
      const { user } = installerRender(<EncryptionForm />);
      await user.click(screen.getByRole("button", { name: /^Encryption/ }));
      expect(screen.queryByRole("option", { name: OPTION.luks2Tpm })).toBeNull();
    });
  });

  describe("help under the encryption selector", () => {
    it("says what Disabled does", () => {
      installerRender(<EncryptionForm />);
      screen.getByText("Keep the new file systems unencrypted");
    });

    it("says what LUKS2 does", () => {
      mockUseConfigModel.mockReturnValue(luks2Config);
      installerRender(<EncryptionForm />);
      screen.getByText("Encrypt the information, the password will be requested on each boot");
    });

    it("says what LUKS2 with TPM does and what the TPM is", () => {
      mockUseConfigModel.mockReturnValue(tpmConfig);
      installerRender(<EncryptionForm />);
      screen.getByText(
        /The Trusted Platform Module \(TPM\) will verify the integrity of the system/,
      );
    });

    it("keeps the TPM option description short in the menu", async () => {
      const { user } = installerRender(<EncryptionForm />);
      await user.click(screen.getByRole("button", { name: /^Encryption/ }));
      const option = screen.getByRole("option", { name: OPTION.luks2Tpm });
      expect(option).toHaveTextContent("use the TPM to decrypt automatically");
      expect(option).not.toHaveTextContent("Trusted Platform Module");
    });

    it("says when the password is used if the TPM unlocks the encryption", () => {
      mockUseConfigModel.mockReturnValue(tpmConfig);
      installerRender(<EncryptionForm />);
      screen.getByText("The password will be requested only if TPM unlocking fails.");
    });

    it("does not say when the password is used if no TPM unlocks the encryption", () => {
      mockUseConfigModel.mockReturnValue(luks2Config);
      installerRender(<EncryptionForm />);
      expect(
        screen.queryByText("The password will be requested only if TPM unlocking fails."),
      ).toBeNull();
    });

    it("says why when the TPM is used but not available", () => {
      mockUseConfigModel.mockReturnValue(tpmConfig);
      mockUseIsTpmAvailable.mockReturnValue(false);
      installerRender(<EncryptionForm />);
      screen.getByText("Encrypt the information, the password will be requested on each boot");
      screen.getByText("The settings used the TPM, which is not available on this system.");
    });
  });
});
