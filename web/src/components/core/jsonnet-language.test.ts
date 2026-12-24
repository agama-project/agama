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

import type * as Monaco from "monaco-editor";
import { JSONNET_LANGUAGE_ID, registerJsonnet } from "./jsonnet-language";

const fakeMonaco = (registered: string[] = []) => {
  const languages = {
    getLanguages: jest.fn(() => registered.map((id) => ({ id }))),
    register: jest.fn(),
    setMonarchTokensProvider: jest.fn(),
    setLanguageConfiguration: jest.fn(),
  };
  return { languages, monaco: { languages } as unknown as typeof Monaco };
};

describe("registerJsonnet", () => {
  it("registers the language with its syntax highlighting", () => {
    const { languages, monaco } = fakeMonaco();

    registerJsonnet(monaco);

    expect(languages.register).toHaveBeenCalledWith(
      expect.objectContaining({ id: JSONNET_LANGUAGE_ID }),
    );
    expect(languages.setMonarchTokensProvider).toHaveBeenCalledWith(
      JSONNET_LANGUAGE_ID,
      expect.objectContaining({ keywords: expect.arrayContaining(["local", "function"]) }),
    );
    expect(languages.setLanguageConfiguration).toHaveBeenCalled();
  });

  it("does not register the language twice", () => {
    const { languages, monaco } = fakeMonaco([JSONNET_LANGUAGE_ID]);

    registerJsonnet(monaco);

    expect(languages.register).not.toHaveBeenCalled();
  });

  it("does nothing if Monaco is not available", () => {
    expect(() => registerJsonnet({} as typeof Monaco)).not.toThrow();
  });
});
