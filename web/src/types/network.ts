/*
 * Copyright (c) [2024] SUSE LLC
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

import { isBoolean, isEmpty, isObject } from "radashi";
import {
  buildAddress,
  buildAddresses,
  buildRoutes,
  formatIp,
  securityFromFlags,
} from "~/utils/network";

/**
 * Union type of all connection type string values.
 */
export type ConnectionType =
  "ethernet" | "wireless" | "loopback" | "bond" | "bridge" | "vlan" | "unknown";

/**
 * Enum for AccessPoint flags
 *
 * https://networkmanager.dev/docs/api/latest/nm-dbus-types.html#NM80211ApFlags
 */
enum ApFlags {
  NONE = 0x00000000,
  PRIVACY = 0x00000001,
  WPS = 0x00000002,
  WPS_PBC = 0x00000004,
  WPS_PIN = 0x00000008,
}
/**
 * Enum for AccessPoint security flags
 *
 * https://networkmanager.dev/docs/api/latest/nm-dbus-types.html#NM80211ApSecurityFlags
 */
enum ApSecurityFlags {
  NONE = 0x00000000,
  PAIR_WEP40 = 0x00000001,
  PAIR_WEP104 = 0x00000002,
  PAIR_TKIP = 0x00000004,
  PAIR_CCMP = 0x00000008,
  GROUP_WEP40 = 0x00000010,
  GROUP_WEP104 = 0x00000020,
  GROUP_TKIP = 0x00000040,
  GROUP_CCMP = 0x00000080,
  KEY_MGMT_PSK = 0x00000100,
  KEY_MGMT_8021_X = 0x00000200,
}

/**
 * The  binding mode for the connection
 *  - "none":  No specific interface binding.
 *  - "iface": Bind to a specific interface name.
 *  - "mac":   Bind to a specific MAC address.
 */
type ConnectionBindingMode = "none" | "iface" | "mac";

enum BondMode {
  BALANCE_ROUND_ROBIN = "balance-rr",
  ACTIVE_BACKUP = "active-backup",
  BALANCE_XOR = "balance-xor",
  BROADCAST = "broadcast",
  LACP = "802.3ad",
  BALANCE_TLB = "balance-tlb",
  BALANCE_ALB = "balance-alb",
}

enum DeviceState {
  UNKNOWN = "unknown",
  UNMANAGED = "unmanaged",
  UNAVAILABLE = "unavailable",
  CONNECTING = "connecting",
  CONNECTED = "connected",
  DISCONNECTING = "disconnecting",
  DISCONNECTED = "disconnected",
  FAILED = "failed",
}

enum ConnectionStatus {
  UP = "up",
  DOWN = "down",
  DELETE = "removed",
}

// Current state of the connection.
enum ConnectionState {
  UNKNOWN = "unknown",
  ACTIVATING = "activating",
  ACTIVATED = "activated",
  DEACTIVATING = "deactivating",
  DEACTIVATED = "deactivated",
}

enum ConnectionMethod {
  MANUAL = "manual",
  AUTO = "auto",
  DISABLED = "disabled",
}

enum VlanProtocol {
  IEEE_802_1Q = "802.1Q",
  IEEE_802_1AD = "802.1ad",
}

enum VlanFlag {
  REORDER_HEADERS = "reorder-headers",
  GVRP = "gvrp",
  LOOSE_BINDING = "loose-binding",
  MVRP = "mvrp",
}

enum DeviceType {
  LOOPBACK = 0,
  ETHERNET = 1,
  WIRELESS = 2,
  DUMMY = 3,
  BOND = 4,
  VLAN = 5,
  BRIDGE = 6,
}

enum NetworkState {
  DISCONNECTED = "disconnected",
  CONNECTING = "connecting",
  CONNECTED = "connected",
}

enum ConnectivityState {
  UNKNOWN = "unknown",
  NONE = "none",
  PORTAL = "portal",
  LIMITED = "limited",
  FULL = "full",
}

enum SecurityProtocols {
  WEP = "WEP",
  WPA = "WPA1",
  RSN = "WPA2",
  _8021X = "802.1X",
}

type IPAddress = {
  address: string;
  prefix?: number | string;
};

type Route = {
  destination: IPAddress;
  nextHop: string;
  metric: number;
};

