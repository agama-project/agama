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

import React, { useEffect } from "react";
import { Alert, Flex } from "@patternfly/react-core";
import { useAnnounce } from "~/context/announcer";

import type { TranslatedString } from "~/i18n";

/**
 * Says the title once when the notice appears, so screen reader users learn
 * about it without reading on.
 */
function Announce({ text }: { text: TranslatedString }) {
  const announce = useAnnounce();
  useEffect(() => {
    announce(text);
  }, [announce, text]);
  return null;
}

type FieldNoticeProps = {
  /** What the user should know about the value, as one whole sentence. */
  title: TranslatedString;
  /**
   * Anything else that helps with the value, stacked in order: more
   * information, a choice to act on it (usually a form field such as a
   * checkbox), or both. A choice applies only when the form is submitted, like
   * any other field. Leave it out when the title says enough.
   */
  children?: React.ReactNode;
};

/**
 * A notice about the value the user entered in a field: something worth
 * knowing that is not an error, optionally with a choice to act on it.
 *
 * Use it for aids that follow a value, for example to tell that a mount point
 * is already assigned elsewhere and offer to take it over. Render it only once
 * the user has finished entering the value (on blur or when picking a
 * suggestion), never while typing. It does not take the focus.
 *
 * It is not for validation: errors keep their own place and timing, and wait
 * for submit. A notice and an error about the same value can be shown at the
 * same time; the error says what is wrong, the notice helps to resolve it.
 *
 * Screen readers announce the title once when the notice appears, so users
 * learn about it without having to look for it.
 *
 * @example
 * ```tsx
 * <FieldNotice title={_("The name is already used by another connection")}>
 *   <p>{_("That connection is set up for the wired network.")}</p>
 *   <form.AppField name="replaceExisting">
 *     {(field) => <field.CheckboxField label={_("Replace that connection")} />}
 *   </form.AppField>
 * </FieldNotice>
 * ```
 */
export default function FieldNotice({ title, children }: FieldNoticeProps) {
  return (
    <Flex>
      <Alert isInline variant="info" component="p" title={title}>
        <Announce text={title} />
        {children && (
          <Flex direction={{ default: "column" }} gap={{ default: "gapMd" }}>
            {children}
          </Flex>
        )}
      </Alert>
    </Flex>
  );
}
