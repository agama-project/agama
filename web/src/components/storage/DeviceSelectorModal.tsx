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

import React, { useId, useState } from "react";
import { castArray, sift } from "radashi";
import { sprintf } from "sprintf-js";
import {
  ButtonProps,
  EmptyState,
  EmptyStateActions,
  EmptyStateBody,
  EmptyStateFooter,
  Flex,
  HelperText,
  HelperTextItem,
  PageSection,
  Stack,
  Tab,
  Tabs,
} from "@patternfly/react-core";
import Annotation from "~/components/core/Annotation";
import Link from "~/components/core/Link";
import NestedContent from "~/components/core/NestedContent";
import Popup from "~/components/core/Popup";
import SubtleContent from "~/components/core/SubtleContent";
import DrivesTable from "~/components/storage/DrivesTable";
import MdRaidsTable from "~/components/storage/MdRaidsTable";
import VolumeGroupsTable from "~/components/storage/VolumeGroupsTable";
import { STORAGE } from "~/routes/paths";
import { deviceLabel } from "~/components/storage/utils";
import { _ } from "~/i18n";

import type { DistributedOmit } from "type-fest";
import type { PopupProps } from "~/components/core/Popup";
import type { Storage } from "~/model/system";

/** Identifies which tab is active in {@link DeviceSelectorModal}. */
export type TabKey = "disks" | "mdRaids" | "volumeGroups";

/** Tab keys for device types that can be created (excludes disks). */
export type CreatableTabKey = "mdRaids" | "volumeGroups";

/** Side effects shown when selecting a device from a specific tab. */
export type SideEffects = {
  [K in TabKey]?: React.ReactNode;
};

/** Introductory content shown at the top of each tab. */
export type TabIntros = {
  [K in TabKey]?: React.ReactNode;
};

/** Empty state titles for each tab when no devices are available. */
export type EmptyStateTitles = {
  [K in TabKey]?: React.ReactNode;
};

/** Empty state body text for each tab when no devices are available. */
export type EmptyStateBodies = {
  [K in TabKey]?: React.ReactNode;
};

/**
 * Link text for creating new devices.
 * Only available for device types that can be created (excludes disks).
 */
export type NewDeviceLinkTexts = {
  [K in CreatableTabKey]?: React.ReactNode;
};

/** Props that depend on whether the user picks one device or several. */
type SelectionProps =
  | {
      /** Whether the user picks one device or several. Defaults to `"single"`. */
      selectionMode?: "single";
      /** Currently selected device. Determines the initial tab and initial selection. */
      selected?: Storage.Device;
    }
  | {
      /** Whether the user picks one device or several. Defaults to `"single"`. */
      selectionMode: "multiple";
      /**
       * Currently selected devices. They are the initial selection, and the first
       * one determines the initial tab.
       */
      selected?: Storage.Device[];
    };

/** Props for {@link DeviceSelectorModal}. */
export type DeviceSelectorModalProps = DistributedOmit<
  PopupProps,
  "children" | "selected" | "description" | "isOpen" | "actions" | "onClose"
> &
  SelectionProps & {
    /** General information shown at the top of the modal, above the tabs. */
    intro?: React.ReactNode;
    /**
     * Which tabs to render, always in the order disks, RAID, LVM. Defaults to all
     * three. Tabs left out are not mounted at all, and with a single tab left the
     * tab bar is not rendered either: its content is shown directly.
     */
    tabs?: TabKey[];
    /** Tab to open initially. Takes precedence over the tab derived from {@link selected}. */
    initialTab?: TabKey;
    /** Available disks. */
    disks?: Storage.Device[];
    /** Available software RAID devices. */
    mdRaids?: Storage.Device[];
    /** Available LVM volume groups. */
    volumeGroups?: Storage.Device[];
    /**
     * Side effects shown when selecting a device from a specific tab.
     * Only shown when the selection differs from {@link selected}.
     */
    sideEffects?: SideEffects;
    /**
     * Introductory content shown at the top of each tab.
     * Not rendered when the tab is empty (empty state is shown instead).
     */
    tabIntros?: TabIntros;
    /** Custom titles for empty states. Defaults are provided for each tab. */
    emptyStateTitles?: EmptyStateTitles;
    /** Custom body text for empty states. Defaults are provided for each tab. */
    emptyStateBodies?: EmptyStateBodies;
    /**
     * Link text for creating new devices in each tab.
     * When set, a link is shown with this text. Only available for creatable device types.
     */
    newDeviceLinkTexts?: NewDeviceLinkTexts;
    /**
     * Whether switching tabs auto-selects the first device of the new tab,
     * or clears the selection when the tab is empty. Defaults to `true`.
     */
    autoSelectOnTabChange?: boolean;
    /**
     * Called with the new selection when the user confirms. Not called when the
     * user keeps the current device: nothing changed, so {@link onCancel} is
     * called instead.
     */
    onConfirm: (selection: Storage.Device[]) => void;
    /** Called when the user cancels, or keeps the current device. */
    onCancel: ButtonProps["onClick"];
  };

