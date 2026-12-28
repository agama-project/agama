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
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { plainRender } from "~/test-utils";
import ConfigEditor from "./ConfigEditor";

const mockIsoTimestamp = jest.fn();
jest.mock("~/utils", () => ({
  ...jest.requireActual("~/utils"),
  isoTimestamp: () => mockIsoTimestamp(),
}));

let mockMarkers: object[] = [];
const mockFormatAction = { run: jest.fn() };
const mockSetModelMarkers = jest.fn();
const mockModel = {
  uri: { toString: () => "inmemory://model/1" },
  isDisposed: () => false,
  validatePosition: (p: { lineNumber: number; column: number }) => p,
  getWordAtPosition: () => null,
};
const mockEditor = {
  getAction: jest.fn(() => mockFormatAction),
  setPosition: jest.fn(),
  revealPositionInCenter: jest.fn(),
  focus: jest.fn(),
  getModel: () => mockModel,
  onDidDispose: jest.fn(),
};
const mockMonaco = {
  MarkerSeverity: { Error: 8, Warning: 4, Info: 2 },
  editor: {
    getModelMarkers: () => mockMarkers,
    onDidChangeMarkers: () => ({ dispose: jest.fn() }),
    setModelMarkers: mockSetModelMarkers,
  },
};

// Monaco editor is too heavy to render in tests; replace with a lightweight stub
// that exposes the props we care about.
jest.mock("@patternfly/react-code-editor", () => ({
  CodeEditorControl: ({
    onClick,
    "aria-label": label,
    isDisabled,
    icon,
  }: {
    onClick: () => void;
    "aria-label": string;
    isDisabled?: boolean;
    icon?: React.ReactNode;
  }) => (
    <button onClick={onClick} aria-label={label} disabled={isDisabled}>
      {icon}
    </button>
  ),
  CodeEditor: ({
    code,
    customControls,
    downloadFileName,
    headerMainContent,
    isReadOnly,
    language,
    emptyState,
    onChange,
    onEditorDidMount,
  }: {
    code?: string;
    customControls?: React.ReactNode;
    downloadFileName: string;
    headerMainContent?: React.ReactNode;
    isReadOnly?: boolean;
    language?: string;
    emptyState?: React.ReactNode;
    onChange?: (value: string) => void;
    onEditorDidMount?: (editor: unknown, monaco: unknown) => void;
  }) => {
    React.useEffect(() => {
      if (code === undefined) return;
      onEditorDidMount?.(mockEditor, mockMonaco);
      // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [code === undefined]);

    return code === undefined ? (
      <>{emptyState}</>
    ) : (
      <div>
        <pre aria-label="Configuration code">{code}</pre>
        <div aria-label="Download filename">{downloadFileName}</div>
        <div aria-label="File type">{headerMainContent}</div>
        <div aria-label="Language">{language}</div>
        <div aria-label="Read only">{String(!!isReadOnly)}</div>
        <div>{customControls}</div>
        <button
          onClick={() => onChange?.('{"software":{"product":"Updated"}}')}
          aria-label="Update code"
        >
          Update
        </button>
      </div>
    );
  },
  Language: { json: "json", plaintext: "plaintext" },
}));

jest.mock("@monaco-editor/react", () => ({
  loader: {
    config: jest.fn(),
  },
}));

jest.mock("monaco-editor", () => ({}));

// fetchSpy answers the requests for both the configuration and the schema
jest.mock("~/api", () => ({
  ...jest.requireActual("~/api"),
  getConfig: async () => JSON.parse(await (await global.fetch("/api/config")).text()),
}));

let queryClient: QueryClient;
// refreshes the configuration on the server events, as the app does
const emitEvent = (event: { type: string; scope?: string }) => {
  if (event.type === "ProposalChanged") queryClient.invalidateQueries({ queryKey: ["config"] });
};

const renderEditor = (ui: React.ReactElement) => {
  queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false, refetchOnMount: false, structuralSharing: false } },
  });
  const wrap = (e: React.ReactElement) => (
    <QueryClientProvider client={queryClient}>{e}</QueryClientProvider>
  );
  const result = plainRender(wrap(ui));
  return { ...result, rerender: (e: React.ReactElement) => result.rerender(wrap(e)) };
};

