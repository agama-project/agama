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

/** Milliseconds to wait before announcing, or the next key would cut the message. */
const ANNOUNCE_DELAY = 500;

type PasswordCheckProps = {
  password: string;
  /** Id of the message, for the `aria-describedby` of the password field. */
  id: string;
};

/** What is wrong with the password, if anything. */
const problemWith = ({ failure, success }: Awaited<ReturnType<typeof passwordCheck>>) => {
  if (failure) return failure;
  if (success !== undefined && success < MINIMAL_SCORE) return _("The password is weak");
};

/**
 * Tells when a password is weak or not accepted.
 *
 * Screen readers say it when the user stops typing, and again only if it
 * changes or is solved.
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

      // Wait only once there is an answer: until then, the known problem is the
      // one of the previous password.
      timer = setTimeout(() => {
        announced.current = problem;
        // TRANSLATORS: read by screen readers when the password has no problems
        // anymore. It only means that the password passed the checks, so please
        // avoid words like "strong" or "secure".
        announce(problem || _("The password meets the requirements"));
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
