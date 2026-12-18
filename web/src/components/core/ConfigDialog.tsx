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

import React, { Suspense, useEffect, useMemo, useRef, useState } from "react";
import {
  Alert,
  Bullseye,
  Button,
  CodeBlock,
  ExpandableSection,
  Flex,
  Spinner,
  Stack,
} from "@patternfly/react-core";
import Popup from "~/components/core/Popup";
import Interpolate from "~/components/core/Interpolate";
import Text from "~/components/core/Text";
import SmallWarning from "~/components/core/SmallWarning";
import { keyNames, withKeys } from "~/components/core/keys";
import { _ } from "~/i18n";
import { evaluateJsonnet, putConfig, validateConfig } from "~/api";
import type { AxiosError } from "axios";
import type {
  ConfigEditorHandle,
  ConfigFileType,
  ValidationResult,
} from "~/components/core/ConfigEditor";

/**
 * Makes everything in the dialog but the given element inert, so the keyboard
 * and screen readers cannot reach what the element covers. Returns a function
 * undoing it.
 *
 * The dialog header and footer are not rendered here, so the `inert`
 * attribute cannot be set on them in JSX.
 */
const inertOthers = (element: HTMLElement): (() => void) => {
  const dialog = element.closest<HTMLElement>(".pf-v6-c-modal-box");
  if (!dialog) return () => {};

  const changed: HTMLElement[] = [];
  let current: HTMLElement = element;
  while (current !== dialog && current.parentElement) {
    for (const sibling of Array.from(current.parentElement.children)) {
      if (sibling !== current && sibling instanceof HTMLElement && !sibling.inert) {
        sibling.inert = true;
        changed.push(sibling);
      }
    }
    current = current.parentElement;
  }

  return () => changed.forEach((e) => (e.inert = false));
};

type ConfigDialogProps = {
  onClose: () => void;
};

type ApiErrorResponse = {
  title?: string;
  detail?: string;
  errors?: string[];
  [key: string]: unknown;
};

type ErrorState = {
  title: string;
  details?: string;
};

// load the component and its dependencies dynamically when needed, do not
// include it in the default index.js file, the Monaco editor is huge
const ConfigEditor = React.lazy(
  () =>
    import(
      /* webpackChunkName: "config-editor" */
      "~/components/core/ConfigEditor"
    ),
);

/**
 * Dialog showing the current installation configuration in JSON format, with
 * options to copy, download, and edit the content.
 */
