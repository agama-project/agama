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

/**
 * Location of a Jsonnet error in the source. The lines and columns are 1-based,
 * the end column is exclusive, the same as in the Monaco markers. The end is
 * missing if the error only reports the start position.
 */
export type JsonnetErrorLocation = {
  startLine: number;
  startColumn: number;
  endLine?: number;
  endColumn?: number;
  message: string;
};

// The Jsonnet location formats:
//   file:LINE:COL message
//   file:LINE:COL-ENDCOL message
//   file:(LINE:COL)-(ENDLINE:ENDCOL) message
const LOCATION_RE =
  /^\s*\S+?:(?:(\d+):(\d+)(?:-(\d+))?|\((\d+):(\d+)\)-\((\d+):(\d+)\))[ \t]+(.+)$/m;

/**
 * Extracts the source location from an error reported by the Jsonnet evaluator.
 *
 * @returns the location or `undefined` if the error does not contain any
 */
const parseJsonnetError = (error: string): JsonnetErrorLocation | undefined => {
  const match = LOCATION_RE.exec(error);
  if (!match) return undefined;

  const [, line, column, endColumn, mLine, mColumn, mEndLine, mEndColumn, message] = match;

  if (line !== undefined) {
    return {
      startLine: Number(line),
      startColumn: Number(column),
      ...(endColumn !== undefined && { endLine: Number(line), endColumn: Number(endColumn) }),
      message: message.trim(),
    };
  }

  return {
    startLine: Number(mLine),
    startColumn: Number(mColumn),
    endLine: Number(mEndLine),
    endColumn: Number(mEndColumn),
    message: message.trim(),
  };
};

export { parseJsonnetError };
