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
 * Field definitions for the Wi-Fi connection form: types, constants, and
 * defaults.
 *
 * validations.ts and transformations.ts build on these definitions, importing
 * the types and constants they need. The imports go one way only: this module
 * never imports from them, so every field stays defined in a single place.
 */

import { formOptions } from "@tanstack/react-form";

import type { WirelessSecurity } from "~/types/network";

/** Exported domain constants */

/**
 * Securities offered by this form.
 */
export const SUPPORTED_SECURITIES: WirelessSecurity[] = ["none", "wpa-psk", "wpa-eap"];

/**
 * EAP methods offered for WPA Enterprise networks, with their inner (phase 2)
 * authentication methods, the first one being the default.
 */
export const EAP_METHODS = {
  peap: {
    label: "PEAP",
    phase2Auth: [
      { value: "mschapv2", label: "MSCHAPv2" },
      { value: "gtc", label: "GTC" },
      { value: "md5", label: "MD5" },
    ],
  },
  ttls: {
    label: "TTLS",
    phase2Auth: [
      { value: "pap", label: "PAP" },
      { value: "mschapv2", label: "MSCHAPv2" },
      { value: "mschap", label: "MSCHAP" },
      { value: "chap", label: "CHAP" },
    ],
  },
};

export type EapMethod = keyof typeof EAP_METHODS;

/** Types */

export type WirelessFormFields = {
  ssid: string;
  security: WirelessSecurity;
  password: string;
};

export type EapFormFields = {
  eapMethod: EapMethod;
  eapPhase2Auth: string;
  eapIdentity: string;
  eapPassword: string;
  eapAnonymousIdentity: string;
};

export type FormFields = WirelessFormFields & EapFormFields;

/** Default values */

/**
 * Default values for all WifiConnectionForm fields.
 *
 * Composed from field groups: wireless and EAP.
 */
const defaultValues: FormFields = {
  // Wireless fields
  ssid: "",
  security: "none",
  password: "",

  // EAP fields
  eapMethod: "peap",
  eapPhase2Auth: EAP_METHODS.peap.phase2Auth[0].value,
  eapIdentity: "",
  eapPassword: "",
  eapAnonymousIdentity: "",
};

/**
 * Shared form options for WifiConnectionForm and its sub-components.
 * Sub-components spread these options in their withForm definition.
 */
export const defaultOptions = formOptions({
  defaultValues,
});
