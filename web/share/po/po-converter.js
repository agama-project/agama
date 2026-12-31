#! /usr/bin/env node

// Helper script for converting Gettext PO files to Javascript so they can be
// loaded by the web frontend.
//
// Inspired by the Cockpit Webpack plugin
// https://github.com/cockpit-project/cockpit/blob/main/pkg/lib/cockpit-po-plugin.js
//
// Usage, from the root of the repository. The parentheses run each command in a
// subshell, so there is no need to go back to the root after the "cd":
//
//   # install the libraries needed by this script
//   (cd web/share/po && npm ci)
//
//   # convert the files
//   (cd web/src/po && SRCDIR=../../../../agama-weblate/web ../../share/po/po-converter.js)

/* eslint-disable @typescript-eslint/no-require-imports */

import path from "node:path";
import fs from "node:fs";
import { fileURLToPath } from "url";
import * as glob from "glob";
import gettext_parser from "gettext-parser";
import jed from "jed";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const srcdir = process.env.SRCDIR || process.cwd();
const template = fs.readFileSync(path.resolve(__dirname, "po.template.js"), "utf-8");

function poFiles() {
  return glob.sync(path.resolve(srcdir, "*.po"));
}

// read the supported languages from languages.json file
function supportedLanguages() {
  const langs = path.resolve(__dirname, "../../src/languages.json");
  const data = JSON.parse(fs.readFileSync(langs, "utf8"));
  return Object.keys(data);
}

// extract the plural form function
function pluralForm(statement) {
  try {
    // try parsing the plural form function definition string to ensure it is valid, the jed parser
    // contains a full parser for the Gettext plural forms definitions and avoids using eval() which
    // is insecure for 3rd party files
    jed.PF.parse(statement);
  } catch (error) {
    console.error("Invalid plural form definition", statement);
    console.error(error.message);
    process.exit(1);
  }

  const pluralFunc = statement.replace(/nplurals=[1-9]; plural=([^;]*);?$/, "(n) => $1");
  if (pluralFunc === statement) {
    console.error("Cannot extract the plural form function from definition: ", statement);
    process.exit(1);
  }

  return pluralFunc;
}

// convert a single PO file to JS
function buildFile(po_file) {
  return new Promise((resolve, _reject) => {
    const parsed = gettext_parser.po.parse(fs.readFileSync(po_file), "utf8");
    const language = parsed.headers.Language.replace("_", "-");
    // remove the second header copy
    delete parsed.translations[""][""];

    const result = {
      // translations header
      "": {
        "plural-forms": pluralForm(parsed.headers["Plural-Forms"]),
        language,
      },
    };

    for (const [_msgctxt, context] of Object.entries(parsed.translations)) {
      for (const [msgid, translation] of Object.entries(context)) {
        // ignore fuzzy translations
        if (translation.comments.flag && translation.comments.flag.match(/\bfuzzy\b/)) continue;

        result[msgid] = translation.msgstr;
      }
    }

    // sort the keys
    const sortedResult = {};
    Object.keys(result)
      .sort()
      .forEach((k) => {
        sortedResult[k] = result[k];
      });

    // remove the double quotes to convert the plural forms from a string to a Javascript function
    const js = JSON.stringify(sortedResult, null, 2).replace(
      /"plural-forms": "([^"]+)"/,
      '"plural-forms": $1',
    );

    // inject the result to the template file
    const output = template.replace('"PO_CONTENT"', js);
    fs.writeFileSync(`po.${language}.js`, output);

    resolve();
  });
}

const supported = supportedLanguages();
const files = poFiles().filter((f) => {
  const base = path.basename(f, ".po").replace("_", "-");
  // full match or language match
  return supported.includes(base) || supported.some((s) => s.split("-")[0] === base);
});

Promise.all(files.map((f) => buildFile(f)));
