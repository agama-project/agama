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

/**
 * Warns when a password is not valid or is weak.
 *
 * Screen reader users hear the warning once they stop typing, and only when it
 * changes: each key would interrupt it.
 */
const PasswordCheck = ({ password }: { password: string }) => {
  const [error, setError] = useState<TranslatedString | undefined>();
  const announced = useRef<TranslatedString | undefined>(undefined);
  const announce = useAnnounce();

  useEffect(() => {
    if (!password) {
      setError(undefined);
      return;
    }

    let isCurrent = true;

    passwordCheck(password).then((result) => {
      if (!isCurrent) return;

      if (result.failure) {
        setError(result.failure);
      } else if (result.success && result.success < MINIMAL_SCORE) {
        setError(_("The password is weak"));
      } else {
        setError(undefined);
      }
    });

    return () => {
      isCurrent = false;
    };
  }, [password]);

  useEffect(() => {
    if (!error) announced.current = undefined;
    if (!error || error === announced.current) return;

    const timer = setTimeout(() => {
      announced.current = error;
      announce(error);
    }, ANNOUNCE_DELAY);

    return () => clearTimeout(timer);
  }, [password, error, announce]);

  if (!error) return;

  return <SmallWarning text={error} />;
};

export default PasswordCheck;
