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

import React, { Suspense, useMemo, useRef, useState } from "react";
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
import { evaluateJsonnet, putConfig } from "~/api";
import type { AxiosError } from "axios";
import type { ConfigEditorHandle, ConfigFileType } from "~/components/core/ConfigEditor";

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
  const [fileType, setFileType] = useState<ConfigFileType>("json");
  const editorRef = useRef<ConfigEditorHandle>(null);

  const { ctrl, shift, space } = keyNames();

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
    if (error) {
      setError(null);
    }
  };

  const handleApply = async () => {
    if (configCode === undefined) return;
    setError(null);
    try {
      setIsApplying(true);
      const parsed =
        fileType === "jsonnet" ? await evaluateJsonnet(configCode) : JSON.parse(configCode);
      await putConfig(parsed);
      onClose();
    } catch (e: unknown) {
      setIsApplying(false);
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

      const title = (typeof data === "object" && data?.title) || _("Failed to apply configuration");

      setError({
        title,
        details,
      });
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
            isDisabled={!isJsonValid || !isSchemaValid || isApplying}
          >
            {_("Apply")}
          </Popup.PrimaryAction>
          <Popup.SecondaryAction onClick={onClose}>{_("Close")}</Popup.SecondaryAction>
          {(!isSchemaValid || isOutdated) && (
            <Flex direction={{ default: "column" }} gap={{ default: "gapXs" }}>
              {!isSchemaValid && (
                <SmallWarning text={_("Fix the reported errors before applying.")} />
              )}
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
                // complete the text. %3$s, %4$s and %5$s are the Ctrl, Shift and I
                // keys, pressed together, to format the text. %6$s is the F1 key,
                // listing the other commands. All of them are shown as keys.
                _(
                  "Use %1$s+%2$s to trigger code completion and %3$s+%4$s+%5$s to reformat the document. Press %6$s to see more commands.",
                ),
                [ctrl, space, ctrl, shift, "I", "F1"],
              )}
            </Text>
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
            ref={editorRef}
            onOutdatedChange={setIsOutdated}
            onFileTypeChange={setFileType}
            isReadOnly={isApplying}
            onChange={handleConfigChange}
            onValidationChange={setIsSchemaValid}
            height={isMaximized ? "100%" : undefined}
          />
        </Suspense>
      </Flex>
    </Popup>
  );
}
