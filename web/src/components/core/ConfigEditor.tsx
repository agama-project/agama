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

import React, { forwardRef, useEffect, useImperativeHandle, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  Button,
  ExpandableSection,
  Flex,
  Icon,
  Spinner,
  List,
  ListItem,
} from "@patternfly/react-core";
import { CodeEditor, CodeEditorControl, Language } from "@patternfly/react-code-editor";
import CheckCircleIcon from "@patternfly/react-icons/dist/esm/icons/rh-ui-check-circle-icon";
import AlignTextLeftIcon from "@patternfly/react-icons/dist/esm/icons/rh-ui-align-text-left-icon";
import FolderOpenIcon from "@patternfly/react-icons/dist/esm/icons/rh-ui-folder-open-icon";
import * as monaco from "monaco-editor";
import { loader } from "@monaco-editor/react";
import { useInstallerClient } from "~/hooks/use-installer-client";
import { JSONNET_LANGUAGE_ID, registerJsonnet } from "~/components/core/jsonnet-language";
import { parseJsonnetError, JsonnetErrorLocation } from "~/components/core/jsonnet-errors";
import { useAppearance } from "~/context/appearance";
import { ROOT } from "~/routes/paths";
import { keyNames, withKeys } from "~/components/core/keys";
import AgamaIcon from "~/components/layout/Icon";
import Text from "~/components/core/Text";
import { isoTimestamp } from "~/utils";
import { sprintf } from "sprintf-js";
import { _, n_ } from "~/i18n";

type MonacoWithJson = typeof monaco & {
  languages?: {
    json?: {
      jsonDefaults?: {
        setDiagnosticsOptions: (options: object) => void;
      };
    };
  };
};

const setMonacoSchema = (monacoInstance: unknown, schemaObj: object, modelUri?: string) => {
  const m = monacoInstance as MonacoWithJson;
  if (!m?.languages?.json?.jsonDefaults?.setDiagnosticsOptions) {
    return;
  }
  const fileMatch = ["*"];
  if (modelUri) {
    fileMatch.push(modelUri);
  }
  m.languages.json.jsonDefaults.setDiagnosticsOptions({
    validate: true,
    allowComments: false,
    enableSchemaRequest: true,
    schemaValidation: "error",
    schemas: [
      {
        uri: ROOT.configSchema,
        fileMatch,
        schema: schemaObj,
      },
    ],
  });
};
type Problem = {
  line: number;
  column: number;
  message: string;
};

/** Type of the content in the editor, it depends on the last loaded file. */
export type ConfigFileType = "json" | "jsonnet";

const FILE_TYPE_LABELS: Record<ConfigFileType, string> = {
  json: "JSON",
  jsonnet: "Jsonnet",
};

/** Owner of the editor markers created from the server validation errors. */
const SERVER_MARKER_OWNER = "agama-server-validation";

// Monaco has no Jsonnet support, add the syntax highlighting
registerJsonnet(monaco);

const isJsonnetFile = (file: File) => file.name.toLowerCase().endsWith(".jsonnet");
const isJsonFile = (file: File) =>
  file.type === "application/json" || file.name.toLowerCase().endsWith(".json");

/** Result of validating a Jsonnet file on the server. */
export type ValidationResult = {
  isValid: boolean;
  errors: string[];
};

export type ConfigEditorProps = {
  onChange?: (code: string) => void;
  onValidationChange?: (isValid: boolean) => void;
  /** Height of the editor, use "100%" to fill the available room */
  height?: string;
  /**
   * Called with `true` when the configuration was changed on the server while
   * the user has unsaved changes in the editor (so it was not reloaded), and
   * with `false` when that is no longer the case.
   */
  onOutdatedChange?: (isOutdated: boolean) => void;
  /**
   * Called with the type of the content when it changes. The content is JSON
   * unless a Jsonnet file was opened, which needs to be evaluated on the server
   * before using it.
   */
  onFileTypeChange?: (type: ConfigFileType) => void;
  /** Whether the content cannot be modified, e.g. while it is being applied */
  isReadOnly?: boolean;
  /**
   * Called when the user asks for validating a Jsonnet file on the server. The
   * validation button is displayed in the editor header only for Jsonnet files
   * and only if this callback is given.
   */
  onValidate?: () => void;
  /** Whether the validation is running, the validation button is disabled */
  isValidating?: boolean;
  /**
   * Result of the server validation of a Jsonnet file, it is displayed below
   * the editor. The errors are shown in the same way as the JSON errors.
   */
  validationResult?: ValidationResult;
  /** Content shown under the editor, as part of it, like hints about its keys */
  footer?: React.ReactNode;
  /** Whether the editor fills the whole window, see `onToggleMaximize` */
  isMaximized?: boolean;
  /**
   * Called by the toolbar button that maximizes the editor or restores it.
   * The button is shown only if this callback is given.
   */
  onToggleMaximize?: () => void;
};

