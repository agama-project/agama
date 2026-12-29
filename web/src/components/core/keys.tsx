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
import { _ } from "~/i18n";

/**
 * Renders a sentence in which some words are keys the user has to press.
 *
 * `text` is a translatable pattern with positional placeholders (`%1$s`,
 * `%2$s`, ...), each replaced by the key at that position in `keys` and
 * wrapped in a `<kbd>`. Placeholders instead of splitting the sentence around
 * the keys, so translators can move them wherever their language needs.
 *
 * @example
 *   withKeys(_("Press %1$s+%2$s to save."), [ctrl, "S"])
 */
const withKeys = (text: string, keys: string[]): React.ReactNode[] =>
  text.split(/(%\d\$s)/).map((part, index) => {
    const placeholder = /^%(\d)\$s$/.exec(part);
    return placeholder ? <kbd key={index}>{keys[Number(placeholder[1]) - 1]}</kbd> : part;
  });

/**
 * Names of the keys mentioned in the hints, as labeled on the keyboard.
 *
 * Read on each render so that they follow a change of language. Keys which are
 * the same in every language (letters, function keys) are not listed, they are
 * given as they are.
 */
const keyNames = () => ({
  // TRANSLATORS: the Control key, as labeled on the keyboard
  ctrl: _("Ctrl"),
  // TRANSLATORS: the Shift key, as labeled on the keyboard
  shift: _("Shift"),
  // TRANSLATORS: the Enter (or Return) key, as labeled on the keyboard
  enter: _("Enter"),
  // TRANSLATORS: the space bar, as labeled on the keyboard
  space: _("Space"),
  // TRANSLATORS: the tabulator key, as labeled on the keyboard
  tab: _("Tab"),
});

export { withKeys, keyNames };
