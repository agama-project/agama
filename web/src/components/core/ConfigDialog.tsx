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

import React, { Suspense, useMemo, useState } from "react";
import {
  Alert,
  Bullseye,
  Button,
  CodeBlock,
  ExpandableSection,
  Flex,
  Spinner,
} from "@patternfly/react-core";
import Popup from "~/components/core/Popup";
import Interpolate from "~/components/core/Interpolate";
import Text from "~/components/core/Text";
import SmallWarning from "~/components/core/SmallWarning";
import { keyNames, withKeys } from "~/components/core/keys";
import { _ } from "~/i18n";
import { evaluateJsonnet, putConfig, validateConfig } from "~/api";
import type { AxiosError } from "axios";
import type { ConfigFileType, ValidationResult } from "~/components/core/ConfigEditor";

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
  const [isModified, setIsModified] = useState(false);
  const [isValidating, setIsValidating] = useState(false);
  // result of validating the Jsonnet file on the server
  const [validationResult, setValidationResult] = useState<ValidationResult | undefined>();
  const [fileType, setFileType] = useState<ConfigFileType>("json");
  // a new key mounts the editor again, which loads the configuration from the server
  const [editorKey, setEditorKey] = useState(0);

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
      isMaximized={isMaximized}
      onToggleMaximize={() => setIsMaximized((value) => !value)}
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
                      sentence={
                        isModified
                          ? _(
                              "The configuration was changed outside of this editor. [Reload it] to discard your changes.",
                            )
                          : // TRANSLATORS: the text in square brackets [] is a link
                            _(
                              "The configuration was changed outside of this editor. [Reload it] to see the changes.",
                            )
                      }
                    >
                      {(text) => (
                        <Button
                          variant="link"
                          isInline
                          isDisabled={isApplying}
                          onClick={() => setEditorKey((key) => key + 1)}
                        >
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
        {/* hide the description and help text when maximized to have more space for the editor itself */}
        {!isMaximized && (
          <>
            <Text component="small" textStyle="fontSizeXs">
              {_(
                "All the installation settings in one place, in the profile format used for unattended installations. Includes options the other screens do not offer, without their guidance. Applying replaces the current settings.",
              )}
            </Text>
            <Text component="small" textStyle="fontSizeXs">
              {withKeys(
                // TRANSLATORS: hint about the keyboard shortcuts of the editor. %1$s
                // and %2$s are the Ctrl and Space keys, pressed together, to
                // complete the text. %3$s is the F1 key, listing the other
                // commands. All of them are shown as keys.
                _("Use %1$s+%2$s to trigger code completion. Press %3$s to see more commands."),
                [ctrl, space, "F1"],
              )}
            </Text>
            {fileType === "jsonnet" && (
              <Text component="small" textStyle="fontSizeXs">
                {_(
                  "After applying Jsonnet files you will see the converted JSON here. If you want to keep the original Jsonnet format download the content before applying.",
                )}
              </Text>
            )}
          </>
        )}
        {error && (
          <Alert variant="danger" isInline title={error.title}>
            {error.details && (
              <ExpandableSection
                toggleTextExpanded={_("Hide details")}
                toggleTextCollapsed={_("Show details")}
              >
                <CodeBlock>
                  <pre style={{ whiteSpace: "pre-wrap", maxHeight: "150px", overflowY: "auto" }}>
                    {error.details}
                  </pre>
                </CodeBlock>
              </ExpandableSection>
            )}
          </Alert>
        )}
        <Suspense fallback={fallback}>
          <ConfigEditor
            key={editorKey}
            onOutdatedChange={setIsOutdated}
            onModifiedChange={setIsModified}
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
      </Flex>
    </Popup>
  );
}
