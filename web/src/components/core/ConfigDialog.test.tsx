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
import { act, screen, waitFor, within } from "@testing-library/react";
import ConfigDialog from "./ConfigDialog";
import { plainRender } from "~/test-utils";

const mockIsoTimestamp = jest.fn();
jest.mock("~/utils", () => ({
  ...jest.requireActual("~/utils"),
  isoTimestamp: () => mockIsoTimestamp(),
}));

// Monaco editor used in <ConfigEditor> is too heavy to render in tests
const mockMounted = jest.fn();
jest.mock("~/components/core/ConfigEditor", () => {
  // eslint-disable-next-line @typescript-eslint/no-require-imports
  const { useEffect } = require("react");

  return ({
    onChange,
    onValidationChange,
    onOutdatedChange,
    onModifiedChange,
    onFileTypeChange,
    isReadOnly,
    onValidate,
    validationResult,
  }: {
    onChange?: (code: string) => void;
    onValidationChange?: (isValid: boolean) => void;
    onOutdatedChange?: (isOutdated: boolean) => void;
    onModifiedChange?: (isModified: boolean) => void;
    onFileTypeChange?: (type: "json" | "jsonnet") => void;
    isReadOnly?: boolean;
    onValidate?: () => void;
    validationResult?: { isValid: boolean; errors: string[] };
  }) => {
    useEffect(() => {
      mockMounted();
    }, []);

    return (
      <div>
        <div>ConfigEditor Mock</div>
        <div aria-label="Validation result">{JSON.stringify(validationResult ?? null)}</div>
        <div aria-label="Editor state">{isReadOnly ? "read only" : "writable"}</div>
        <button
          onClick={() => {
            onChange?.('{"software":{"product":"Agama"}}');
            onFileTypeChange?.("json");
            onValidationChange?.(true);
          }}
          aria-label="Set Valid Config"
        >
          Set Valid
        </button>
        <button
          onClick={() => {
            onChange?.("{invalid-json}");
            onValidationChange?.(false);
          }}
          aria-label="Set Invalid Config"
        >
          Set Invalid
        </button>
        <button
          onClick={() => {
            onChange?.('{"software":{"unknownProp":123}}');
            onValidationChange?.(false);
          }}
          aria-label="Set Schema Invalid Config"
        >
          Set Schema Invalid
        </button>
        <button
          onClick={() => {
            onChange?.("local product = 'Agama'; { software: { product } }");
            onFileTypeChange?.("jsonnet");
            onValidationChange?.(true);
          }}
          aria-label="Set Jsonnet Config"
        >
          Set Jsonnet
        </button>
        <button onClick={() => onValidate?.()} aria-label="Validate">
          Validate
        </button>
        <button onClick={() => onOutdatedChange?.(true)} aria-label="Set Outdated">
          Set Outdated
        </button>
        <button onClick={() => onModifiedChange?.(true)} aria-label="Set Modified">
          Set Modified
        </button>
        <button onClick={() => onOutdatedChange?.(false)} aria-label="Set Up To Date">
          Set Up To Date
        </button>
      </div>
    );
  };
});

const mockPutConfig = jest.fn();
const mockEvaluateJsonnet = jest.fn();
const mockValidateConfig = jest.fn();
jest.mock("~/api", () => ({
  ...jest.requireActual("~/api"),
  putConfig: (config: unknown) => mockPutConfig(config),
  evaluateJsonnet: (code: string) => mockEvaluateJsonnet(code),
  validateConfig: (config: unknown) => mockValidateConfig(config),
}));

const mockOnClose = jest.fn();
global.fetch = jest.fn();

const renderConfigDialog = () => {
  const { user } = plainRender(<ConfigDialog onClose={mockOnClose} />);
  return { user };
};

