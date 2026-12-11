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

import { renderHook } from "@testing-library/react";
import { UNSAFE_createHashHistory as createHashHistory } from "react-router";
import { mockNavigateFn } from "~/test-utils";
import { hasEarlierEntry, useGoBack } from "~/hooks/navigation";

describe("useGoBack", () => {
  afterEach(() => {
    window.history.replaceState(null, "");
  });

  it("goes back one step when there is an earlier entry", () => {
    window.history.replaceState({ idx: 2 }, "");
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith(-1);
  });

  it("goes up to the parent route, replacing the entry, on the first entry", () => {
    window.history.replaceState({ idx: 0 }, "");
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith("..", { replace: true });
  });

  it("goes up when the history state carries no index", () => {
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith("..", { replace: true });
  });
});

describe("hasEarlierEntry with React Router's hash history", () => {
  // Guards the React Router internal that hasEarlierEntry relies on: the
  // index stored in window.history.state.
  it("follows pushes and replaces", () => {
    const history = createHashHistory();
    expect(hasEarlierEntry()).toBe(false);

    history.push("/system");
    expect(hasEarlierEntry()).toBe(true);

    history.replace("/");
    expect(hasEarlierEntry()).toBe(true);
    expect(window.history.state.idx).toBe(1);
  });
});
