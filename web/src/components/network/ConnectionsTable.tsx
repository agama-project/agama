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
import { generatePath, useNavigate } from "react-router";
import { isEmpty } from "radashi";
import { sprintf } from "sprintf-js";
import {
  Button,
  Content,
  Divider,
  EmptyState,
  EmptyStateActions,
  EmptyStateBody,
  EmptyStateFooter,
  Flex,
  Label,
  Toolbar,
  ToolbarContent,
  ToolbarGroup,
  ToolbarItem,
} from "@patternfly/react-core";
import Icon from "~/components/layout/Icon";
import Text from "~/components/core/Text";
import SelectableDataTable from "~/components/core/SelectableDataTable";
import TextinputFilter from "~/components/storage/dasd/TextinputFilter";
import SimpleSelector from "~/components/core/SimpleSelector";
import { useConnectionMutation, useExtendedConfig } from "~/hooks/model/config/network";
import { useDevices, useNetworkProblems, useSystem } from "~/hooks/model/system/network";
import { sortCollection } from "~/utils";
import {
  connectionType,
  CONNECTION_TYPE,
  connectionTypeLabel,
  connectionStateLabel,
  formatIp,
} from "~/utils/network";
import { _ } from "~/i18n";
import {
  Connection,
  ConnectionState,
  ConnectionStatus,
  ConnectionType,
  Device,
  NetworkProblem,
  controllerConnection,
  flattenConnections,
} from "~/types/network";
import { NETWORK } from "~/routes/paths";
import useSortedByParam from "~/hooks/use-sorted-by-param";
import useFilterParams, { textFilter, choiceFilter } from "~/hooks/use-filter-params";
import { SORT } from "~/components/network/ui-state-params";

/**
 * Filter options for narrowing down network connections shown in the table.
 */
type ConnectionsFilters = {
  name?: string;
  type?: "all" | ConnectionType;
  state?: "all" | ConnectionState;
};

const filterConnections = (
  connections: Connection[],
  filters: ConnectionsFilters,
): Connection[] => {
  const { name, type, state } = filters;

  return connections.filter((c) => {
    if (!isEmpty(name) && !c.id.toLowerCase().includes(name.toLowerCase())) {
      return false;
    }

    if (type && type !== "all") {
      if (connectionType(c) !== type) return false;
    }

    if (state && state !== "all") {
      if (c.state !== state) return false;
    }

    return true;
  });
};

/**
 * Returns a hint indicating how a connection is bound to a device,
 * or `null` if the connection has no binding constraint.
 *
 * A connection can be bound either by interface name or by MAC address.
 * This is used as a supplementary label in the "Device" column of the
 * network connections table.
 */
const bindingHint = (connection: Connection) => {
  if (!isEmpty(connection.iface)) return _("(bound by name)");
  if (!isEmpty(connection.macAddress)) return _("(bound by MAC)");
  return null;
};

/**
 * Returns a hint naming the bond or bridge the given connection is a port of,
 * or `null` if it is not a port.
 *
 * The table lists the ports as any other connection, so this is how they tell
 * where they belong. It is used as a supplementary label in the "Name" column
 * of the network connections table.
 */
const controllerHint = (connection: Connection, connections: Connection[]) => {
  const controller = controllerConnection(connections, connection);
  if (!controller) return null;

  return sprintf(
    // TRANSLATORS: supplementary label in the "Name" column of the network
    // connections table for a port of a bond or a bridge. %s is replaced by
    // the name of the bond or the bridge, e.g. "(port of bond0)".
    _("(port of %s)"),
    controller.iface || controller.id,
  );
};

/**
 * Returns a compact label telling that applying the given connection failed,
 * or `null` if there is no problem about it.
 *
 * The problems are listed in the alert above the table and in the connection
 * details, where the reasons are told; the label only points out which rows
 * they are about.
 */
const problemLabel = (connection: Connection, problems: NetworkProblem[]) => {
  if (!problems.some((p) => p.connection === connection.id)) return null;

  return (
    <Label isCompact status="danger">
      {
        // TRANSLATORS: label in the "State" column of the network connections
        // table for a connection that could not be applied (e.g., activated).
        _("Failed")
      }
    </Label>
  );
};

