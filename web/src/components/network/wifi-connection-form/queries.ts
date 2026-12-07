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
 * Query hooks for the Wi-Fi connection form.
 */

import { useNetworkChanges, useWifiNetworks } from "~/hooks/model/system/network";
import { WifiNetworkStatus } from "~/types/network";

import type { WifiNetwork } from "~/types/network";

const STATUS_ORDER = [
  WifiNetworkStatus.CONNECTED,
  WifiNetworkStatus.CONFIGURED,
  WifiNetworkStatus.NOT_CONFIGURED,
];

/**
 * Wi-Fi networks to offer, kept up to date while the form is open.
 *
 * The connected and configured ones come first, the strongest first within
 * each status.
 */
export function useSortedWifiNetworks(): WifiNetwork[] {
  useNetworkChanges();

  return useWifiNetworks().sort(
    (a, b) =>
      STATUS_ORDER.indexOf(a.status) - STATUS_ORDER.indexOf(b.status) || b.strength - a.strength,
  );
}

/**
 * Query data frozen on mount to protect the form from mid-interaction
 * refetches.
 *
 * @see withFrozenQuery
 */
export type WifiConnectionFormContentQuery = {
  initialNetwork: WifiNetwork;
};

/**
 * Aggregates the query hooks whose data feeds the form's defaultValues. Called
 * at the wrapper level by withFrozenQuery.
 */
export function useWifiConnectionFormContentQuery(): WifiConnectionFormContentQuery {
  return {
    initialNetwork: useWifiNetworks()[0],
  };
}
