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
import { Flex, Stack } from "@patternfly/react-core";
import { Link } from "~/components/core";
import Page from "~/components/layout/Page";
import Text from "~/components/core/Text";
import Icon from "~/components/layout/Icon";
import NoPersistentConnectionsAlert from "~/components/network/NoPersistentConnectionsAlert";
import NetworkProblemsAlert from "~/components/network/NetworkProblemsAlert";
import ConnectionsTable from "~/components/network/ConnectionsTable";
import { useNetworkChanges, useNetworkProblems, useSystem } from "~/hooks/model/system/network";
import { NETWORK } from "~/routes/paths";
import { _ } from "~/i18n";
import { SYSTEM_QUERY_KEY } from "~/hooks/model/system";

/**
 * Page component holding Network settings
 */
export default function NetworkPage() {
  useNetworkChanges();
  const { state } = useSystem();
  const problems = useNetworkProblems();

  return (
    <Page
      breadcrumbs={[{ label: _("Network") }]}
      progress={{ scope: "network", awaitQueriesRefetch: [SYSTEM_QUERY_KEY] }}
    >
      <Page.Content>
        <NetworkProblemsAlert problems={problems} isSummary />
        <NoPersistentConnectionsAlert />
        <Stack hasGutter>
          <Text textStyle="textColorSubtle">
            {_("Manage available connections, connect to Wi-Fi, or add a new connection.")}
          </Text>
          <Page.Section
            actions={
              <>
                <Link to={NETWORK.connection.new} variant="plain">
                  <Flex gap={{ default: "gapXs" }} alignItems={{ default: "alignItemsCenter" }}>
                    <Icon name="add_circle" /> {_("Add connection")}
                  </Flex>
                </Link>
                {state.wirelessEnabled && (
                  <Link to={NETWORK.wifi.new} variant="plain">
                    <Flex gap={{ default: "gapSm" }} alignItems={{ default: "alignItemsCenter" }}>
                      <Icon name="wifi" /> {_("Connect to Wi-Fi network")}
                    </Flex>
                  </Link>
                )}
              </>
            }
          >
            <ConnectionsTable />
          </Page.Section>
        </Stack>
      </Page.Content>
    </Page>
  );
}
