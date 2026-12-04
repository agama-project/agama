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
import { generatePath } from "react-router";
import { isEmpty, unique } from "radashi";
import { sprintf } from "sprintf-js";
import { Alert, List, ListItem } from "@patternfly/react-core";
import ExpandableTechnicalSection from "~/components/questions/ExpandableTechnicalSection";
import Link from "~/components/core/Link";
import { NETWORK } from "~/routes/paths";
import { _, n_ } from "~/i18n";

import type { NetworkProblem } from "~/types/network";

/** Above this number of problems, the list starts collapsed. */
const MAX_EXPANDED = 3;

export type NetworkProblemsAlertProps = {
  /** Problems to report. Nothing is rendered when the list is empty. */
  problems: NetworkProblem[];
  /**
   * Whether to summarize the problems, e.g. in the network page: those about a
   * connection link to its details, where their technical details are, and a
   * long list starts collapsed.
   */
  isSummary?: boolean;
};

/**
 * Item for a problem, linking to the connection it is about when summarizing.
 */
const ProblemItem = ({ problem, isSummary }: { problem: NetworkProblem; isSummary: boolean }) => {
  if (isSummary && problem.connection) {
    return (
      <ListItem>
        <Link
          to={generatePath(NETWORK.connection.details, { id: problem.connection })}
          variant="link"
          isInline
        >
          {problem.description}
        </Link>
      </ListItem>
    );
  }

  return (
    <ListItem>
      {problem.description}
      {problem.details && <ExpandableTechnicalSection text={problem.details} />}
    </ListItem>
  );
};

/**
 * Title for several problems: how many connections could not be applied, when
 * they are all about connections.
 */
const title = (problems: NetworkProblem[]) => {
  if (problems.some((p) => !p.connection)) {
    return _("Part of the network configuration was not applied");
  }

  const count = unique(problems.map((p) => p.connection)).length;
  return sprintf(
    // TRANSLATORS: title of an alert listing the network connections that
    // could not be applied (e.g., activated); %d is their number.
    n_("%d connection could not be applied", "%d connections could not be applied", count),
    count,
  );
};

/**
 * Reports the problems found while applying the network configuration, e.g. a
 * connection that could not be activated.
 *
 * Unlike the Agama issues, they do not block the installation, so the alert
 * only tells the user what did not work, with the technical details at hand.
 */
export default function NetworkProblemsAlert({
  problems,
  isSummary = false,
}: NetworkProblemsAlertProps) {
  if (isEmpty(problems)) return;

  if (problems.length === 1) {
    const [problem] = problems;
    // In the summary, the details of a problem about a connection are in its
    // page, which the title links to.
    const linksToConnection = isSummary && !!problem.connection;
    const title = linksToConnection ? (
      <Link
        to={generatePath(NETWORK.connection.details, { id: problem.connection })}
        variant="link"
        isInline
      >
        {problem.description}
      </Link>
    ) : (
      problem.description
    );
    return (
      <Alert isInline variant="danger" title={title}>
        {problem.details && !linksToConnection && (
          <ExpandableTechnicalSection text={problem.details} />
        )}
      </Alert>
    );
  }

  // The configuration problems have no connection to link to, so they go first.
  const sorted = [...problems].sort((a, b) => Number(!!a.connection) - Number(!!b.connection));

  return (
    <Alert
      isInline
      isExpandable={isSummary && problems.length > MAX_EXPANDED}
      // TRANSLATORS: accessible label of the button that expands or collapses
      // the list of network problems.
      toggleAriaLabel={_("List of problems")}
      variant="danger"
      title={title(problems)}
    >
      <List>
        {sorted.map((p, idx) => (
          <ProblemItem key={idx} problem={p} isSummary={isSummary} />
        ))}
      </List>
    </Alert>
  );
}
