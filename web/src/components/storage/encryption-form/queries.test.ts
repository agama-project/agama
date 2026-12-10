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

import { usesUnsupportedMethod } from "./queries";

describe("usesUnsupportedMethod", () => {
  it("returns false without a storage config", () => {
    expect(usesUnsupportedMethod(undefined)).toBe(false);
  });

  it("returns false when every encryption uses LUKS2 or the TPM", () => {
    const storage = {
      drives: [
        { encryption: { luks2: { password: "secret" } } },
        { partitions: [{ encryption: { tpmFde: { password: "secret" } } }] },
      ],
    };
    expect(usesUnsupportedMethod(storage)).toBe(false);
  });

  it("returns true when any encryption uses another method", () => {
    const storage = {
      drives: [{ partitions: [{ encryption: { luks2: { password: "secret" } } }] }],
      volumeGroups: [{ logicalVolumes: [{ encryption: { luks1: { password: "secret" } } }] }],
    };
    expect(usesUnsupportedMethod(storage)).toBe(true);
  });

  it("does not count swap encryptions", () => {
    const storage = { drives: [{ partitions: [{ encryption: "randomSwap" }] }] };
    expect(usesUnsupportedMethod(storage)).toBe(false);
  });
});
