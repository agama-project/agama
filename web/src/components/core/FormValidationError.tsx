/*
 * Copyright (c) [2023-2026] SUSE LLC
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
import { FormHelperText, HelperText, HelperTextItem } from "@patternfly/react-core";

type FormValidationErrorProps = {
  message?: React.ReactNode;
};

/**
 * Helper component for displaying error messages in a PF/FormGroup
 *
 * @todo: allow it to accept children instead of message prop
 *
 * @param {object} props - component props
 * @param {React.ReactNode} [props.message] - text to be shown as error
 */
export default function FormValidationError({ message }: FormValidationErrorProps) {
  if (!message) return null;

  return (
    <FormHelperText>
      <HelperText>
        <HelperTextItem variant="error" screenReaderText="">
          {message}
        </HelperTextItem>
      </HelperText>
    </FormHelperText>
  );
}