const createColumns = (
  devices: Device[],
  connections: Connection[],
  problems: NetworkProblem[],
) => [
  {
    name: _("Name"),
    value: (c: Connection) => {
      const hint = controllerHint(c, connections);
      if (!hint) return c.id;

      return (
        <Text>
          {c.id} <Text textStyle={["fontSizeXs", "textColorSubtle"]}>{hint}</Text>
        </Text>
      );
    },
    sortingKey: (c: Connection) => c.id,
    sortingId: "name",
  },
  {
    name: _("Type"),
    value: (c: Connection) => connectionTypeLabel(connectionType(c)),
    sortingKey: (c: Connection) => connectionType(c),
    sortingId: "type",
  },
  {
    name: _("State"),
    value: (c: Connection) => {
      const label = problemLabel(c, problems);
      if (!label) return connectionStateLabel(c.state);

      return (
        <Flex gap={{ default: "gapSm" }} alignItems={{ default: "alignItemsCenter" }}>
          {connectionStateLabel(c.state)} {label}
        </Flex>
      );
    },
    sortingKey: (c: Connection) => c.state,
    sortingId: "state",
  },
  {
    name: _("Device"),
    value: (c: Connection) => {
      const usingDevices = devices.filter((d) => d.connection === c.id);

      // An empty cell already says there is nothing to say.
      if (isEmpty(usingDevices)) return null;

      if (usingDevices.length === 1) {
        return (
          <Text>
            {usingDevices[0].name}{" "}
            <Text textStyle={["fontSizeXs", "textColorSubtle"]}>{bindingHint(c)}</Text>
          </Text>
        );
      }

      return usingDevices.map((d) => d.name).join(", ");
    },
    sortingKey: (c: Connection) => {
      const usingDevices = devices.filter((d) => d.connection === c.id);
      return usingDevices.map((d) => d.name).join(", ");
    },
    sortingId: "device",
  },
  {
    name: _("IP Addresses"),
    value: (c: Connection) => {
      const device = devices.find((d) => d.connection === c.id);
      const addresses = device ? device.addresses : c.addresses;
      return addresses.map(formatIp).join(", ");
    },
  },
];