describe("ConfigDialog", () => {
  beforeEach(() => {
    mockOnClose.mockReset();
    mockPutConfig.mockReset();
    mockEvaluateJsonnet.mockReset();
    mockValidateConfig.mockReset();
  });

  it("renders the dialog with the correct title", async () => {
    renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    screen.getByRole("dialog", { name: "Configuration editor" });
  });

  it("can be maximized and restored to the previous size", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const dialog = screen.getByRole("dialog", { name: "Configuration editor" });

    expect(within(dialog).getAllByText(/All the installation settings/)).not.toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Maximize" }));
    expect(dialog).toHaveClass("agm-popup--maximized");
    // the help texts are hidden to give more room to the editor
    expect(within(dialog).queryByText(/All the installation settings/)).toBeNull();
    expect(within(dialog).queryByText("Ctrl")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Restore previous size" }));
    expect(dialog).not.toHaveClass("agm-popup--maximized");
    within(dialog).getByText(/All the installation settings/);
  });

  it("shows the keyboard shortcuts of the editor as keys", async () => {
    renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const dialog = screen.getByRole("dialog", { name: "Configuration editor" });

    const keys = Array.from(dialog.querySelectorAll("kbd")).map((k) => k.textContent);
    expect(keys).toEqual(["Ctrl", "Space", "F1"]);
  });

  it("calls onClose when the close button is clicked", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const closeButtons = screen.getAllByRole("button", { name: "Close" });
    await user.click(closeButtons[1]);
    expect(mockOnClose).toHaveBeenCalled();
  });

  it("disables Apply button until config is loaded", async () => {
    renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const applyButton = screen.getByRole("button", { name: "Apply" });
    expect(applyButton).toBeDisabled();
  });

  it("disables Apply button when invalid JSON is entered", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Invalid Config" }));
    const applyButton = screen.getByRole("button", { name: "Apply" });
    expect(applyButton).toBeDisabled();
  });

  it("disables Apply button when schema validation fails", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Schema Invalid Config" }));
    const applyButton = screen.getByRole("button", { name: "Apply" });
    expect(applyButton).toBeDisabled();
  });

  it("shows a hint to fix the errors only while there are validation errors", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    expect(screen.queryByText("Fix the reported errors before applying.")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Set Schema Invalid Config" }));
    screen.getByText("Fix the reported errors before applying.");

    await user.click(screen.getByRole("button", { name: "Set Valid Config" }));
    expect(screen.queryByText("Fix the reported errors before applying.")).toBeNull();
  });

  it("shows the warnings next to the buttons in the dialog footer", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const footer = screen.getByRole("button", { name: "Apply" }).parentElement as HTMLElement;
    expect(within(footer).queryByText(/changed outside of this editor/)).toBeNull();

    await user.click(screen.getByRole("button", { name: "Set Schema Invalid Config" }));
    expect(within(footer).getByText("Fix the reported errors before applying.")).toBeVisible();

    await user.click(screen.getByRole("button", { name: "Set Outdated" }));
    expect(within(footer).getByText(/changed outside of this editor/)).toBeVisible();

    mockMounted.mockClear();
    await user.click(within(footer).getByRole("button", { name: "Reload it" }));
    // mounted again, so it loads the configuration from the server
    expect(mockMounted).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Set Up To Date" }));
    expect(within(footer).queryByText(/changed outside of this editor/)).toBeNull();
  });

  it("mentions discarding changes in the notice only if there are any", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Outdated" }));
    screen.getByText(/to see the changes/);
    expect(screen.queryByText(/to discard your changes/)).toBeNull();

    await user.click(screen.getByRole("button", { name: "Set Modified" }));
    screen.getByText(/to discard your changes/);
    expect(screen.queryByText(/to see the changes/)).toBeNull();
  });

  it("evaluates a Jsonnet config on the server before applying it", async () => {
    const evaluated = { software: { product: "Agama" } };
    mockEvaluateJsonnet.mockResolvedValue(evaluated);
    mockPutConfig.mockResolvedValue({});
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));

    expect(mockEvaluateJsonnet).toHaveBeenCalledWith(
      "local product = 'Agama'; { software: { product } }",
    );
    expect(mockPutConfig).toHaveBeenCalledWith(evaluated);
    expect(mockOnClose).toHaveBeenCalled();
  });

  it("does not apply the config if the Jsonnet evaluation fails", async () => {
    mockEvaluateJsonnet.mockRejectedValue({ response: { data: "RUNTIME ERROR: oops" } });
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));

    await screen.findByText("Failed to apply configuration");
    expect(mockPutConfig).not.toHaveBeenCalled();
    expect(mockOnClose).not.toHaveBeenCalled();
  });

  it("makes the editor read only while applying and writable again if it fails", async () => {
    let rejectPut: (reason: unknown) => void = () => {};
    mockPutConfig.mockReturnValue(
      new Promise((_resolve, reject) => {
        rejectPut = reject;
      }),
    );
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    await user.click(screen.getByRole("button", { name: "Set Valid Config" }));
    expect(screen.getByLabelText("Editor state")).toHaveTextContent("writable");

    await user.click(screen.getByRole("button", { name: "Apply" }));
    expect(screen.getByLabelText("Editor state")).toHaveTextContent("read only");

    await act(async () => rejectPut({ response: { data: "failed" } }));
    await screen.findByText("Failed to apply configuration");
    expect(screen.getByLabelText("Editor state")).toHaveTextContent("writable");
  });

  describe("when validating a Jsonnet file", () => {
    const evaluated = { software: { product: "Agama" } };
    const result = () => screen.getByLabelText("Validation result").textContent;

    const validate = async () => {
      const { user } = renderConfigDialog();
      await screen.findByText("ConfigEditor Mock");
      await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));
      await user.click(screen.getByRole("button", { name: "Validate" }));
      return { user };
    };

    it("evaluates and validates it on the server without applying it", async () => {
      mockEvaluateJsonnet.mockResolvedValue(evaluated);
      mockValidateConfig.mockResolvedValue(undefined);

      await validate();

      await waitFor(() => expect(result()).toBe('{"isValid":true,"errors":[]}'));
      expect(mockEvaluateJsonnet).toHaveBeenCalledWith(
        "local product = 'Agama'; { software: { product } }",
      );
      expect(mockValidateConfig).toHaveBeenCalledWith(evaluated);
      expect(mockPutConfig).not.toHaveBeenCalled();
    });

    it("passes the validation errors reported by the server to the editor", async () => {
      mockEvaluateJsonnet.mockResolvedValue(evaluated);
      mockValidateConfig.mockRejectedValue({
        response: { data: { title: "Invalid profile", errors: ["/software: oops", "/x: bad"] } },
      });

      await validate();

      await waitFor(() =>
        expect(result()).toBe('{"isValid":false,"errors":["/software: oops","/x: bad"]}'),
      );
      // the errors are displayed below the editor, not in the dialog alert
      expect(screen.queryByText("Invalid profile")).toBeNull();
    });

    it("warns about the errors and disables Apply until the content is changed", async () => {
      mockEvaluateJsonnet.mockResolvedValue(evaluated);
      mockValidateConfig.mockRejectedValue({ response: { data: { errors: ["/x: bad"] } } });
      const { user } = await validate();

      await screen.findByText("Fix the reported errors before applying.");
      expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();

      await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));

      expect(screen.queryByText("Fix the reported errors before applying.")).toBeNull();
      expect(screen.getByRole("button", { name: "Apply" })).toBeEnabled();
    });

    it("does not warn when the file is valid", async () => {
      mockEvaluateJsonnet.mockResolvedValue(evaluated);
      mockValidateConfig.mockResolvedValue(undefined);
      await validate();

      await waitFor(() => expect(result()).not.toBe("null"));
      expect(screen.queryByText("Fix the reported errors before applying.")).toBeNull();
      expect(screen.getByRole("button", { name: "Apply" })).toBeEnabled();
    });

    it("passes the evaluation error as a single error", async () => {
      mockEvaluateJsonnet.mockRejectedValue({ response: { data: "RUNTIME ERROR: oops" } });

      await validate();

      await waitFor(() =>
        expect(result()).toBe('{"isValid":false,"errors":["RUNTIME ERROR: oops"]}'),
      );
      expect(mockValidateConfig).not.toHaveBeenCalled();
    });

    it("forgets the validation result when the content is modified", async () => {
      mockEvaluateJsonnet.mockResolvedValue(evaluated);
      mockValidateConfig.mockResolvedValue(undefined);
      const { user } = await validate();
      await waitFor(() => expect(result()).not.toBe("null"));

      await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));

      expect(result()).toBe("null");
    });
  });

  it("shows the note about applying Jsonnet files only for Jsonnet content", async () => {
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");
    const note = /After applying Jsonnet files/;
    expect(screen.queryByText(note)).toBeNull();

    await user.click(screen.getByRole("button", { name: "Set Jsonnet Config" }));
    screen.getByText(note);

    await user.click(screen.getByRole("button", { name: "Set Valid Config" }));
    expect(screen.queryByText(note)).toBeNull();
  });

  it("applies valid config and closes dialog when Apply is clicked", async () => {
    mockPutConfig.mockResolvedValue({});
    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Valid Config" }));

    const applyButton = screen.getByRole("button", { name: "Apply" });
    expect(applyButton).toBeEnabled();

    await user.click(applyButton);
    expect(mockPutConfig).toHaveBeenCalledWith({ software: { product: "Agama" } });
    expect(mockOnClose).toHaveBeenCalled();
  });

  it("shows an error alert with expandable details when putConfig fails", async () => {
    mockPutConfig.mockRejectedValue({
      response: {
        data: {
          title: "Schema Validation Failed",
          detail: "Configuration does not match schema",
          errors: ["/software/product: is required"],
        },
      },
    });

    const { user } = renderConfigDialog();
    await screen.findByText("ConfigEditor Mock");

    await user.click(screen.getByRole("button", { name: "Set Valid Config" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));

    expect(mockPutConfig).toHaveBeenCalled();
    expect(mockOnClose).not.toHaveBeenCalled();
    expect(screen.getByText("Schema Validation Failed")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Show details" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Show details" }));
    expect(
      screen.getByText(
        /Configuration does not match schema[\s\S]*\/software\/product: is required/,
      ),
    ).toBeInTheDocument();
  });
});
