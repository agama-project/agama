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

import { useNavigate } from "react-router";

// The DOM types of TypeScript 5 do not cover the Navigation API: only the part
// read here, optional because not every browser has it. TypeScript 6 includes
// it and rejects this declaration, so it goes away with that upgrade.
declare global {
  interface Window {
    navigation?: { currentEntry: { index: number } | null };
  }
}

/**
 * Whether the current history entry has an earlier one in the same tab that
 * belongs to the installer.
 *
 * Uses the browser's Navigation API, whose history only lists entries of the
 * installer's own origin. Browsers without it get `false`, so pages go up to
 * their parent instead of back: a less precise destination, but never one
 * outside the installer.
 *
 * @see https://developer.mozilla.org/docs/Web/API/Navigation_API
 */
export function hasEarlierEntry(): boolean {
  return (window.navigation?.currentEntry?.index ?? 0) > 0;
}

/**
 * Returns a function that leaves the current page the way Back would.
 *
 * - With an earlier installer entry in the tab, it goes back one step, to
 *   wherever the user came from.
 * - Otherwise (the page was opened directly, e.g. from a pasted link), it goes
 *   up to the parent route and replaces the current entry, so going back does
 *   not return to the page just left and never leaves the installer.
 *
 * Every action that returns the user from a page (Cancel, leaving after a
 * save) goes through this function, so the rule lives in one place.
 */
export function useGoBack() {
  const navigate = useNavigate();

  return () => {
    if (hasEarlierEntry()) {
      navigate(-1);
    } else {
      navigate("..", { replace: true });
    }
  };
}
