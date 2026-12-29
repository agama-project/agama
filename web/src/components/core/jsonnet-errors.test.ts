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

import { parseJsonnetError } from "./jsonnet-errors";

describe("parseJsonnetError", () => {
  it("parses a location with a column range", () => {
    const error = [
      "Jsonnet evaluation failed:",
      `profile.jsonnet:28:32-34 Expected token then but got (IDENTIFIER, "th")`,
      "",
      "    id: if memory < 1000000000 th en 'MicroOS' else 'Tumbleweed',",
    ].join("\n");

    expect(parseJsonnetError(error)).toEqual({
      startLine: 28,
      startColumn: 32,
      endLine: 28,
      endColumn: 34,
      message: `Expected token then but got (IDENTIFIER, "th")`,
    });
  });

  it("parses a location with a single position", () => {
    expect(parseJsonnetError("profile.jsonnet:3:7 Unexpected: }")).toEqual({
      startLine: 3,
      startColumn: 7,
      message: "Unexpected: }",
    });
  });

  it("parses a multi-line location", () => {
    expect(parseJsonnetError("profile.jsonnet:(3:7)-(5:2) Unterminated block")).toEqual({
      startLine: 3,
      startColumn: 7,
      endLine: 5,
      endColumn: 2,
      message: "Unterminated block",
    });
  });

  it("returns undefined if there is no location", () => {
    expect(parseJsonnetError("Something went wrong")).toBeUndefined();
  });
});