type APIAccessPoint = {
  device: string;
  ssid: string;
  strength: number;
  hwAddress: string;
  flags: number;
  wpaFlags: number;
  rsnFlags: number;
};

class AccessPoint {
  deviceName: string;
  ssid: string;
  strength: number;
  hwAddress: string;
  security: SecurityProtocols[];

  constructor(
    device: string,
    ssid: string,
    strength: number,
    hwAddress: string,
    security: SecurityProtocols[],
  ) {
    this.deviceName = device;
    this.ssid = ssid;
    this.strength = strength;
    this.hwAddress = hwAddress;
    this.security = security;
  }

  static fromApi(options: APIAccessPoint) {
    const { device, ssid, strength, hwAddress, flags, wpaFlags, rsnFlags } = options;

    return new AccessPoint(
      device,
      ssid,
      strength,
      hwAddress,
      securityFromFlags(flags, wpaFlags, rsnFlags),
    );
  }
}

class Device {
  name: string;
  type: ConnectionType;
  addresses: IPAddress[];
  nameservers: string[];
  dnsSearchList: string[];
  gateway4: string;
  gateway6: string;
  method4: ConnectionMethod;
  method6: ConnectionMethod;
  routes4?: Route[];
  routes6?: Route[];
  macAddress: string;
  state: DeviceState;
  connection?: string;
  speed?: number;
  carrier?: boolean;
  driver?: string;
  busPath?: string;
  mtu?: number;

  static fromApi(device: APIDevice) {
    const { ipConfig, stateReason, ...newDevice } = device;
    // FIXME: Actually, would be better to have a Device class too in types and
    // move all of this logic to it.
    return {
      ...newDevice,
      nameservers: ipConfig?.nameservers || [],
      dnsSearchList: ipConfig?.dnsSearchList || [],
      addresses: buildAddresses(ipConfig?.addresses),
      routes4: buildRoutes(ipConfig?.routes4),
      routes6: buildRoutes(ipConfig?.routes6),
      method4: ipConfig?.method4,
      method6: ipConfig?.method6,
      gateway4: ipConfig?.gateway4,
      gateway6: ipConfig?.gateway6,
    };
  }
}

type IPConfig = {
  addresses: string[];
  nameservers?: string[];
  dnsSearchList?: string[];
  gateway4?: string;
  gateway6?: string;
  method4: ConnectionMethod;
  method6: ConnectionMethod;
  routes4?: APIRoute[];
  routes6?: APIRoute[];
};

type APIDevice = {
  name: string;
  type: ConnectionType;
  macAddress: string;
  state: DeviceState;
  connection?: string;
  ipConfig?: IPConfig;
  stateReason: string;
  /** Link speed in Mb/s, only reported by wired devices with the link up. */
  speed?: number;
  /** Whether the device has a link, i.e. a cable plugged in. */
  carrier?: boolean;
  /** Kernel driver in use, e.g. "e1000e". */
  driver?: string;
  /** Physical location of the device, e.g. "pci-0000:c5:00.3". */
  busPath?: string;
  mtu?: number;
};

type APIRoute = {
  destination: string;
  nextHop: string;
  metric: number;
};

/**
 * A port of a bond or a bridge as the API carries it.
 *
 * Agama reports every port as a connection nested in its controller. A name is
 * accepted as well, and resolved by the backend the same way it resolves the
 * ports of a profile: by interface name first, and by connection id then.
 */
type APIPort = string | APIConnection;

/**
 * The ports of a bond or a bridge as the API carries them.
 *
 * `portConnections` holds the ports themselves. `ports` predates it and only
 * holds their names. Agama reports both, but accepts only one of them.
 */
type APIPorts = {
  ports?: string[];
  portConnections?: APIPort[];
};

/**
 * Returns the settings of a bond or a bridge without its lists of ports.
 */
const withoutPortLists = <T extends APIPorts>(settings: T): Omit<T, keyof APIPorts> => {
  const { ports, portConnections, ...rest } = settings;
  return rest;
};

/**
 * Kinds of connections that have ports.
 */
type ControllerKind = "bond" | "bridge";

/**
 * Settings of a connection that a port cannot have, as its controller holds the
 * IP configuration.
 */
const IP_SETTINGS = [
  "addresses",
  "nameservers",
  "dnsSearchList",
  "ignoreAutoDns",
  "gateway4",
  "gateway6",
  "method4",
  "method6",
] as const;