/** Actions the editor offers to its parent component. */
export type ConfigEditorHandle = {
  /** Replaces the editor content with the newer configuration from the server. */
  reload: () => void;
};

/**
 * Collapsed list of errors, it only shows how many errors there are until it
 * is expanded.
 */
const ErrorList = ({ count, children }: React.PropsWithChildren<{ count: number }>) => {
  const [isExpanded, setIsExpanded] = useState(false);
  const toggleText = sprintf(
    isExpanded
      ? n_("Hide %d error", "Hide %d errors", count)
      : n_("Show %d error", "Show %d errors", count),
    count,
  );

  return (
    <ExpandableSection
      isExpanded={isExpanded}
      onToggle={(_event, expanded) => setIsExpanded(expanded)}
      toggleText={toggleText}
      isIndented
      className="agm-config-editor__errors"
    >
      <List isPlain>{children}</List>
    </ExpandableSection>
  );
};

/**
 * Reads the current configuration from the server, pretty printed.
 */
const fetchConfig = async (): Promise<string> => {
  const response = await fetch(ROOT.config);
  const text = await response.text();
  return JSON.stringify(JSON.parse(text), null, 2);
};

// Events which mean that the configuration might have been changed by someone
// else. Most of the services report a changed configuration (applied by the
// "config" API, the command line, etc.) with the proposal event.
const CONFIG_EVENTS = ["ConfigChanged", "ProposalChanged"];

/** Id of the text describing the editor focus stop; see {@link EditorStopHint}. */
const STOP_HINT_ID = "agm-config-editor-stop-hint";

/**
 * What the editor focus stop offers, shown over the editor while the stop has
 * the keyboard focus.
 *
 * Tab lands on the stop, not in the editor, where Tab inserts indentation
 * instead of moving on. The hint says how to get in and back out, and doubles
 * as the stop's accessible description, so it is read on arrival too.
 */
const EditorStopHint = () => {
  const { shift, space, tab } = keyNames();
  // TRANSLATORS: shown over the configuration editor when it is reached with the
  // keyboard. %1$s is the Down arrow key and %2$s the Space key, either of
  // which starts editing, and %3$s is the Tab key, which moves on to whatever
  // comes after the editor. All three are shown as keys.
  const enterHint = _("Press %1$s or %2$s to edit, or %3$s to move on.");
  // TRANSLATORS: shown right below the sentence above, as the way back out of
  // the editor once inside. %1$s and %2$s are the Shift and Tab keys, pressed
  // together, and are shown as keys.
  const leaveHint = _("Then %1$s+%2$s to move out.");

  return (
    <div id={STOP_HINT_ID} className="agm-config-editor__stop-hint">
      <p>{withKeys(enterHint, ["\u2193", space, tab])}</p>
      <p className="agm-config-editor__stop-hint-leave">{withKeys(leaveHint, [shift, tab])}</p>
    </div>
  );
};

/**
 * Component showing the installation configuration in JSON format, with
 * options to copy, download, and edit the content with schema validation.
 */
