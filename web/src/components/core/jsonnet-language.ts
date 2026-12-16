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

/** Id of the Jsonnet language in the Monaco editor. */
export const JSONNET_LANGUAGE_ID = "jsonnet";

// Monaco does not include the Jsonnet language, so only the syntax highlighting
// is defined here, see https://jsonnet.org/ref/language.html
const language: Monaco.languages.IMonarchLanguage = {
  defaultToken: "",
  keywords: [
    "assert",
    "else",
    "error",
    "for",
    "function",
    "if",
    "import",
    "importstr",
    "importbin",
    "in",
    "local",
    "tailstrict",
    "then",
  ],
  constants: ["null", "true", "false", "self", "super"],
  symbols: /[=><!~?:&|+\-*/^%]+/,

  tokenizer: {
    root: [
      [
        /[a-zA-Z_$][\w$]*/,
        {
          cases: {
            "@keywords": "keyword",
            "@constants": "constant",
            "@default": "identifier",
          },
        },
      ],
      { include: "@whitespace" },
      [/[{}()[\]]/, "@brackets"],
      // text block, the text goes until the closing |||, it must be checked
      // before the operators which contain the | character
      [/\|\|\|/, { token: "string", next: "@textblock" }],
      [/@symbols/, "operator"],
      [/\d+(\.\d+)?([eE][+-]?\d+)?/, "number"],
      [/[;,.]/, "delimiter"],
      // verbatim strings (@"..." and @'...') have no escape sequences
      [/@"/, { token: "string", next: "@verbatimDouble" }],
      [/@'/, { token: "string", next: "@verbatimSingle" }],
      [/"/, { token: "string", next: "@doubleString" }],
      [/'/, { token: "string", next: "@singleString" }],
    ],

    whitespace: [
      [/[ \t\r\n]+/, "white"],
      [/\/\*/, "comment", "@comment"],
      [/(\/\/|#).*$/, "comment"],
    ],

    comment: [
      [/[^/*]+/, "comment"],
      [/\*\//, "comment", "@pop"],
      [/[/*]/, "comment"],
    ],

    textblock: [
      [/\|\|\|/, { token: "string", next: "@pop" }],
      [/[^|]+/, "string"],
      [/\|/, "string"],
    ],

    doubleString: [
      [/[^\\"]+/, "string"],
      [/\\./, "string.escape"],
      [/"/, { token: "string", next: "@pop" }],
    ],

    singleString: [
      [/[^\\']+/, "string"],
      [/\\./, "string.escape"],
      [/'/, { token: "string", next: "@pop" }],
    ],

    verbatimDouble: [
      [/[^"]+/, "string"],
      [/""/, "string"],
      [/"/, { token: "string", next: "@pop" }],
    ],

    verbatimSingle: [
      [/[^']+/, "string"],
      [/''/, "string"],
      [/'/, { token: "string", next: "@pop" }],
    ],
  },
};

const configuration: Monaco.languages.LanguageConfiguration = {
  comments: { lineComment: "//", blockComment: ["/*", "*/"] },
  brackets: [
    ["{", "}"],
    ["[", "]"],
    ["(", ")"],
  ],
  autoClosingPairs: [
    { open: "{", close: "}" },
    { open: "[", close: "]" },
    { open: "(", close: ")" },
    { open: '"', close: '"', notIn: ["string", "comment"] },
    { open: "'", close: "'", notIn: ["string", "comment"] },
  ],
};

/**
 * Registers the Jsonnet language (syntax highlighting) in Monaco, it does
 * nothing if it has been registered already.
 */
export const registerJsonnet = (monaco: typeof Monaco) => {
  const languages = monaco?.languages;
  if (!languages?.register) return;
  if (languages.getLanguages?.().some(({ id }) => id === JSONNET_LANGUAGE_ID)) return;

  languages.register({ id: JSONNET_LANGUAGE_ID, extensions: [".jsonnet", ".libsonnet"] });
  languages.setMonarchTokensProvider(JSONNET_LANGUAGE_ID, language);
  languages.setLanguageConfiguration(JSONNET_LANGUAGE_ID, configuration);
};