type APIConnection = {
  id: string;
  bond?: Omit<Bond, "ports"> & APIPorts;
  bridge?: Omit<Bridge, "ports"> & APIPorts;
  vlan?: Vlan;
  port?: PortSettings;
  interface?: string;
  macAddress?: string;
  addresses?: string[];
  nameservers?: string[];
  dnsSearchList?: string[];
  ignoreAutoDns?: boolean;
  gateway4?: string;
  gateway6?: string;
  method4?: string;
  method6?: string;
  wireless?: Wireless;
  status: ConnectionStatus;
  state?: ConnectionState;
  persistent: boolean;
};

type WirelessOptions = {
  ssid?: string;
  password?: string;
  security?: string;
  hidden?: boolean;
  mode?: string;
};

class Wireless {
  ssid: string;
  password?: string;
  security?: string;
  hidden?: boolean = false;
  mode: string = "infrastructure";

  constructor(options?: WirelessOptions) {
    if (!isObject(options)) return;

    for (const [key, value] of Object.entries(options)) {
      if (value) this[key] = value;
    }
  }
}

/**
 * A port of a bond or a bridge.
 *
 * The ports of an existing controller are connections of their own. A name
 * stands for a port that is yet to be resolved by the backend, such as a
 * device just picked in the UI.
 */
type Port = string | Connection;

type Bond = {
  mode: BondMode;
  options: string;
  ports: Port[];
};

type Bridge = {
  forwardDelay?: number;
  priority?: number;
  maxAge?: number;
  ports: Port[];
  helloTime?: number;
  stp?: boolean;
};

/**
 * Settings a connection has as a port of its controller. Only the ports of a
 * bridge have any.
 */
type PortSettings = {
  priority?: number;
  pathCost?: number;
};

type Vlan = {
  id: number;
  parent: string;
  protocol?: VlanProtocol;
  flags?: VlanFlag[];
};

type ConnectionOptions = {
  iface?: string;
  macAddress?: string;
  addresses?: IPAddress[];
  nameservers?: string[];
  dnsSearchList?: string[];
  gateway4?: string;
  gateway6?: string;
  method4?: ConnectionMethod;
  method6?: ConnectionMethod;
  wireless?: Wireless;
  bond?: Bond;
  bridge?: Bridge;
  vlan?: Vlan;
  port?: PortSettings;
  status?: ConnectionStatus;
  state?: ConnectionState;
  persistent?: boolean;
};

// FIXME: Connection is modeled after an earlier API iteration that has not
// yet been fully aligned with APIv2. Few inconsistencies
// make the translation to/from form values and the API error-prone:
// - Fields like gateway4/gateway6 default to "" rather than being absent,
//   forcing toApi() to delete them explicitly and the form to mirror the
//   empty-string default.
// - Concepts like binding mode and IP method mode (e.g. "unset") have no
//   direct field here; the form derives them from other fields or omits
//   them entirely.
// Hence, this class is worth revisiting or even dropping in favor of plain
// types when moving closer to APIv2.
class Connection {
  id: string;
  status: ConnectionStatus = ConnectionStatus.UP;
  state?: ConnectionState;
  iface: string;
  macAddress?: string;
  addresses: IPAddress[] = [];
  nameservers: string[] = [];
  dnsSearchList: string[] = [];
  gateway4?: string = "";
  gateway6?: string = "";
  method4?: ConnectionMethod;
  method6?: ConnectionMethod;
  bond?: Bond;
  bridge?: Bridge;
  vlan?: Vlan;
  port?: PortSettings;
  wireless?: Wireless;
  persistent: boolean;

  constructor(id: string, options?: ConnectionOptions) {
    this.id = id;

    if (!isObject(options)) return;

    for (const [key, value] of Object.entries(options)) {
      if (isBoolean(value) || !isEmpty(value)) this[key] = value;
    }
  }

  /**
   * The configuration gives back what was sent, so a profile may come with
   * either list.
   */
  private static portsFromApi({ ports, portConnections }: APIPorts): Port[] {
    const entries: APIPort[] = portConnections ?? ports ?? [];
    return entries.map((p) => (typeof p === "string" ? p : Connection.fromApi(p)));
  }

