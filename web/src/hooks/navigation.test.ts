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
import { mockHistoryIndex, mockNavigateFn } from "~/test-utils";
import { useGoBack } from "~/hooks/navigation";

describe("useGoBack", () => {
  afterEach(() => {
    mockHistoryIndex(undefined);
  });

  it("goes back one step when there is an earlier entry", () => {
    mockHistoryIndex(2);
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith(-1);
  });

  it("goes up to the parent route, replacing the entry, on the first entry", () => {
    mockHistoryIndex(0);
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith("..", { replace: true });
  });

  it("goes up when the browser lacks the Navigation API", () => {
    const { result } = renderHook(() => useGoBack());

    result.current();

    expect(mockNavigateFn).toHaveBeenCalledWith("..", { replace: true });
  });
});