export default forwardRef<ConfigEditorHandle, ConfigEditorProps>(function Editor(
  {
    onChange,
    onValidationChange,
    height = "360px",
    onOutdatedChange,
    onFileTypeChange,
    isReadOnly = false,
    onValidate,
    footer,
    isMaximized = false,
    onToggleMaximize,
    isValidating = false,
    validationResult,
  },
  ref,
) {
  const { isDark } = useAppearance();
  const [config, setConfig] = useState<string | undefined>(undefined);
  const [schema, setSchema] = useState<object | null>(null);
  const [problems, setProblems] = useState<Problem[]>([]);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const dragDepthRef = useRef(0);
  const [isDragOver, setIsDragOver] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  // The focus stop in front of the editor, rendered by PatternFly
  const [stopNode, setStopNode] = useState<HTMLElement | null>(null);
  const client = useInstallerClient();
  // the configuration loaded from the server the last time, the editor content
  // is "modified" when it differs from it
  const loadedConfigRef = useRef<string | undefined>(undefined);
  // newer configuration from the server which was not loaded because the user
  // has modified the editor content
  const [fileType, setFileType] = useState<ConfigFileType>("json");
  const [pendingConfig, setPendingConfig] = useState<string | undefined>(undefined);
  const configRef = useRef<string | undefined>(undefined);
  configRef.current = config;
  const [monacoInstance, setMonacoInstance] = useState<unknown>(null);
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const editorModelUriRef = useRef<string | undefined>(undefined);
  // CodeEditor appends the extension based on the language, so it must be omitted here.
  const [downloadFileName, setDownloadFileName] = useState("agama-config");

  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  const onValidationChangeRef = useRef(onValidationChange);
  onValidationChangeRef.current = onValidationChange;

  // avoid downloading the monaco editor parts from the CDN, load the locally bundled files
  loader.config({ monaco });

  useEffect(() => {
    const loadConfigAndSchema = async () => {
      try {
        const formatted = await fetchConfig();
        loadedConfigRef.current = formatted;
        setConfig(formatted);
        onChangeRef.current?.(formatted);
        setDownloadFileName(`agama-config-${isoTimestamp()}`);
      } catch (error) {
        console.error("Failed to load config:", error);
        loadedConfigRef.current = "";
        setConfig("");
        onChangeRef.current?.("");
      }

      try {
        const schemaResponse = await fetch(ROOT.configSchema);
        if (schemaResponse?.ok) {
          const schemaJson =
            typeof schemaResponse.json === "function"
              ? await schemaResponse.json()
              : typeof schemaResponse.text === "function"
                ? JSON.parse(await schemaResponse.text())
                : null;
          if (schemaJson) {
            setSchema(schemaJson);
            setMonacoSchema(monaco, schemaJson);
          }
        }
      } catch (error) {
        console.error("Failed to load schema:", error);
      }
    };

    loadConfigAndSchema();
  }, []);

  // Watch the server events and keep the editor up to date with the configuration
  useEffect(() => {
    if (!client) return;

    return client.onEvent(async (event) => {
      if (!CONFIG_EVENTS.includes(event?.type)) return;
      // the initial configuration has not been loaded yet
      if (loadedConfigRef.current === undefined) return;

      let latest: string;
      try {
        latest = await fetchConfig();
      } catch (error) {
        console.error("Failed to reload config:", error);
        return;
      }

      // the event did not change the configuration (e.g. a proposal change)
      if (latest === loadedConfigRef.current) {
        setPendingConfig(undefined);
        return;
      }

      if (configRef.current === loadedConfigRef.current) {
        // not modified by the user, reload it automatically
        loadedConfigRef.current = latest;
        setPendingConfig(undefined);
        setFileType("json");
        setConfig(latest);
        onChangeRef.current?.(latest);
      } else {
        // the user has changes, do not overwrite them without asking
        setPendingConfig(latest);
      }
    });
  }, [client]);

  const reloadConfig = () => {
    if (isReadOnly || pendingConfig === undefined) return;
    loadedConfigRef.current = pendingConfig;
    setFileType("json");
    setConfig(pendingConfig);
    onChangeRef.current?.(pendingConfig);
    setPendingConfig(undefined);
  };

  useImperativeHandle(ref, () => ({ reload: reloadConfig }));

  const onOutdatedChangeRef = useRef(onOutdatedChange);
  onOutdatedChangeRef.current = onOutdatedChange;
  const onFileTypeChangeRef = useRef(onFileTypeChange);
  onFileTypeChangeRef.current = onFileTypeChange;
  useEffect(() => {
    onFileTypeChangeRef.current?.(fileType);
  }, [fileType]);

  const isOutdated = pendingConfig !== undefined;
  useEffect(() => {
    onOutdatedChangeRef.current?.(isOutdated);
  }, [isOutdated]);

  useEffect(() => {
    if (monacoInstance && schema) {
      setMonacoSchema(monacoInstance, schema, editorModelUriRef.current);
    }
  }, [monacoInstance, schema]);

  // Highlight the places in the code reported by the server validation errors
  useEffect(() => {
    const model = editorRef.current?.getModel();
    if (!monacoInstance || !model || model.isDisposed()) return;
    // use the instance of the mounted editor
    const { editor: monacoEditor, MarkerSeverity } = monacoInstance as typeof monaco;

    const markers: monaco.editor.IMarkerData[] = (validationResult?.errors ?? [])
      .map(parseJsonnetError)
      .filter((l): l is JsonnetErrorLocation => l !== undefined)
      .map((l) => {
        const start = model.validatePosition({
          lineNumber: l.startLine,
          column: l.startColumn,
        });
        let end: monaco.IPosition;
        if (l.endLine !== undefined && l.endColumn !== undefined) {
          end = model.validatePosition({ lineNumber: l.endLine, column: l.endColumn });
        } else {
          // only the start is known, highlight the word at that position
          const word = model.getWordAtPosition(start);
          end = word
            ? { lineNumber: start.lineNumber, column: word.endColumn }
            : model.validatePosition({ lineNumber: start.lineNumber, column: start.column + 1 });
        }
        return {
          severity: MarkerSeverity.Error,
          message: l.message,
          startLineNumber: start.lineNumber,
          startColumn: start.column,
          endLineNumber: end.lineNumber,
          endColumn: end.column,
        };
      });

    monacoEditor.setModelMarkers(model, SERVER_MARKER_OWNER, markers);
    return () => {
      if (!model.isDisposed()) monacoEditor.setModelMarkers(model, SERVER_MARKER_OWNER, []);
    };
  }, [validationResult, monacoInstance]);

  const handleCodeChange = (newCode: string) => {
    setConfig(newCode);
    onChangeRef.current?.(newCode);
  };

  // Loads the content of the file into the editor, a missing file is ignored
  const loadFile = async (file: File | undefined) => {
    // no file selected (e.g. the selection was canceled), keep the current content
    if (!file || isReadOnly) return;

    try {
      const text = await file.text();
      let content = text;
      const type: ConfigFileType = isJsonnetFile(file) ? "jsonnet" : "json";
      // Jsonnet is not a JSON, it is evaluated on the server, keep it untouched
      if (type === "json") {
        try {
          // pretty print valid JSON, keep anything else untouched so the editor
          // can point to the syntax errors
          content = JSON.stringify(JSON.parse(text), null, 2);
        } catch {
          // not a valid JSON, load it as it is
        }
      }
      setFileType(type);
      handleCodeChange(content);
    } catch (error) {
      // the file cannot be read, keep the current content
      console.error("Failed to read the file:", error);
    }
  };

  const handleFileSelected = (event: React.ChangeEvent<HTMLInputElement>) => {
    const input = event.target;
    const file = input.files?.[0];
    // allow selecting the same file again later
    input.value = "";
    loadFile(file);
  };

  // Only dragging files is handled, dragging a text inside the editor is left
  // to the editor itself.
  const isDraggingFiles = (event: React.DragEvent) =>
    Array.from(event.dataTransfer?.types ?? []).includes("Files");

  const handleDragEnter = (event: React.DragEvent) => {
    if (!isDraggingFiles(event)) return;
    dragDepthRef.current += 1;
    setIsDragOver(true);
  };

  const handleDragOver = (event: React.DragEvent) => {
    if (!isDraggingFiles(event)) return;
    // allow dropping, do not let the editor handle it
    event.preventDefault();
    event.stopPropagation();
  };

  const handleDragLeave = (event: React.DragEvent) => {
    if (!isDraggingFiles(event)) return;
    // leaving a child element triggers the event as well, count them
    dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
    if (dragDepthRef.current === 0) setIsDragOver(false);
  };

  const handleDrop = (event: React.DragEvent) => {
    if (!isDraggingFiles(event)) return;
    // do not let the browser open the file or the editor insert its name
    event.preventDefault();
    event.stopPropagation();
    dragDepthRef.current = 0;
    setIsDragOver(false);

    const file = Array.from(event.dataTransfer.files).find(
      (f) => isJsonFile(f) || isJsonnetFile(f),
    );
    // dropping anything else than a JSON or Jsonnet file keeps the current content
    loadFile(file);
  };

  if (config === undefined) return <Spinner />;

  // reformat the whole document using the editor formatter
  const reformat = () => {
    editorRef.current?.getAction("editor.action.formatDocument")?.run();
    editorRef.current?.focus();
  };

  const goToProblem = ({ line, column }: Problem) => {
    const editor = editorRef.current;
    if (!editor) return;
    editor.setPosition({ lineNumber: line, column });
    editor.revealPositionInCenter({ lineNumber: line, column });
    editor.focus();
  };

  return (
    <>
      <div
        ref={containerRef}
        className="agm-config-editor"
        data-testid="config-editor-drop-zone"
        // The capture phase is needed to handle the drop before the editor does.
        onDragEnterCapture={handleDragEnter}
        onDragOverCapture={handleDragOver}
        onDragLeaveCapture={handleDragLeave}
        onDropCapture={handleDrop}
      >
        {isDragOver && (
          <svg className="agm-config-editor__drop-border" aria-hidden="true">
            <rect />
          </svg>
        )}
        <CodeEditor
          isDarkTheme={isDark}
          isReadOnly={isReadOnly}
          isCopyEnabled
          isDownloadEnabled
          copyButtonAriaLabel={_("Copy to the clipboard")}
          copyButtonToolTipText={_("Copy to the clipboard")}
          copyButtonSuccessTooltipText={_("Configuration added to clipboard")}
          downloadButtonAriaLabel={_("Download configuration")}
          downloadButtonToolTipText={_("Download configuration")}
          downloadFileName={downloadFileName}
          // PatternFly's built-in upload (isUploadEnabled) is not used, it replaces
          // the editor with an empty state when the content is empty. The custom
          // controls are rendered right after the built-in ones.
          customControls={
            <>
              <CodeEditorControl
                icon={<FolderOpenIcon />}
                aria-label={_("Open file")}
                tooltipProps={{ content: <div>{_("Open file")}</div>, position: "top" }}
                isDisabled={isReadOnly}
                onClick={() => fileInputRef.current?.click()}
              />
              {/* there is no Jsonnet formatter, only the JSON content can be reformatted */}
              {fileType === "json" && (
                <CodeEditorControl
                  icon={<AlignTextLeftIcon />}
                  aria-label={_("Reformat")}
                  tooltipProps={{
                    content: <div>{_("Reformat the document")}</div>,
                    position: "top",
                  }}
                  isDisabled={isReadOnly}
                  onClick={reformat}
                />
              )}
              {onToggleMaximize && (
                <CodeEditorControl
                  icon={<AgamaIcon name={isMaximized ? "fullscreen_exit" : "fullscreen"} />}
                  // TRANSLATORS: button making the editor fill the whole window, or
                  // bringing it back to its usual size
                  aria-label={isMaximized ? _("Restore") : _("Maximize")}
                  tooltipProps={{
                    content: <div>{isMaximized ? _("Restore") : _("Maximize")}</div>,
                    position: "top",
                  }}
                  onClick={onToggleMaximize}
                />
              )}
              {fileType === "jsonnet" && onValidate && (
                <CodeEditorControl
                  // an inline spinner has the size of the icon (1em)
                  icon={
                    isValidating ? (
                      <Spinner isInline aria-label={_("Validating")} />
                    ) : (
                      <CheckCircleIcon />
                    )
                  }
                  aria-label={_("Validate")}
                  tooltipProps={{
                    content: <div>{_("Validate the file on the server")}</div>,
                    position: "top",
                  }}
                  isDisabled={isReadOnly || isValidating}
                  onClick={onValidate}
                />
              )}
              <input
                ref={fileInputRef}
                type="file"
                accept=".json,.jsonnet,application/json"
                hidden
                data-testid="config-file-input"
                onChange={handleFileSelected}
              />
            </>
          }
          code={config}
          onChange={handleCodeChange}
          // the Language enum does not know the Jsonnet, the editor accepts any language id
          language={(fileType === "jsonnet" ? JSONNET_LANGUAGE_ID : Language.json) as Language}
          // PatternFly types it as a string, but it renders any React node
          headerMainContent={
            (
              <Text component="small" textStyle="fontSizeXs" isBold>
                {FILE_TYPE_LABELS[fileType]}
              </Text>
            ) as unknown as string
          }
          height={height}
          // PatternFly merges this into its own monaco options, so settings it
          // derives from props are preserved.
          // Based on https://microsoft.github.io/monaco-editor/playground.html?source=v0.55.1#example-customizing-the-appearence-scrollbars
          options={{
            contextmenu: false,
            scrollBeyondLastLine: false,
            hideCursorInOverviewRuler: true,
          }}
          // Runs in addition to PatternFly's own mount logic (e.g. Shift+Tab focus handling).
          onEditorDidMount={(editor, monaco) => {
            setMonacoInstance(monaco);
            editorRef.current = editor;
            // PatternFly renders the stop without a name or a hint, they are
            // added here
            const stop = containerRef.current?.querySelector<HTMLElement>(
              ".pf-v6-c-code-editor__code",
            );
            if (stop) {
              stop.setAttribute("role", "group");
              // TRANSLATORS: accessible name of the configuration editor
              stop.setAttribute("aria-label", _("Configuration code"));
              stop.setAttribute("aria-describedby", STOP_HINT_ID);
              setStopNode(stop);
            }
            const model = editor.getModel();
            const modelUri = model?.uri?.toString();
            editorModelUriRef.current = modelUri;
            if (schema) {
              setMonacoSchema(monaco, schema, modelUri);
            }

            const checkMarkers = () => {
              const currentModel = editor.getModel();
              if (!currentModel || currentModel.isDisposed()) return;
              const markers = monaco.editor.getModelMarkers({ resource: currentModel.uri });
              const found = markers
                .filter(
                  (m) =>
                    // the server errors are displayed separately
                    m.owner !== SERVER_MARKER_OWNER &&
                    (m.severity === monaco.MarkerSeverity.Error ||
                      m.severity === monaco.MarkerSeverity.Warning),
                )
                .sort((a, b) => a.startLineNumber - b.startLineNumber)
                .map((m) => ({
                  line: m.startLineNumber,
                  column: m.startColumn,
                  message: m.message,
                }));
              setProblems(found);
              onValidationChangeRef.current?.(found.length === 0);
            };

            const disposable = monaco.editor.onDidChangeMarkers(() => {
              checkMarkers();
            });

            checkMarkers();

            editor.onDidDispose(() => {
              editorRef.current = null;
              disposable.dispose();
            });
          }}
        />
        {stopNode && createPortal(<EditorStopHint />, stopNode)}
        {footer && <div className="agm-config-editor__footer">{footer}</div>}
      </div>
      {problems.length > 0 && (
        <ErrorList count={problems.length}>
          {problems.map((p, i) => (
            <ListItem key={i}>
              <Button variant="link" isInline onClick={() => goToProblem(p)}>
                {sprintf(_("Line %d:"), p.line)}
              </Button>{" "}
              {p.message}
            </ListItem>
          ))}
        </ErrorList>
      )}
      {validationResult?.isValid && (
        <Flex alignItems={{ default: "alignItemsCenter" }} gap={{ default: "gapXs" }}>
          <Icon status="success">
            <CheckCircleIcon />
          </Icon>
          <strong>{_("The file is valid, it can be applied.")}</strong>
        </Flex>
      )}
      {validationResult && validationResult.errors.length > 0 && (
        <ErrorList count={validationResult.errors.length}>
          {validationResult.errors.map((error, i) => {
            const location = parseJsonnetError(error);
            // without a known location show the original message
            if (!location) {
              return (
                <ListItem key={i} style={{ whiteSpace: "pre-wrap" }}>
                  {error}
                </ListItem>
              );
            }

            return (
              <ListItem key={i}>
                <Button
                  variant="link"
                  isInline
                  onClick={() =>
                    goToProblem({
                      line: location.startLine,
                      column: location.startColumn,
                      message: location.message,
                    })
                  }
                >
                  {sprintf(_("Line %d:"), location.startLine)}
                </Button>{" "}
                {location.message}
              </ListItem>
            );
          })}
        </ErrorList>
      )}
    </>
  );
});