  private static portsToApi(ports: Port[] = [], controller: ControllerKind): APIPorts {
    return {
      portConnections: ports.map((p) => (typeof p === "string" ? p : p.toApi(controller))),
    };
  }

  static fromApi(connection: APIConnection) {
    const { id, interface: iface, bond, bridge, ...options } = connection;
    const nameservers = connection.nameservers || [];
    const dnsSearchList = connection.dnsSearchList || [];
    const addresses = connection.addresses?.map(buildAddress) || [];
    const conn = new Connection(id, {
      ...options,
      bond: bond && { ...withoutPortLists(bond), ports: Connection.portsFromApi(bond) },
      bridge: bridge && { ...withoutPortLists(bridge), ports: Connection.portsFromApi(bridge) },
      // FIXME: try a better approach for methods/gateway and/or typecasting
      method4: options.method4 as ConnectionMethod,
      method6: options.method6 as ConnectionMethod,
      iface,
      addresses,
      nameservers,
      dnsSearchList,
    });
    // The constructor skips undefined values, meaning fields
    // absent from the API response are never assigned as own properties.
    // This matters when merging config and system connections via spread:
    //   { ...systemConn, ...configConn }
    // If configConn has no method4 own property, system's "auto" silently
    // wins. That is not the expected behavior: choosing "Automatic" in the
    // UI stores no method in config (undefined), which should override
    // system's "auto" since config represents the user's explicit preferences.
    // Assigning undefined explicitly ensures method4/method6 are always own
    // properties, so the user's choice is honored when editing.
    conn.method4 = options.method4 as ConnectionMethod | undefined;
    conn.method6 = options.method6 as ConnectionMethod | undefined;
    return conn;
  }

  /**
   * Returns the connection as the API takes it.
   *
   * What a connection may hold depends on where it goes. A port nested in its
   * controller has no IP settings, as the controller holds them, and only the
   * ports of a bridge have port settings. A connection at the top level has no
   * port settings, even when a controller lists it by name. The backend rejects
   * any of them in the wrong place.
   *
   * @param controller - Kind of controller the connection is nested in, when it
   *   is a port.
   */
  toApi(controller?: ControllerKind) {
    const { iface, addresses, state, bond, bridge, port, ...newConnection } = this;
    const result: APIConnection = {
      ...newConnection,
      interface: iface,
      addresses: addresses?.map(formatIp) || [],
    };

    if (bond) {
      const { ports, ...settings } = bond;
      result.bond = { ...settings, ...Connection.portsToApi(ports, "bond") };
    }
    if (bridge) {
      const { ports, ...settings } = bridge;
      result.bridge = { ...settings, ...Connection.portsToApi(ports, "bridge") };
    }

    if (controller === "bridge" && port) result.port = port;

    if (controller) {
      for (const key of IP_SETTINGS) delete result[key];
      return result;
    }

    if (result.gateway4 === "") delete result.gateway4;
    if (result.gateway6 === "") delete result.gateway6;
    if (result.method4 === undefined) delete result.method4;
    if (result.method6 === undefined) delete result.method6;

    return result;
  }
}

/**
 * Returns the ports of the given connection, or an empty list when it is not a
 * bond or a bridge.
 */
const portsOf = (connection: Connection): Port[] =>
  connection.bond?.ports ?? connection.bridge?.ports ?? [];

/**
 * Returns the ports of the given connection that are connections of their own.
 */
const portConnections = (connection: Connection): Connection[] =>
  portsOf(connection).filter((p): p is Connection => typeof p !== "string");

/**
 * Returns the name a port goes by: its interface name or, for a connection not
 * bound to any, its id. It is the naming the backend resolves ports by.
 */
const portName = (port: Port): string => (typeof port === "string" ? port : port.iface || port.id);

/**
 * Whether a port given by name refers to the given connection.
 *
 * The backend resolves such a name by interface name first and by connection id
 * then, so a port may be listed by either of them, e.g. "Wired connection 1"
 * for the connection bound to "eth0".
 */
const isNamedBy = (name: string, connection: Connection): boolean =>
  name === connection.iface || name === connection.id;

/**
 * Returns every connection in the given ones, ports included, each controller
 * before its ports.
 *
 * Agama reports the ports of a bond or a bridge nested in it. Looking a
 * connection up by id, or by the device it runs on, needs them all at hand.
 */