export default function ConnectionsTable() {
  const devices = useDevices();
  // The ports of bonds and bridges are nested in them, but the table lists
  // every connection on its own.
  const { state: systemState, connections: roots = [] } = useSystem();
  const connections = flattenConnections(roots);
  const { connections: configRoots = [] } = useExtendedConfig();
  const configConnections = flattenConnections(configRoots);
  const { mutateAsync: mutateConnection } = useConnectionMutation();
  const navigate = useNavigate();

  const problems = useNetworkProblems();
  const columns = createColumns(devices, connections, problems);
  const [sortedBy, updateSorting] = useSortedByParam(columns, {
    param: SORT,
    defaultValue: { index: 0, direction: "asc" },
  });

  const { filters, setFilter, resetFilters, hasActiveFilters } = useFilterParams({
    name: textFilter(),
    type: choiceFilter(Object.values(CONNECTION_TYPE)),
    state: choiceFilter(Object.values(ConnectionState)),
  });

  const onFilterChange = (filter: keyof ConnectionsFilters, value: string) =>
    setFilter(filter, value);

  // The listed connections come from the system, which reports their runtime state (also for
  // the nested ports). Update the configured connection instead, which does not include it.
  const updateStatus = (connection: Connection, status: ConnectionStatus) => {
    const configConnection = configConnections.find((c) => c.id === connection.id);
    if (!configConnection) return;

    mutateConnection(new Connection(connection.id, { ...configConnection, status }));
  };

  const upConnection = (connection: Connection) => updateStatus(connection, ConnectionStatus.UP);
  const downConnection = (connection: Connection) =>
    updateStatus(connection, ConnectionStatus.DOWN);
  const deleteConnection = (connection: Connection) =>
    updateStatus(connection, ConnectionStatus.DELETE);

  const filteredConnections = filterConnections(connections, filters);
  const sortedConnections = sortCollection(
    filteredConnections,
    sortedBy.direction,
    columns[sortedBy.index].sortingKey,
  );

  const countText = hasActiveFilters
    ? sprintf(
        // TRANSLATORS: shown in the filter toolbar when filters are active.
        // %1$s is the number of matching connections, %2$s is the total number.
        _("%1$d of %2$d connections match filters"),
        filteredConnections.length,
        connections.length,
      )
    : sprintf(
        // TRANSLATORS: shown in the filter toolbar when no filters are active.
        // %s is the total number of connections.
        _("%d connections available"),
        connections.length,
      );

  return (
    <Content>
      <Toolbar>
        <ToolbarContent alignItems="center">
          <ToolbarGroup>
            <ToolbarItem>
              <TextinputFilter
                id="connection-name"
                label={_("Name")}
                value={filters.name}
                width="150px"
                onChange={(_, v) => onFilterChange("name", v)}
              />
            </ToolbarItem>
            <ToolbarItem>
              <SimpleSelector
                label={_("Type")}
                value={filters.type}
                options={{
                  all: _("All"),
                  [CONNECTION_TYPE.WIFI]: connectionTypeLabel(CONNECTION_TYPE.WIFI),
                  [CONNECTION_TYPE.ETHERNET]: connectionTypeLabel(CONNECTION_TYPE.ETHERNET),
                  [CONNECTION_TYPE.VLAN]: connectionTypeLabel(CONNECTION_TYPE.VLAN),
                  [CONNECTION_TYPE.BOND]: connectionTypeLabel(CONNECTION_TYPE.BOND),
                  [CONNECTION_TYPE.BRIDGE]: connectionTypeLabel(CONNECTION_TYPE.BRIDGE),
                }}
                onChange={(_, v) => onFilterChange("type", v)}
              />
            </ToolbarItem>
            <ToolbarItem>
              <SimpleSelector
                label={_("State")}
                value={filters.state}
                options={{
                  all: _("All"),
                  [ConnectionState.ACTIVATED]: connectionStateLabel(ConnectionState.ACTIVATED),
                  [ConnectionState.DEACTIVATED]: connectionStateLabel(ConnectionState.DEACTIVATED),
                  [ConnectionState.ACTIVATING]: connectionStateLabel(ConnectionState.ACTIVATING),
                  [ConnectionState.DEACTIVATING]: connectionStateLabel(
                    ConnectionState.DEACTIVATING,
                  ),
                  [ConnectionState.UNKNOWN]: connectionStateLabel(ConnectionState.UNKNOWN),
                }}
                onChange={(_, v) => onFilterChange("state", v)}
              />
            </ToolbarItem>
          </ToolbarGroup>
          <ToolbarGroup align={{ default: "alignEnd" }}>
            <ToolbarItem>
              <Text textStyle="textColorSubtle">{countText}</Text>
            </ToolbarItem>
            {hasActiveFilters && (
              <ToolbarItem>
                <Button variant="link" isInline onClick={resetFilters}>
                  {_("Clear all filters")}
                </Button>
              </ToolbarItem>
            )}
          </ToolbarGroup>
        </ToolbarContent>
      </Toolbar>

      <Divider />

      <SelectableDataTable
        columns={columns}
        items={sortedConnections}
        itemIdKey="id"
        selectionMode="none"
        variant="compact"
        sortedBy={sortedBy}
        updateSorting={updateSorting}
        itemActions={(c: Connection) => {
          const isWifi = !!c.wireless;
          const isConnected = c.state === ConnectionState.ACTIVATED;
          const isDisconnected = c.state === ConnectionState.DEACTIVATED;
          const canConnect = !isWifi || systemState.wirelessEnabled;

          return [
            {
              id: "details",
              title: _("Details"),
              onClick: () => navigate(generatePath(NETWORK.connection.details, { id: c.id })),
            },
            {
              id: "edit",
              title: _("Edit connection"),
              onClick: () => navigate(generatePath(NETWORK.connection.edit, { id: c.id })),
            },
            {
              isSeparator: true,
            },
            isDisconnected &&
              canConnect && {
                id: "connect",
                title: _("Connect"),
                onClick: () => upConnection(c),
              },
            isConnected && {
              id: "disconnect",
              title: _("Disconnect"),
              onClick: () => downConnection(c),
            },
            {
              isSeparator: true,
            },
            {
              id: "delete",
              title: _("Delete"),
              isDanger: true,
              onClick: () => deleteConnection(c),
            },
          ].filter(Boolean);
        }}
        itemActionsLabel={(c: Connection) =>
          sprintf(
            // TRANSLATORS: accessible label for the connection actions toggle
            // button. %s is replaced by connection id, e.g. "Actions for
            // Ethernet 2"
            _("Actions for %s"),
            c.id,
          )
        }
        emptyState={
          <EmptyState
            headingLevel="h2"
            titleText={_("No connections match filters")}
            icon={() => <Icon name="search_off" />}
            variant="sm"
          >
            <EmptyStateBody>{_("Change filters and try again.")}</EmptyStateBody>
            <EmptyStateFooter>
              <EmptyStateActions>
                <Button variant="secondary" onClick={resetFilters}>
                  {_("Clear all filters")}
                </Button>
              </EmptyStateActions>
            </EmptyStateFooter>
          </EmptyState>
        }
      />
    </Content>
  );
}
