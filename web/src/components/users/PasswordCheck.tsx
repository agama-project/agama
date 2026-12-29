/*
 * Copyright (c) [2025-2026] SUSE LLC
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

import React, { useEffect, useRef, useState } from "react";
import SmallWarning from "~/components/core/SmallWarning";
import { passwordCheck } from "~/api";
import { useAnnounce } from "~/context/announcer";
import { _, TranslatedString } from "~/i18n";

const MINIMAL_SCORE = 50;

/** How long the typing has to stop, in milliseconds, before the warning is announced. */
const ANNOUNCE_DELAY = 500;

type PasswordCheckProps = {
  password: string;
  /** Id for the message, so that the password field can point to it with `aria-describedby`. */
  id: string;
};

/** Returns what is wrong with a password, if anything. */
const problemWith = ({ failure, success }: Awaited<ReturnType<typeof passwordCheck>>) => {
  if (failure) return failure;
  if (success && success < MINIMAL_SCORE) return _("The password is weak");
};

/**
 * Warns when a password is not valid or is weak.
 *
 * Screen reader users hear the warning once they stop typing, and only when it
 * changes: each key would interrupt it. They also hear when it goes away.
 */
const PasswordCheck = ({ password, id }: PasswordCheckProps) => {
  const [error, setError] = useState<TranslatedString | undefined>();
  const announced = useRef<TranslatedString | undefined>(undefined);
  const announce = useAnnounce();

  useEffect(() => {
    if (!password) {
      setError(undefined);
      announced.current = undefined;
      return;
    }

    let isCurrent = true;
    let timer: ReturnType<typeof setTimeout>;

    passwordCheck(password).then((result) => {
      if (!isCurrent) return;

      const problem = problemWith(result);
      setError(problem);

      if (problem === announced.current) return;

      // Started with the answer and not with the key, or a slow answer would let
      // the problem of an older password be announced.
      timer = setTimeout(() => {
        announced.current = problem;
        // TRANSLATORS: read by screen readers when the message about a problem in
        // the password goes away. It should not say that the password is strong.
        announce(problem || _("The password is acceptable now"));
      }, ANNOUNCE_DELAY);
    });

    return () => {
      isCurrent = false;
      clearTimeout(timer);
    };
  }, [password, announce]);

  if (!error) return;

  return (
    <div id={id}>
      <SmallWarning text={error} />
    </div>
  );
};

export default PasswordCheck;