const flattenConnections = (connections: Connection[]): Connection[] =>
  connections.flatMap((c) => [c, ...flattenConnections(portConnections(c))]);

/**
 * Returns the bond or bridge, among the given connections at any depth, the
 * given connection is a port of, nested in it or listed by name.
 */
const controllerConnection = (
  connections: Connection[],
  connection: Connection,
): Connection | undefined =>
  flattenConnections(connections).find((c) =>
    portsOf(c).some((p) =>
      typeof p === "string" ? isNamedBy(p, connection) : p.id === connection.id,
    ),
  );

/**
 * Whether the given connection is a port of any of the given connections,
 * nested in it or listed by name.
 */
const isPort = (connections: Connection[], connection: Connection): boolean =>
  !!controllerConnection(connections, connection);

/**
 * Returns a copy of the given connection without IP settings.
 *
 * A port of a bond or a bridge has none: its controller holds the IP
 * configuration, and the backend rejects a port that has any.
 */
const withoutIpSettings = (connection: Connection): Connection => {
  const { id, ...options } = connection;
  // The same settings `toApi` leaves out of a nested port. Some of them, like
  // `ignoreAutoDns`, are not modelled by the class but kept as they came.
  const settings: Record<string, unknown> = { ...options };
  for (const key of IP_SETTINGS) delete settings[key];
  const conn = new Connection(id, settings as ConnectionOptions);
  conn.method4 = undefined;
  conn.method6 = undefined;
  return conn;
};

/**
 * Returns a copy of the given connection with other ports.
 */
const withPorts = (connection: Connection, ports: Port[]): Connection => {
  const { id, ...options } = connection;
  const kind = connection.bond ? "bond" : "bridge";
  return new Connection(id, { ...options, [kind]: { ...connection[kind], ports } });
};

/**
 * Returns the given connections without the one with the given id, wherever it
 * is nested.
 */
const withoutConnection = (connections: Connection[], id: string): Connection[] =>
  connections
    .filter((c) => c.id !== id)
    .map((c) => {
      if (!portConnections(c).length) return c;

      const ports = portsOf(c)
        .filter((p) => typeof p === "string" || p.id !== id)
        .map((p) => (typeof p === "string" ? p : withoutConnection([p], id)[0]));
      return withPorts(c, ports);
    });

/**
 * Returns the given connections with the one with the same id as the given
 * connection replaced by it, wherever it is nested, or `undefined` when there
 * is none. A port replaced that way does not keep any IP setting.
 */
const replaceConnection = (
  connections: Connection[],
  connection: Connection,
): Connection[] | undefined => {
  let found = false;
  const replace = (conns: Connection[], nested: boolean): Connection[] =>
    conns.map((c) => {
      if (c.id === connection.id) {
        found = true;
        return nested ? withoutIpSettings(connection) : connection;
      }
      if (!portConnections(c).length) return c;

      const ports = portsOf(c).map((p) => (typeof p === "string" ? p : replace([p], true)[0]));
      return withPorts(c, ports);
    });

  const result = replace(connections, false);
  return found ? result : undefined;
};

/**
 * Returns the given connections with the controllers of the given connection
 * added, when it is a port, among the known ones, of a controller they do not
 * include.
 *
 * The whole tree the connection is nested in is added, from its root, so that
 * the connection keeps its place in it. Any connection of the tree that the
 * given connections already include stays as they have it, out of the tree.
 */
const withControllersOf = (
  connections: Connection[],
  connection: Connection,
  known: Connection[],
): Connection[] => {
  const ids = new Set(flattenConnections(connections).map((c) => c.id));
  if (ids.has(connection.id)) return connections;

  const root = known.find(
    (r) => r.id !== connection.id && flattenConnections([r]).some((c) => c.id === connection.id),
  );
  if (!root || ids.has(root.id)) return connections;

  const tree = [...ids].reduce((conns, id) => withoutConnection(conns, id), [root]);
  return [...connections, ...tree];
};