export default function ConfigDialog({ onClose }: ConfigDialogProps) {
  const [configCode, setConfigCode] = useState<string | undefined>(undefined);
  const [error, setError] = useState<ErrorState | null>(null);
  const [isApplying, setIsApplying] = useState(false);
  const [isSchemaValid, setIsSchemaValid] = useState(true);
  const [isMaximized, setIsMaximized] = useState(false);
  const [isOutdated, setIsOutdated] = useState(false);
  const [isValidating, setIsValidating] = useState(false);
  // result of validating the Jsonnet file on the server
  const [validationResult, setValidationResult] = useState<ValidationResult | undefined>();
  const [fileType, setFileType] = useState<ConfigFileType>("json");
  const editorRef = useRef<ConfigEditorHandle>(null);

  const { ctrl, space } = keyNames();

  const fallback = (
    <Bullseye>
      <Spinner />
    </Bullseye>
  );

  const isJsonValid = useMemo(() => {
    if (configCode === undefined || configCode.trim() === "") return false;
    // Jsonnet is evaluated on the server, there is nothing to check here
    if (fileType === "jsonnet") return true;
    try {
      JSON.parse(configCode);
      return true;
    } catch {
      return false;
    }
  }, [configCode, fileType]);

  const handleConfigChange = (newCode: string) => {
    setConfigCode(newCode);
    setValidationResult(undefined);
    if (error) {
      setError(null);
    }
  };

  // Converts the failed HTTP request to the details displayed to the user
  const toErrorState = (e: unknown, defaultTitle: string): ErrorState => {
    const axiosError = e as AxiosError<ApiErrorResponse>;
    const data = axiosError?.response?.data;
    let details: string | undefined;

    if (data) {
      if (typeof data === "string") {
        details = data;
      } else if (typeof data === "object") {
        if (Array.isArray(data.errors) && data.errors.length > 0) {
          details = data.errors.join("\n");
          if (data.detail) {
            details = `${data.detail}\n\n${details}`;
          }
        } else if (data.detail) {
          details = data.detail;
        } else {
          details = JSON.stringify(data, null, 2);
        }
      }
    } else if (axiosError?.message) {
      details = axiosError.message;
    }

    const title = (typeof data === "object" && data?.title) || defaultTitle;

    return { title, details };
  };

  // The list of errors from a failed HTTP request: the individual errors if the
  // server reports them, otherwise the whole message
  const toErrorMessages = (e: unknown): string[] => {
    const data = (e as AxiosError<ApiErrorResponse>)?.response?.data;
    if (typeof data === "object" && Array.isArray(data?.errors) && data.errors.length > 0) {
      return data.errors;
    }
    const { title, details } = toErrorState(e, _("The file is not valid"));
    return [details || title];
  };

  // the server rejected the Jsonnet file, it must be fixed (which clears the result)
  const hasValidationErrors = validationResult !== undefined && !validationResult.isValid;
  const hasErrors = !isSchemaValid || hasValidationErrors;

  // While maximized, the editor covers the rest of the dialog, which must not
  // be reachable then
  const editorAreaRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!isMaximized || !editorAreaRef.current) return;
    return inertOthers(editorAreaRef.current);
  }, [isMaximized]);

  const handleApply = async () => {
    if (configCode === undefined) return;
    setError(null);
    setValidationResult(undefined);
    try {
      setIsApplying(true);
      const parsed =
        fileType === "jsonnet" ? await evaluateJsonnet(configCode) : JSON.parse(configCode);
      await putConfig(parsed);
      onClose();
    } catch (e: unknown) {
      setIsApplying(false);
      setError(toErrorState(e, _("Failed to apply configuration")));
    }
  };

  // Validates the Jsonnet file on the server: it is evaluated and the result
  // is checked against the configuration schema
  const handleValidate = async () => {
    if (configCode === undefined) return;
    setError(null);
    setValidationResult(undefined);
    setIsValidating(true);
    try {
      await validateConfig(await evaluateJsonnet(configCode));
      setValidationResult({ isValid: true, errors: [] });
    } catch (e: unknown) {
      setValidationResult({ isValid: false, errors: toErrorMessages(e) });
    } finally {
      setIsValidating(false);
    }
  };

  return (
    <Popup
      isOpen
      // TRANSLATORS: dialog title
      title={_("Configuration editor")}
      onClose={onClose}
      variant="medium"
      // Escape restores a maximized editor instead of closing the dialog and
      // dropping the edits
      onEscapePress={isMaximized ? () => setIsMaximized(false) : undefined}
      actions={
        <>
          <Popup.PrimaryAction
            onClick={handleApply}
            isLoading={isApplying}
            isDisabled={!isJsonValid || hasErrors || isApplying || isValidating}
          >
            {_("Apply")}
          </Popup.PrimaryAction>
          <Popup.SecondaryAction onClick={onClose}>{_("Close")}</Popup.SecondaryAction>
          {(hasErrors || isOutdated) && (
            <Flex direction={{ default: "column" }} gap={{ default: "gapXs" }}>
              {hasErrors && <SmallWarning text={_("Fix the reported errors before applying.")} />}
              {isOutdated && (
                <SmallWarning
                  text={
                    <Interpolate
                      sentence={_(
                        "The configuration was changed outside of this editor. [Reload it] to discard your changes.",
                      )}
                    >
                      {(text) => (
                        <Button variant="link" isInline onClick={() => editorRef.current?.reload()}>
                          {text}
                        </Button>
                      )}
                    </Interpolate>
                  }
                />
              )}
            </Flex>
          )}
        </>
      }
    >
      <Flex direction={{ default: "column" }} gap={{ default: "gapSm" }}>
        <Text component="small" textStyle="fontSizeXs">
          {_(
            "All the installation settings in one place, in the profile format used for unattended installations. Includes options the other screens do not offer, without their guidance. Applying replaces the current settings.",
          )}
        </Text>
        {fileType === "jsonnet" && (
          <Text component="small" textStyle="fontSizeXs">
            {_(
              "After applying Jsonnet files you will see the converted JSON here. If you want to keep the original Jsonnet format download the content before applying.",
            )}
          </Text>
        )}
        <div
          ref={editorAreaRef}
          className={isMaximized ? "agm-config-editor-area--maximized" : undefined}
        >
          <Stack hasGutter>
            {error && (
              <Alert variant="danger" isInline title={error.title}>
                {error.details && (
                  <ExpandableSection
                    toggleTextExpanded={_("Hide details")}
                    toggleTextCollapsed={_("Show details")}
                  >
                    <CodeBlock>
                      <pre
                        style={{ whiteSpace: "pre-wrap", maxHeight: "150px", overflowY: "auto" }}
                      >
                        {error.details}
                      </pre>
                    </CodeBlock>
                  </ExpandableSection>
                )}
              </Alert>
            )}
            <Suspense fallback={fallback}>
              <ConfigEditor
                footer={
                  <>
                    {isMaximized && (
                      <Text component="small" textStyle="fontSizeXs">
                        {withKeys(
                          // TRANSLATORS: shown under the editor while it fills the whole
                          // window. %1$s is the Esc key, shown as a key.
                          _("Configuration editor. Press %1$s to restore its usual size."),
                          ["Esc"],
                        )}
                      </Text>
                    )}
                    <Text component="small" textStyle="fontSizeXs">
                      {withKeys(
                        // TRANSLATORS: hint about the keyboard shortcuts of the editor. %1$s
                        // and %2$s are the Ctrl and Space keys, pressed together, to
                        // complete the text. %3$s is the F1 key, listing the other
                        // commands. All of them are shown as keys.
                        _(
                          "Use %1$s+%2$s to trigger code completion. Press %3$s to see more commands.",
                        ),
                        [ctrl, space, "F1"],
                      )}
                    </Text>
                  </>
                }
                isMaximized={isMaximized}
                onToggleMaximize={() => setIsMaximized((value) => !value)}
                ref={editorRef}
                onOutdatedChange={setIsOutdated}
                onFileTypeChange={setFileType}
                isReadOnly={isApplying}
                onValidate={handleValidate}
                isValidating={isValidating}
                validationResult={validationResult}
                onChange={handleConfigChange}
                onValidationChange={setIsSchemaValid}
                height={isMaximized ? "100%" : undefined}
              />
            </Suspense>
            {/* the dialog actions are covered while maximized, so they are repeated here */}
            {isMaximized && (
              <Flex
                direction={{ default: "column" }}
                alignItems={{ default: "alignItemsFlexStart" }}
                gap={{ default: "gapXs" }}
              >
                {hasErrors && <SmallWarning text={_("Fix the reported errors before applying.")} />}
                <Flex gap={{ default: "gapMd" }}>
                  <Button
                    variant="primary"
                    onClick={handleApply}
                    isLoading={isApplying}
                    isDisabled={!isJsonValid || hasErrors || isApplying || isValidating}
                  >
                    {_("Apply")}
                  </Button>
                  <Button variant="secondary" onClick={onClose}>
                    {_("Close")}
                  </Button>
                </Flex>
              </Flex>
            )}
          </Stack>
        </div>
      </Flex>
    </Popup>
  );
}