const mockConfig = { software: { product: "Agama" } };

global.fetch = jest.fn();
const fetchSpy = global.fetch as jest.Mock;

const renderConfigEditorDialog = () => {
  const { user } = renderEditor(<ConfigEditor />);
  return { user };
};

describe("ConfigEditor", () => {
  beforeEach(() => {
    mockIsoTimestamp.mockReturnValue("2026-06-03T10-30-00-000Z");
    fetchSpy.mockReset();
  });

  it("shows a spinner while the config is loading", () => {
    fetchSpy.mockReturnValue(new Promise(() => {}));
    renderConfigEditorDialog();

    screen.getByRole("progressbar");
  });

  it("moves the focus to the editor once it is loaded", async () => {
    mockEditor.focus.mockClear();
    fetchSpy.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(JSON.stringify(mockConfig)),
    } as Response);

    renderConfigEditorDialog();
    expect(mockEditor.focus).not.toHaveBeenCalled();

    await screen.findByLabelText("Configuration code");
    expect(mockEditor.focus).toHaveBeenCalledTimes(1);
  });

  it("reformats the document with the editor formatter", async () => {
    fetchSpy.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(JSON.stringify(mockConfig)),
    } as Response);
    const { user } = renderConfigEditorDialog();

    await user.click(await screen.findByRole("button", { name: "Reformat" }));

    expect(mockEditor.getAction).toHaveBeenCalledWith("editor.action.formatDocument");
    expect(mockFormatAction.run).toHaveBeenCalled();
  });

  it("displays the config content once loaded", async () => {
    fetchSpy.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(JSON.stringify(mockConfig)),
    } as Response);

    renderConfigEditorDialog();

    await waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());

    expect(screen.getByLabelText("Configuration code").textContent).toBe(
      JSON.stringify(mockConfig, null, 2),
    );
  });

  // The extension is omitted here on purpose: CodeEditor appends it based on
  // its language prop.
  it("uses a timestamped filename without extension for the download", async () => {
    fetchSpy.mockResolvedValue({
      text: () => Promise.resolve(JSON.stringify(mockConfig)),
    } as Response);

    renderConfigEditorDialog();

    await waitFor(() => {
      expect(screen.getByLabelText("Download filename")).toHaveTextContent(
        "agama-config-2026-06-03T10-30-00-000Z",
      );
    });
  });

  it("falls back to an empty config on fetch error", async () => {
    fetchSpy.mockRejectedValue(new Error("network error"));
    // mock console.error, the error is expected, do not print it on the terminal
    jest.spyOn(global.console, "error").mockImplementation(() => {});

    renderConfigEditorDialog();

    await waitFor(() => {
      expect(screen.queryByRole("progressbar")).toBeNull();
      expect(screen.getByLabelText("Configuration code")).toHaveTextContent("");
    });

    // remove the console mock
    jest.spyOn(global.console, "error").mockRestore();
  });

  it("calls onChange when config is loaded and when edited", async () => {
    const mockOnChange = jest.fn();
    fetchSpy.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(JSON.stringify(mockConfig)),
    } as Response);

    const { user } = renderEditor(<ConfigEditor onChange={mockOnChange} />);

    await waitFor(() => {
      expect(mockOnChange).toHaveBeenCalledWith(JSON.stringify(mockConfig, null, 2));
    });

    await user.click(screen.getByRole("button", { name: "Update code" }));
    expect(mockOnChange).toHaveBeenCalledWith('{"software":{"product":"Updated"}}');
  });

  describe("when the content has validation problems", () => {
    beforeEach(() => {
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(mockConfig)),
      } as Response);
    });

    afterEach(() => {
      mockMarkers = [];
    });

    it("does not show any problem list if there are no problems", async () => {
      mockMarkers = [];
      renderConfigEditorDialog();
      await screen.findByLabelText("Configuration code");
      expect(screen.queryByRole("button", { name: /errors?$/ })).toBeNull();
    });

    it("shows the problems collapsed by default and expands them on demand", async () => {
      mockMarkers = [
        { severity: 8, startLineNumber: 9, startColumn: 4, message: "Must not be empty." },
        { severity: 8, startLineNumber: 3, startColumn: 7, message: "Must be true or false." },
        { severity: 2, startLineNumber: 5, message: "Just a hint." },
      ];
      const { user } = renderConfigEditorDialog();

      const toggle = await screen.findByRole("button", { name: "Show 2 errors" });
      expect(screen.queryByText("Line 3:")).not.toBeVisible();

      await user.click(toggle);
      await screen.findByRole("button", { name: "Hide 2 errors" });
      const items = screen.getAllByText(/^Line \d+:/);
      expect(items.map((i) => i.textContent)).toEqual(["Line 3:", "Line 9:"]);
      screen.getByText(/Must be true or false\./);
      screen.getByText(/Must not be empty\./);
    });

    it("moves the cursor to the problem position when clicking the line link", async () => {
      mockMarkers = [
        { severity: 8, startLineNumber: 3, startColumn: 7, message: "Must be true or false." },
      ];
      const { user } = renderConfigEditorDialog();

      await user.click(await screen.findByRole("button", { name: "Show 1 error" }));
      // the editor is also focused when mounted, ignore that call
      mockEditor.focus.mockClear();
      await user.click(screen.getByRole("button", { name: "Line 3:" }));

      expect(mockEditor.setPosition).toHaveBeenCalledWith({ lineNumber: 3, column: 7 });
      expect(mockEditor.revealPositionInCenter).toHaveBeenCalledWith({ lineNumber: 3, column: 7 });
      expect(mockEditor.focus).toHaveBeenCalled();
    });

    it("uses the singular form for a single problem", async () => {
      mockMarkers = [{ severity: 8, startLineNumber: 1, message: "Oops." }];
      renderConfigEditorDialog();
      await screen.findByRole("button", { name: "Show 1 error" });
    });
  });

  describe("opening a file", () => {
    // jsdom does not implement File#text()
    const makeFile = (content: string, name: string, type = "application/json") => {
      const file = new File([content], name, { type });
      Object.defineProperty(file, "text", {
        configurable: true,
        value: () => Promise.resolve(content),
      });
      return file;
    };

    const original = JSON.stringify(mockConfig, null, 2);

    const renderLoaded = async (onChange?: (code: string) => void) => {
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(mockConfig)),
      } as Response);
      const result = renderEditor(<ConfigEditor onChange={onChange} />);
      await screen.findByLabelText("Configuration code");
      return result;
    };

    it("loads the content of the selected JSON file into the editor", async () => {
      const onChange = jest.fn();
      const { user } = await renderLoaded(onChange);
      const file = makeFile('{"software":{"product":"Other"}}', "config.json");

      await user.upload(screen.getByTestId("config-file-input"), file);

      const expected = JSON.stringify({ software: { product: "Other" } }, null, 2);
      await waitFor(() =>
        expect(screen.getByLabelText("Configuration code").textContent).toBe(expected),
      );
      expect(onChange).toHaveBeenLastCalledWith(expected);
    });

    describe("when the editor is read only", () => {
      const renderReadOnly = async () => {
        fetchSpy.mockResolvedValue({
          ok: true,
          text: () => Promise.resolve(JSON.stringify(mockConfig)),
        } as Response);
        const onChange = jest.fn();
        const result = renderEditor(<ConfigEditor onChange={onChange} isReadOnly />);
        await screen.findByLabelText("Configuration code");
        onChange.mockClear();
        return { ...result, onChange };
      };

      it("makes the code editor read only", async () => {
        await renderReadOnly();
        expect(screen.getByLabelText("Read only")).toHaveTextContent("true");
      });

      it("does not allow opening a file", async () => {
        const { onChange } = await renderReadOnly();
        expect(screen.getByRole("button", { name: "Open file" })).toBeDisabled();
        expect(screen.getByRole("button", { name: "Reformat" })).toBeDisabled();

        fireEvent.change(screen.getByTestId("config-file-input"), {
          target: { files: [makeFile('{"a":1}', "config.json")] },
        });
        await new Promise((resolve) => setTimeout(resolve, 0));

        expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
        expect(onChange).not.toHaveBeenCalled();
      });

      it("ignores dropped files", async () => {
        const { onChange } = await renderReadOnly();

        fireEvent.drop(screen.getByTestId("config-editor-drop-zone"), {
          dataTransfer: { types: ["Files"], files: [makeFile('{"a":1}', "config.json")] },
        });
        await new Promise((resolve) => setTimeout(resolve, 0));

        expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
        expect(onChange).not.toHaveBeenCalled();
      });
    });

    it("shows the file type in the header", async () => {
      const { user } = await renderLoaded();
      expect(screen.getByLabelText("File type")).toHaveTextContent("JSON");
      expect(screen.getByLabelText("Language")).toHaveTextContent("json");

      await user.upload(
        screen.getByTestId("config-file-input"),
        makeFile("{ software: { product: 'X' } }", "config.jsonnet", ""),
      );

      await waitFor(() => expect(screen.getByLabelText("File type")).toHaveTextContent("Jsonnet"));
      expect(screen.getByLabelText("Language")).toHaveTextContent("jsonnet");
    });

    it("does not offer reformatting Jsonnet files", async () => {
      const { user } = await renderLoaded();
      screen.getByRole("button", { name: "Reformat" });

      await user.upload(
        screen.getByTestId("config-file-input"),
        makeFile("{}", "profile.jsonnet", ""),
      );

      await waitFor(() => expect(screen.queryByRole("button", { name: "Reformat" })).toBeNull());
    });

    it("offers validating only for Jsonnet files", async () => {
      const onValidate = jest.fn();
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(mockConfig)),
      } as Response);
      const { user } = renderEditor(<ConfigEditor onValidate={onValidate} />);
      await screen.findByLabelText("Configuration code");
      const input = screen.getByTestId("config-file-input");
      expect(screen.queryByRole("button", { name: "Validate" })).toBeNull();

      await user.upload(input, makeFile("{}", "profile.jsonnet", ""));
      await user.click(await screen.findByRole("button", { name: "Validate" }));
      expect(onValidate).toHaveBeenCalledTimes(1);

      await user.upload(input, makeFile("{}", "config.json"));
      await waitFor(() => expect(screen.queryByRole("button", { name: "Validate" })).toBeNull());
    });

    describe("with the server validation result", () => {
      const renderWithResult = async (validationResult: { isValid: boolean; errors: string[] }) => {
        fetchSpy.mockResolvedValue({
          ok: true,
          text: () => Promise.resolve(JSON.stringify(mockConfig)),
        } as Response);
        const result = renderEditor(<ConfigEditor validationResult={validationResult} />);
        await screen.findByLabelText("Configuration code");
        return result;
      };

      it("shows a message if the file is valid", async () => {
        await renderWithResult({ isValid: true, errors: [] });
        screen.getByText("The file is valid, it can be applied.");
        expect(screen.queryByRole("button", { name: /errors?$/ })).toBeNull();
      });

      it("shows the errors collapsed, like the JSON errors, and expands them on demand", async () => {
        const { user } = await renderWithResult({
          isValid: false,
          errors: ["/software: oops", "/storage: bad"],
        });
        expect(screen.queryByText("The file is valid, it can be applied.")).toBeNull();
        expect(screen.getByText("/software: oops")).not.toBeVisible();

        await user.click(screen.getByRole("button", { name: "Show 2 errors" }));

        expect(screen.getByText("/software: oops")).toBeVisible();
        expect(screen.getByText("/storage: bad")).toBeVisible();
        screen.getByRole("button", { name: "Hide 2 errors" });
      });

      it("marks the error location in the editor", async () => {
        mockSetModelMarkers.mockClear();
        await renderWithResult({
          isValid: false,
          errors: [
            [
              "Jsonnet evaluation failed:",
              'profile.jsonnet:28:32-34 Expected token then but got (IDENTIFIER, "th")',
              "",
              "    id: if memory < 1000000000 th en 'MicroOS' else 'Tumbleweed',",
            ].join("\n"),
            "/software: no location",
          ],
        });

        await waitFor(() =>
          expect(mockSetModelMarkers).toHaveBeenLastCalledWith(
            mockModel,
            "agama-server-validation",
            [
              {
                severity: mockMonaco.MarkerSeverity.Error,
                message: 'Expected token then but got (IDENTIFIER, "th")',
                startLineNumber: 28,
                startColumn: 32,
                endLineNumber: 28,
                endColumn: 34,
              },
            ],
          ),
        );
      });

      it("moves the cursor to the error location when its link is clicked", async () => {
        const { user } = await renderWithResult({
          isValid: false,
          errors: ["profile.jsonnet:28:32-34 Expected token then"],
        });
        await user.click(screen.getByRole("button", { name: "Show 1 error" }));
        mockEditor.setPosition.mockClear();

        await user.click(screen.getByRole("button", { name: "Line 28:" }));

        expect(mockEditor.setPosition).toHaveBeenCalledWith({ lineNumber: 28, column: 32 });
        screen.getByText("Expected token then");
      });

      it("removes the error markers when the result is cleared", async () => {
        const { rerender } = await renderWithResult({
          isValid: false,
          errors: ["profile.jsonnet:2:3 oops"],
        });
        mockSetModelMarkers.mockClear();

        rerender(<ConfigEditor />);

        expect(mockSetModelMarkers).toHaveBeenLastCalledWith(
          mockModel,
          "agama-server-validation",
          [],
        );
      });

      it("shows nothing without a validation result", async () => {
        fetchSpy.mockResolvedValue({
          ok: true,
          text: () => Promise.resolve(JSON.stringify(mockConfig)),
        } as Response);
        renderEditor(<ConfigEditor />);
        await screen.findByLabelText("Configuration code");
        expect(screen.queryByText("The file is valid, it can be applied.")).toBeNull();
        expect(screen.queryByRole("button", { name: /errors?$/ })).toBeNull();
      });
    });

    it("shows a spinner instead of the validate icon while validating", async () => {
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(mockConfig)),
      } as Response);
      const { user, rerender } = renderEditor(<ConfigEditor onValidate={jest.fn()} />);
      await screen.findByLabelText("Configuration code");
      await user.upload(
        screen.getByTestId("config-file-input"),
        makeFile("{}", "profile.jsonnet", ""),
      );
      await screen.findByRole("button", { name: "Validate" });
      expect(screen.queryByRole("progressbar", { name: "Validating" })).toBeNull();

      rerender(<ConfigEditor onValidate={jest.fn()} isValidating />);

      screen.getByRole("progressbar", { name: "Validating" });
      expect(screen.getByRole("button", { name: "Validate" })).toBeDisabled();
    });

    it("loads a Jsonnet file untouched and reports its type", async () => {
      const onChange = jest.fn();
      const onFileTypeChange = jest.fn();
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(mockConfig)),
      } as Response);
      const { user } = renderEditor(
        <ConfigEditor onChange={onChange} onFileTypeChange={onFileTypeChange} />,
      );
      await screen.findByLabelText("Configuration code");
      const source = "local product = 'Agama';\n{ software: { product } }";

      await user.upload(
        screen.getByTestId("config-file-input"),
        makeFile(source, "profile.jsonnet", ""),
      );

      await waitFor(() =>
        expect(screen.getByLabelText("Configuration code").textContent).toBe(source),
      );
      expect(onChange).toHaveBeenLastCalledWith(source);
      expect(onFileTypeChange).toHaveBeenLastCalledWith("jsonnet");
    });

    it("loads a JSON file after a Jsonnet one and switches the type back", async () => {
      const { user } = await renderLoaded();
      const input = screen.getByTestId("config-file-input");

      await user.upload(input, makeFile("{}", "profile.jsonnet", ""));
      await waitFor(() => expect(screen.getByLabelText("File type")).toHaveTextContent("Jsonnet"));

      await user.upload(input, makeFile('{"a":1}', "config.json"));
      await waitFor(() => expect(screen.getByLabelText("File type")).toHaveTextContent("JSON"));
    });

    it("loads a file with invalid JSON as it is", async () => {
      const { user } = await renderLoaded();
      const file = makeFile("{ not json", "broken.json");

      await user.upload(screen.getByTestId("config-file-input"), file);

      await waitFor(() =>
        expect(screen.getByLabelText("Configuration code").textContent).toBe("{ not json"),
      );
    });

    describe("by dropping it on the editor", () => {
      const drop = (files: File[], types = ["Files"]) =>
        fireEvent.drop(screen.getByTestId("config-editor-drop-zone"), {
          dataTransfer: { types, files },
        });

      it("loads the dropped JSON file into the editor", async () => {
        const onChange = jest.fn();
        await renderLoaded(onChange);

        drop([makeFile('{"software":{"product":"Dropped"}}', "config.json")]);

        const expected = JSON.stringify({ software: { product: "Dropped" } }, null, 2);
        await waitFor(() =>
          expect(screen.getByLabelText("Configuration code").textContent).toBe(expected),
        );
        expect(onChange).toHaveBeenLastCalledWith(expected);
      });

      it("loads a dropped Jsonnet file", async () => {
        await renderLoaded();

        drop([makeFile("{ a: 1 }", "profile.jsonnet", "")]);

        await waitFor(() =>
          expect(screen.getByLabelText("Configuration code").textContent).toBe("{ a: 1 }"),
        );
        expect(screen.getByLabelText("File type")).toHaveTextContent("Jsonnet");
      });

      it("ignores dropped files which are not JSON", async () => {
        const onChange = jest.fn();
        await renderLoaded(onChange);
        onChange.mockClear();

        drop([makeFile("hello", "notes.txt", "text/plain")]);
        await new Promise((resolve) => setTimeout(resolve, 0));

        expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
        expect(onChange).not.toHaveBeenCalled();
      });

      it("ignores dropping something which is not a file", async () => {
        await renderLoaded();

        drop([], ["text/plain"]);
        await new Promise((resolve) => setTimeout(resolve, 0));

        expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
      });

      it("highlights the editor only while a file is dragged over it", async () => {
        await renderLoaded();
        const zone = screen.getByTestId("config-editor-drop-zone");

        fireEvent.dragEnter(zone, { dataTransfer: { types: ["Files"] } });
        expect(zone.querySelector(".agm-config-editor__drop-border")).not.toBeNull();

        fireEvent.dragLeave(zone, { dataTransfer: { types: ["Files"] } });
        expect(zone.querySelector(".agm-config-editor__drop-border")).toBeNull();

        fireEvent.dragEnter(zone, { dataTransfer: { types: ["text/plain"] } });
        expect(zone.querySelector(".agm-config-editor__drop-border")).toBeNull();
      });
    });

    it("keeps the current content when no file is selected", async () => {
      const onChange = jest.fn();
      const { user } = await renderLoaded(onChange);
      onChange.mockClear();
      const input = screen.getByTestId("config-file-input") as HTMLInputElement;

      // the selection was canceled: a change event without any file
      fireEvent.change(input, { target: { files: [] } });
      await user.click(screen.getByRole("button", { name: "Open file" }));

      expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
      expect(onChange).not.toHaveBeenCalled();
    });

    it("keeps the current content when the file cannot be read", async () => {
      jest.spyOn(global.console, "error").mockImplementation(() => {});
      const { user } = await renderLoaded();
      const file = makeFile("{}", "config.json");
      Object.defineProperty(file, "text", {
        value: () => Promise.reject(new Error("denied")),
      });

      await user.upload(screen.getByTestId("config-file-input"), file);

      await waitFor(() => expect(console.error).toHaveBeenCalled());
      expect(screen.getByLabelText("Configuration code").textContent).toBe(original);
      jest.spyOn(global.console, "error").mockRestore();
    });
  });

  describe("when the configuration is changed on the server", () => {
    const newConfig = { software: { product: "Changed" } };
    const newFormatted = JSON.stringify(newConfig, null, 2);

    const mockServerConfig = (config: object) =>
      fetchSpy.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(JSON.stringify(config)),
      } as Response);

    const onOutdatedChange = jest.fn();

    const renderLoaded = async (onChange?: (code: string) => void) => {
      onOutdatedChange.mockClear();
      mockServerConfig(mockConfig);
      const result = renderEditor(
        <ConfigEditor onChange={onChange} onOutdatedChange={onOutdatedChange} />,
      );
      await screen.findByLabelText("Configuration code");
      return result;
    };

    it("keeps the text and reports the outdated content if it was not modified", async () => {
      const onChange = jest.fn();
      await renderLoaded(onChange);

      mockServerConfig(newConfig);
      emitEvent({ type: "ProposalChanged" });

      await waitFor(() => expect(onOutdatedChange).toHaveBeenLastCalledWith(true));
      expect(screen.getByLabelText("Configuration code").textContent).toBe(
        JSON.stringify(mockConfig, null, 2),
      );
      expect(onChange).not.toHaveBeenCalledWith(newFormatted);
    });

    it("shows the newer configuration at once when it is mounted again", async () => {
      const onChange = jest.fn();
      const { user, rerender } = await renderLoaded(onChange);
      await user.click(screen.getByRole("button", { name: "Update code" }));
      mockServerConfig(newConfig);
      emitEvent({ type: "ProposalChanged" });
      await waitFor(() => expect(onOutdatedChange).toHaveBeenLastCalledWith(true));
      const requests = () => fetchSpy.mock.calls.filter(([url]) => url === "/api/config").length;
      const before = requests();

      rerender(
        <ConfigEditor key="reloaded" onChange={onChange} onOutdatedChange={onOutdatedChange} />,
      );

      expect(screen.getByLabelText("Configuration code").textContent).toBe(newFormatted);
      expect(onChange).toHaveBeenLastCalledWith(newFormatted);
      expect(onOutdatedChange).toHaveBeenLastCalledWith(false);
      expect(requests()).toBe(before);
    });

    it("reports whether the text is modified", async () => {
      const onModifiedChange = jest.fn();
      mockServerConfig(mockConfig);
      const { user } = renderEditor(<ConfigEditor onModifiedChange={onModifiedChange} />);
      await screen.findByLabelText("Configuration code");
      expect(onModifiedChange).toHaveBeenLastCalledWith(false);

      await user.click(screen.getByRole("button", { name: "Update code" }));
      expect(onModifiedChange).toHaveBeenLastCalledWith(true);
    });

    it("does nothing if the event did not change the configuration", async () => {
      const { user } = await renderLoaded();
      // modify the content, the notice must not be displayed either
      await user.click(screen.getByRole("button", { name: "Update code" }));

      emitEvent({ type: "ProposalChanged", scope: "l10n" });
      await waitFor(() => expect(fetchSpy.mock.calls.length).toBeGreaterThan(2));

      expect(onOutdatedChange).not.toHaveBeenCalledWith(true);
      expect(screen.getByLabelText("Configuration code").textContent).toBe(
        '{"software":{"product":"Updated"}}',
      );
    });

    it("ignores unrelated events", async () => {
      await renderLoaded();
      const calls = fetchSpy.mock.calls.length;

      mockServerConfig(newConfig);
      emitEvent({ type: "IssuesChanged", scope: "software" });

      // let any pending promise settle
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(fetchSpy.mock.calls.length).toBe(calls);
      expect(screen.getByLabelText("Configuration code").textContent).toBe(
        JSON.stringify(mockConfig, null, 2),
      );
    });

    it("keeps the user changes and reports the outdated content if it was modified", async () => {
      const onChange = jest.fn();
      const { user } = await renderLoaded(onChange);
      await user.click(screen.getByRole("button", { name: "Update code" }));

      mockServerConfig(newConfig);
      emitEvent({ type: "ProposalChanged" });

      await waitFor(() => expect(onOutdatedChange).toHaveBeenLastCalledWith(true));
      expect(screen.getByLabelText("Configuration code").textContent).toBe(
        '{"software":{"product":"Updated"}}',
      );

      expect(onChange).not.toHaveBeenCalledWith(newFormatted);
    });

    it("reports up to date content when the server configuration goes back to the loaded one", async () => {
      const { user } = await renderLoaded();
      await user.click(screen.getByRole("button", { name: "Update code" }));

      mockServerConfig(newConfig);
      emitEvent({ type: "ProposalChanged" });
      await waitFor(() => expect(onOutdatedChange).toHaveBeenLastCalledWith(true));

      mockServerConfig(mockConfig);
      emitEvent({ type: "ProposalChanged" });
      await waitFor(() => expect(onOutdatedChange).toHaveBeenLastCalledWith(false));
    });
  });
});