const TAB_KEYS: TabKey[] = ["disks", "mdRaids", "volumeGroups"];

/** Empty state shown in a tab when no devices of that type are available. */
const NoDevicesFound = ({
  title,
  body,
  action,
}: {
  title: React.ReactNode;
  body: React.ReactNode;
  action?: React.ReactNode;
}) => (
  <EmptyState headingLevel="h4" titleText={title} variant="sm">
    <EmptyStateBody>{body}</EmptyStateBody>
    {action && (
      <EmptyStateFooter>
        <EmptyStateActions>{action}</EmptyStateActions>
      </EmptyStateFooter>
    )}
  </EmptyState>
);

/**
 * Renders a link to create a new device, styled as subtle content.
 * The link position and text are extracted from `text` using `[text]` markers.
 */
const CreateDeviceLink = ({ text, to }: { text: string; to: string }) => {
  const [before, linkText, after] = text.split(/[[\]]/);
  return (
    <SubtleContent>
      {before}
      <Link to={to} variant="link" isInline>
        {linkText}
      </Link>
      {after}
    </SubtleContent>
  );
};

/**
 * Wrapper for a tab's scrollable content area. Renders `children` when given,
 * or falls back to {@link NoDevicesFound} built from the `empty*` props.
 */
const TabContent = ({
  emptyTitle,
  emptyBody,
  emptyAction,
  intro,
  children,
}: {
  emptyTitle: React.ReactNode;
  emptyBody: React.ReactNode;
  emptyAction?: React.ReactNode;
  intro?: React.ReactNode;
  children?: React.ReactNode;
}) => (
  <NestedContent margin="myMd">
    <NestedContent margin="mxSm">
      {children ? (
        <>
          {intro}
          {children}
        </>
      ) : (
        <NoDevicesFound title={emptyTitle} body={emptyBody} action={emptyAction} />
      )}
    </NestedContent>
  </NestedContent>
);

/**
 * Returns the tab to activate when the modal opens.
 *
 * Resolution order, among the rendered tabs only:
 * 1. Explicit `initialTab` key.
 * 2. Tab that contains `selected`.
 * 3. First rendered tab.
 */
function getInitialTab(
  tabs: TabKey[],
  deviceLists: Record<TabKey, Storage.Device[]>,
  initialTab?: TabKey,
  selected?: Storage.Device,
): TabKey {
  if (initialTab && tabs.includes(initialTab)) return initialTab;

  if (selected) {
    const tab = tabs.find((key) => deviceLists[key].some((d) => d.sid === selected.sid));
    if (tab) return tab;
  }

  return tabs[0];
}

/**
 * Modal for selecting a storage device across three categories: disks,
 * software RAID devices, and LVM volume groups.
 *
 * Each category is a tab. Use {@link DeviceSelectorModalProps.tabs} to offer
 * only some of them, for example only disks where nothing else can be picked.
 *
 * The current device ({@link DeviceSelectorModalProps.selected}) is listed and
 * checked along with the other candidates, even when the user came to pick a
 * different one. Seeing it among its siblings lets users compare them side by
 * side, or make sure it is the device they had in mind, before changing it.
 *
 * The confirm button label reflects the state of the selection:
 *
 *   - "Add X" when there is no prior device and one is selected,
 *   - "Keep X" when the selection matches {@link
 *      DeviceSelectorModalProps.selected}; nothing changes, so it closes the
 *      modal like cancelling does,
 *   - "Change to X" when a different device is picked,
 *   - "Add" or "Change" when no device is selected (e.g. after switching to an
 *      empty tab).
 *
 * An optional side-effects alert is displayed near the confirm button when the
 * user switches to a different device. Both the alert and the "Select a device"
 * hint are live regions linked to the confirm button via `aria-describedby` so
 * assistive technologies announce changes.
 *
 * With `selectionMode="multiple"` the user picks any number of devices, from
 * any of the tabs. The selection is kept when switching tabs, nothing is
 * selected on the user's behalf, and the selection can be confirmed empty, so
 * the caller is handed an empty list exactly as if the user had unselected
 * every device. The confirm button is labelled "Accept", and the side effects
 * alert and the "Select a device" hint do not apply.
 */