/**
 * Adds the given connection to the given ones, or replaces the one with the
 * same id wherever it is nested.
 *
 * The ports of a bond or a bridge are nested in it, so a port listed by name
 * that is already somewhere else in the connections is taken from there, with
 * its settings, instead of being left in two places at once. It loses any IP
 * setting on the way, as a port has none, and its port settings when it joins
 * a bond, as only the ports of a bridge have any. A removed one is brought
 * back, too.
 *
 * Removing a port drops it from its controller, together with anything nested
 * in it, which is how the backend tells that a port is gone. Leaving it there
 * would keep it in the ports of the controller.
 *
 * The given connections may not include the controller of a port that is
 * updated, as the config only holds what was changed. The backend takes a
 * connection at the top level as one without a controller, so `known`, every
 * connection there is (the extended config), is where its controllers are taken
 * from, nesting it where it belongs. See {@link withControllersOf}.
 */
const placeConnection = (
  connections: Connection[],
  connection: Connection,
  known: Connection[] = [],
): Connection[] => {
  let result = connections;

  if (connection.status === ConnectionStatus.DELETE) {
    // The config may hold the port nested in its controller or just listed
    // there by name. Either way, it is dropped from it.
    if (isPort(connections, connection)) {
      const dropName = (conns: Connection[]): Connection[] =>
        conns.map((c) => {
          if (!portsOf(c).length) return c;

          const ports = portsOf(c)
            .filter((p) => typeof p !== "string" || !isNamedBy(p, connection))
            .map((p) => (typeof p === "string" ? p : dropName([p])[0]));
          return withPorts(c, ports);
        });
      return dropName(withoutConnection(connections, connection.id));
    }
  } else {
    result = withControllersOf(result, connection, known);
  }

  if (connection.bond || connection.bridge) {
    const all = flattenConnections(result).filter((c) => c.id !== connection.id);
    const ports = portsOf(connection).map((port) => {
      if (typeof port !== "string") return port;

      const taken = all.find((c) => c.iface === port) ?? all.find((c) => c.id === port);
      if (!taken) return port;

      const removed = taken.status === ConnectionStatus.DELETE;
      const wasPort = all.some((c) => portConnections(c).some((p) => p.id === taken.id));
      result = withoutConnection(result, taken.id);
      const { id, ...options } = taken;
      return withoutIpSettings(
        new Connection(id, {
          ...options,
          ...(wasPort && !removed ? {} : { status: ConnectionStatus.UP }),
          // Only the ports of a bridge have port settings, and the backend
          // rejects a port of a bond that keeps the ones it had in a bridge.
          port: connection.bridge ? taken.port : undefined,
        }),
      );
    });
    connection = withPorts(connection, ports);
  }

  return replaceConnection(result, connection) ?? [...result, connection];
};

enum WifiNetworkStatus {
  NOT_CONFIGURED = "not_configured",
  CONFIGURED = "configured",
  CONNECTED = "connected",
}

type WifiNetwork = AccessPoint & {
  settings?: Connection;
  device?: Device;
  // FIXME: maybe would be better to have a class and a method, to avoid having a connected status without a device, for example
  /** Whether the network is connected (configured and connected), configured (configured but
  not connected), or none  */
  status: WifiNetworkStatus;
  hidden?: boolean;
};

type GeneralState = {
  copyNetwork: boolean;
  connectivity: ConnectivityState;
  networkingEnabled: boolean;
  wirelessEnabled: boolean;
};

class NetworkSystem {
  connections: Connection[];
  accessPoints: AccessPoint[];
  devices: Device[];
  state: GeneralState;
  problems: NetworkProblem[] = [];

  constructor(
    connections?: Connection[],
    accessPoints?: AccessPoint[],
    devices?: Device[],
    state?: GeneralState,
    problems?: NetworkProblem[],
  ) {
    if (connections !== undefined) this.connections = connections;
    if (accessPoints !== undefined) this.accessPoints = accessPoints;
    if (devices !== undefined) this.devices = devices;
    if (state !== undefined) this.state = state;
    if (problems !== undefined) this.problems = problems;
  }

  static fromApi(options: APISystem) {
    const { connections: conns, accessPoints: aps, devices: devs, state, problems } = options;
    const connections = conns.map(Connection.fromApi);
    const accessPoints = aps.map(AccessPoint.fromApi).sort((a, b) => b.strength - a.strength);
    const devices = devs.map(Device.fromApi);

    return new NetworkSystem(connections, accessPoints, devices, state, problems ?? []);
  }
}

class NetworkConfig {
  connections?: Connection[];
  state?: GeneralStateConfig;

