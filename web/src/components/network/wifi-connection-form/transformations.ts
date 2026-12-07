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
 * Transformation functions for the Wi-Fi connection form.
 *
 * This module handles conversion between Wi-Fi networks, {@link Connection}
 * structures and form field values. It provides:
 *
 * - **buildPayload**: Converts form values to a Connection for API mutations
 * - **toFormValues**: Converts a Wi-Fi network to initial form values
 *
 * ## Data Flow
 *
 * ```
 * Initial load:
 *   WifiNetwork → toFormValues() → FormValues → TanStack Form state
 *
 * Form submission:
 *   TanStack Form state → FormValues → buildPayload() → Connection → API
 * ```
 */

import { Connection, Wireless } from "~/types/network";
import { defaultOptions } from "./fields";

import type { WifiNetwork, WirelessSecurity } from "~/types/network";

type FormValues = typeof defaultOptions.defaultValues;

/**
 * Infers the security to pre-select from the ones a network supports.
 *
 * WPA Enterprise is only pre-selected when the network does not offer WPA
 * Personal too, so those who only have the password are not asked for more.
 */
export function securityFrom(supported: string[]): WirelessSecurity {
  if (supported.includes("802.1X") && !supported.includes("PSK")) return "wpa-eap";
  if (supported.includes("WPA2")) return "wpa-psk";
  if (supported.includes("WPA1")) return "wpa-psk";
  return "none";
}

/**
 * Maps the network to connect to into initial form values.
 */
export function toFormValues(network: WifiNetwork): Partial<FormValues> {
  return {
    ssid: network.ssid,
    security: securityFrom(network.security),
  };
}

/**
 * Builds a {@link Connection} from the validated form values.
 *
 * Only the values meaningful for the selected security are included. They are
 * set on top of the network's existing connection, if any, so the settings the
 * form does not show (e.g., the IP settings or the PEAP version) are kept.
 */
export function buildPayload(formValues: FormValues, connection?: Connection): Connection {
  return new Connection(connection?.id ?? formValues.ssid, {
    ...connection,
    wireless: new Wireless({
      ...connection?.wireless,
      ssid: formValues.ssid,
      security: formValues.security,
      password: formValues.security === "wpa-psk" ? formValues.password : undefined,
      hidden: false,
    }),
    ieee8021x:
      formValues.security === "wpa-eap"
        ? {
            ...connection?.ieee8021x,
            eap: [formValues.eapMethod],
            phase2Auth: formValues.eapPhase2Auth,
            identity: formValues.eapIdentity,
            password: formValues.eapPassword,
            anonymousIdentity: formValues.eapAnonymousIdentity || undefined,
          }
        : undefined,
  });
}