export default function DeviceSelectorModal({
  selected,
  selectionMode = "single",
  tabs = TAB_KEYS,
  initialTab,
  onConfirm,
  onCancel,
  intro,
  disks = [],
  mdRaids = [],
  volumeGroups = [],
  sideEffects,
  tabIntros,
  emptyStateTitles,
  emptyStateBodies,
  newDeviceLinkTexts,
  autoSelectOnTabChange = true,
  ...popupProps
}: DeviceSelectorModalProps): React.ReactNode {
  const confirmHintId = useId();
  const isMultiple = selectionMode === "multiple";
  const previousDevices: Storage.Device[] = selected ? castArray(selected) : [];
  const previousDevice = previousDevices[0];
  const shownTabs = TAB_KEYS.filter((key) => tabs.includes(key));
  const tabLists: Record<TabKey, Storage.Device[]> = { disks, mdRaids, volumeGroups };
  const shownDevices = shownTabs.flatMap((key) => tabLists[key]);
  // Picking one device always leaves an answer, so the first one is selected
  // unless the caller says otherwise. Picking several starts from what the
  // caller already holds: anything else would be added behind the user's back
  // when confirming.
  const initialDevice = isMultiple ? previousDevice : (previousDevice ?? shownDevices[0]);
  const [selectedDevices, setSelectedDevices] = useState<Storage.Device[]>(
    isMultiple ? previousDevices : sift([initialDevice]),
  );
  const [activeTab, setActiveTab] = useState<TabKey>(() =>
    getInitialTab(shownTabs, tabLists, initialTab, initialDevice),
  );

  const currentDevice = selectedDevices[0];
  // Only a single choice can be kept: several devices are accepted as they are.
  const isKeeping =
    !isMultiple && currentDevice !== undefined && currentDevice.sid === previousDevice?.sid;
  const currentTab =
    currentDevice &&
    shownTabs.find((key) => tabLists[key].some((d) => d.sid === currentDevice.sid));
  const deviceSideEffectsAlert = !isMultiple && currentTab && sideEffects?.[currentTab];

  const deviceInInitialTab = selectedDevices.some((selectedDevice) =>
    tabLists[activeTab].some((d) => d.sid === selectedDevice.sid),
  );

  const onTabClick = (_, tabKey: TabKey) => {
    setActiveTab(tabKey);
    // The selection of several devices spans all the tabs, so it stays as it is.
    if (autoSelectOnTabChange && !isMultiple) {
      const device = tabLists[tabKey][0];
      setSelectedDevices(device ? [device] : []);
    }
  };

  const confirmLabel = (): string => {
    // TRANSLATORS: confirmation button of the dialog selecting several devices.
    if (isMultiple) return _("Accept");
    if (!currentDevice) return previousDevice ? _("Change") : _("Add");
    // TRANSLATORS: %s is replaced by a device label, e.g. "sda (512 GiB)"
    if (!previousDevice) return sprintf(_("Add %s"), deviceLabel(currentDevice));
    // TRANSLATORS: %s is replaced by a device label, e.g. "sda (512 GiB)"
    if (isKeeping) return sprintf(_("Keep %s"), deviceLabel(currentDevice));
    // TRANSLATORS: %s is replaced by a device label, e.g. "sda (512 GiB)"
    return sprintf(_("Change to %s"), deviceLabel(currentDevice));
  };

  const actions = (
    <Stack hasGutter>
      {!isMultiple && !currentDevice && (
        <HelperText id={confirmHintId} isLiveRegion>
          <HelperTextItem variant="warning">{_("Select a device")}</HelperTextItem>
        </HelperText>
      )}
      {currentDevice && currentDevice.sid !== previousDevice?.sid && deviceSideEffectsAlert && (
        <HelperText id={confirmHintId} isLiveRegion>
          <HelperTextItem>
            <Annotation icon="notifications_ative">{deviceSideEffectsAlert}</Annotation>
          </HelperTextItem>
        </HelperText>
      )}
      <Flex>
        <Popup.Confirm
          onClick={(event) => (isKeeping ? onCancel(event) : onConfirm(selectedDevices))}
          // Confirming no device at all is an answer when picking several.
          isAriaDisabled={!isMultiple && !currentDevice}
          aria-describedby={isMultiple ? undefined : confirmHintId}
        >
          {confirmLabel()}
        </Popup.Confirm>
        <Popup.Cancel onClick={onCancel} asLink />
      </Flex>
    </Stack>
  );

  const tabTitles: Record<TabKey, string> = {
    disks: _("Disks"),
    mdRaids: _("RAID"),
    volumeGroups: _("LVM"),
  };

  const tabContents: Record<TabKey, React.ReactNode> = {
    disks: (
      <TabContent
        emptyTitle={emptyStateTitles?.disks || _("No disks found")}
        emptyBody={emptyStateBodies?.disks || _("No disks are available for selection.")}
        intro={tabIntros?.disks}
      >
        {disks.length > 0 && (
          <DrivesTable
            devices={disks}
            selectedDevices={selectedDevices}
            onSelectionChange={setSelectedDevices}
            selectionMode={selectionMode}
          />
        )}
      </TabContent>
    ),
    mdRaids: (
      <TabContent
        emptyTitle={emptyStateTitles?.mdRaids || _("No RAID devices found")}
        emptyBody={
          emptyStateBodies?.mdRaids || _("No software RAID devices are available for selection.")
        }
        intro={tabIntros?.mdRaids}
      >
        {mdRaids.length > 0 && (
          <MdRaidsTable
            devices={mdRaids}
            selectedDevices={selectedDevices}
            onSelectionChange={setSelectedDevices}
            selectionMode={selectionMode}
          />
        )}
      </TabContent>
    ),
    volumeGroups: (
      <TabContent
        emptyTitle={emptyStateTitles?.volumeGroups || _("No LVM volume groups found")}
        emptyBody={
          emptyStateBodies?.volumeGroups || _("No LVM volume groups are available for selection.")
        }
        intro={tabIntros?.volumeGroups}
        emptyAction={
          newDeviceLinkTexts?.volumeGroups && (
            <Link to={STORAGE.volumeGroup.add}>{newDeviceLinkTexts.volumeGroups}</Link>
          )
        }
      >
        {volumeGroups.length > 0 && (
          <>
            {newDeviceLinkTexts?.volumeGroups && (
              <CreateDeviceLink
                text={sprintf("[%s]", newDeviceLinkTexts.volumeGroups)}
                to={STORAGE.volumeGroup.add}
              />
            )}
            <VolumeGroupsTable
              devices={volumeGroups}
              selectedDevices={selectedDevices}
              onSelectionChange={setSelectedDevices}
              selectionMode={selectionMode}
            />
          </>
        )}
      </TabContent>
    ),
  };

  const isSingleTab = shownTabs.length === 1;

  /* The description is about the tabs, so it only says something where there
     are tabs to talk about. */
  let description: string | undefined;
  if (shownTabs.length === TAB_KEYS.length) {
    description = _("Use the tabs to browse disks, RAID devices and LVM volume groups.");
  } else if (!isSingleTab) {
    description = _("Use the tabs to browse the available devices.");
  }

  return (
    <Popup
      isOpen
      variant="medium"
      description={description}
      elementToFocus={
        deviceInInitialTab ? `input[type=${isMultiple ? "checkbox" : "radio"}]:checked` : undefined
      }
      actions={actions}
      onClose={onCancel}
      {...popupProps}
      style={{ height: "70dvh" }}
    >
      <Stack hasGutter>
        {intro}
        {isSingleTab ? (
          tabContents[shownTabs[0]]
        ) : (
          <PageSection type="tabs">
            <Tabs
              activeKey={activeTab}
              onSelect={onTabClick}
              style={{
                position: "sticky",
                marginTop: "calc(var(--pf-t--global--spacer--sm) * -1)",
                top: "calc(var(--pf-t--global--spacer--sm) * -1)",
                zIndex: "var(--pf-t--global--z-index--md)",
                background: "var(--pf-t--global--background--color--primary--default)",
              }}
            >
              {shownTabs.map((key) => (
                <Tab key={key} eventKey={key} title={tabTitles[key]}>
                  {tabContents[key]}
                </Tab>
              ))}
            </Tabs>
          </PageSection>
        )}
      </Stack>
    </Popup>
  );
}