  constructor(
    connections?: Connection[],
    //accessPoints?: AccessPoint[],
    //devices?: Device[],
    state?: GeneralStateConfig,
  ) {
    if (connections !== undefined) this.connections = connections;
    if (state !== undefined) this.state = state;
  }

  static fromApi(options: APIConfig) {
    const { connections, state } = options;
    const conns = (connections || []).map((c) => Connection.fromApi(c));

    return new NetworkConfig(conns, state);
  }

  /**
   * Adds the given connection, or replaces it, wherever it is nested.
   *
   * @param connection - Connection to add or update.
   * @param known - Every connection there is (the extended config), to nest a
   *   port in its controllers when the config does not include them.
   */
  addOrUpdateConnection(connection: Connection, known: Connection[] = []) {
    this.connections = placeConnection(this.connections || [], connection, known);
  }

  toApi(): APIConfig {
    const connections = this.connections?.map((c) => c.toApi()) || [];

    return { connections, state: this.state };
  }
}

class NetworkProposal {
  connections: Connection[];
  state: GeneralState;

  constructor(
    connections?: Connection[],
    //accessPoints?: AccessPoint[],
    //devices?: Device[],
    state?: GeneralState,
  ) {
    if (connections !== undefined) this.connections = connections;
    if (state !== undefined) this.state = state;
  }

  static fromApi(options: APIProposal) {
    const { connections, state } = options;
    const conns = (connections || []).map((c) => Connection.fromApi(c));

    return new NetworkProposal(conns, state);
  }

  addOrUpdateConnection(connection: Connection) {
    this.connections = placeConnection(this.connections || [], connection);
  }

  toApi(): APIProposal {
    const connections = this.connections.map((c) => c.toApi());

    return { connections, state: this.state };
  }
}

/**
 * Kind of network problem, as in `ProblemClass`
 * (rust/agama-utils/src/api/network/problem.rs).
 */
type NetworkProblemClass =
  | "configRejected"
  | "configNotApplied"
  | "removeFailed"
  | "activationFailed"
  | "activationTimeout"
  | "deactivationFailed";

/**
 * A problem found while applying the network configuration.
 *
 * Unlike Agama issues, it does not block the installation: it lets the user
 * know that part of the configuration could not be applied, e.g. a connection
 * that does not come up.
 */
type NetworkProblem = {
  /** Kind of problem (see network.ProblemClass in the Rust API). */
  class: NetworkProblemClass;
  /** Translated description. */
  description: string;
  /** Technical details, e.g. the error reported by NetworkManager. */
  details?: string;
  /** ID of the connection the problem is about. */
  connection?: string;
  /** Name of the device the problem is about. */
  device?: string;
};

type APISystem = {
  connections: APIConnection[];
  accessPoints: APIAccessPoint[];
  devices: APIDevice[];
  state: GeneralState;
  problems?: NetworkProblem[];
};

type APIProposal = {
  connections: APIConnection[];
  state: GeneralState;
};

type GeneralStateConfig = {
  copyNetwork?: boolean;
  networkingEnabled?: boolean;
  wirelessEnabled?: boolean;
};

type APIConfig = {
  connections?: APIConnection[];
  state?: GeneralStateConfig;
};

export {
  AccessPoint,
  ApFlags,
  ApSecurityFlags,
  BondMode,
  Connection,
  ConnectivityState,
  ConnectionState,
  ConnectionStatus,
  ConnectionMethod,
  Device,
  DeviceState,
  DeviceType,
  NetworkConfig,
  NetworkProposal,
  NetworkState,
  NetworkSystem,
  SecurityProtocols,
  flattenConnections,
  controllerConnection,
  isPort,
  portConnections,
  portName,
  portsOf,
  withoutIpSettings,
  VlanProtocol,
  VlanFlag,
  WifiNetworkStatus,
  Wireless,
};

export type {
  APIAccessPoint,
  APIConnection,
  APIPort,
  Bond,
  Port,
  PortSettings,
  Bridge,
  Vlan,
  ConnectionBindingMode,
  ConnectionOptions,
  APIDevice,
  IPAddress,
  APIConfig,
  APIProposal,
  APISystem,
  NetworkProblem,
  NetworkProblemClass,
  GeneralState,
  Route,
  APIRoute,
  WifiNetwork,
};
