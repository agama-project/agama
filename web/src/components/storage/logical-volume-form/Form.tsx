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

import React, { useMemo } from "react";
import { useParams, useNavigate } from "react-router";
import { ActionGroup, Alert, Form } from "@patternfly/react-core";
import { sprintf } from "sprintf-js";
import Page from "~/components/layout/Page";
import ResourceNotFound from "~/components/core/ResourceNotFound";
import NestedContent from "~/components/core/NestedContent";
import { withFrozenQuery } from "~/components/form/with-frozen-query";
import { useAppForm, mergeFormDefaults } from "~/hooks/form";
import { useFormSubmit } from "~/hooks/use-form-submit";
import {
  useConfigModel,
  useAddLogicalVolume,
  useEditLogicalVolume,
  useMoveMountPathToLogicalVolume,
} from "~/hooks/model/storage/config-model";
import configModel from "~/model/storage/config-model";
import { baseName } from "~/components/storage/utils";
import { STORAGE } from "~/routes/paths";
import { _ } from "~/i18n";

import MountPointField from "~/components/storage/shared/form/MountPointField";
import SizeFields from "~/components/storage/shared/form/SizeFields";
import FilesystemAdditionalFields from "~/components/storage/shared/form/FilesystemAdditionalFields";
import LogicalVolumeSourceFields from "./LogicalVolumeSourceFields";
import LogicalVolumeNameField from "./LogicalVolumeNameField";
import MountPointAssignment from "~/components/storage/shared/form/MountPointAssignment";
import {
  isReassigning,
  mountPointHolder,
} from "~/components/storage/shared/form/mount-point-holder";
import FilesystemFields from "./FilesystemFields";
import {
  useVolumeGroupConfig,
  useVolumeGroup,
  useUnusedLogicalVolumes,
  useInitialLogicalVolumeConfig,
  useUnusedMountPoints,
} from "./queries";
import {
  buildPayload,
  toFormValues,
  useSolvedSizes,
  lvNameFromMountPoint,
} from "./transformations";
import { validate } from "./validations";
import { defaultOptions, isReusingLogicalVolume } from "./fields";

import type { ConfigModel as ConfigModelType } from "~/model/storage/config-model";
import type { Storage as System } from "~/model/system";
import type { BreadcrumbProps } from "~/components/core/Breadcrumbs";

/**
 * Offers to discard the settings of what holds the mount point and assign it
 * to the logical volume the form configures, named as chosen in the form.
 *
 * @param target - The chosen existing logical volume, or an empty string for a
 *   new one.
 */
function assignLabel(mountPoint: string, target: string) {
  return isReusingLogicalVolume(target)
    ? sprintf(
        // TRANSLATORS: %1$s is a mount point, %2$s a logical volume (e.g. "data").
        _("Discard the current settings and assign %1$s to the logical volume %2$s"),
        mountPoint,
        baseName(target),
      )
    : sprintf(
        // TRANSLATORS: %s is a mount point. "this" tells the logical volume
        // being configured apart from what the mount point is assigned to now.
        _("Discard the current settings and assign %s to this new logical volume"),
        mountPoint,
      );
}

/**
 * Auto-fills the logical volume name from the committed mount point until the
 * user edits the name manually. Only applies when creating a new logical volume.
 *
 * @see ~/components/form/conventions.md (auto-fill pattern)
 */
function syncLvName(formApi): void {
  // Stop auto-filling once the user has manually edited the name.
  if (formApi.getFieldMeta("lvName")?.isDirty) return;
  // The name is only used when creating a new logical volume.
  if (isReusingLogicalVolume(formApi.getFieldValue("target"))) return;

  const mountPoint = formApi.getFieldValue("committedMountPoint");
  formApi.setFieldValue("lvName", lvNameFromMountPoint(mountPoint), {
    dontUpdateMeta: true,
    dontRunListeners: true,
  });
}

/**
 * Query data frozen on mount to protect the form from mid-interaction refetches.
 *
 * @see withFrozenQuery
 */
type LogicalVolumeFormContentQuery = {
  volumeGroupConfig: ConfigModelType.VolumeGroup;
  volumeGroup: System.Device | undefined;
  availableLogicalVolumes: System.Device[];
  initialLogicalVolume: ConfigModelType.LogicalVolume | null;
  unusedMountPoints: string[];
  config: ReturnType<typeof useConfigModel>;
};

/**
 * Aggregates the query hooks whose data feeds the form's defaultValues and
 * field options. Called at the wrapper level by withFrozenQuery.
 */
function useLogicalVolumeFormContentQuery(): LogicalVolumeFormContentQuery {
  return {
    // Guaranteed non-null by LogicalVolumeForm's pre-render guard.
    volumeGroupConfig: useVolumeGroupConfig() as ConfigModelType.VolumeGroup,
    volumeGroup: useVolumeGroup(),
    availableLogicalVolumes: useUnusedLogicalVolumes(),
    initialLogicalVolume: useInitialLogicalVolumeConfig(),
    unusedMountPoints: useUnusedMountPoints(),
    config: useConfigModel(),
  };
}

/**
 * Inner form for creating or editing a logical volume.
 *
 * Receives frozen query data as props via withFrozenQuery. Mutation hooks and
 * navigation are called internally and intentionally not frozen.
 */
function LogicalVolumeFormContent({
  volumeGroup,
  availableLogicalVolumes,
  initialLogicalVolume,
  unusedMountPoints,
  config,
}: LogicalVolumeFormContentQuery) {
  const { id, deviceName } = useParams();
  const volumeGroupIndex = Number(id);
  const navigate = useNavigate();
  const addLogicalVolume = useAddLogicalVolume();
  const editLogicalVolume = useEditLogicalVolume();
  const moveMountPathToLogicalVolume = useMoveMountPathToLogicalVolume();

  // Mount points already in use, excluding the current one when editing.
  const usedMountPoints = useMemo(() => {
    if (!config) return [];
    const allUsed = configModel.usedMountPaths(config);
    const currentMountPoint = initialLogicalVolume?.mountPath;
    return allUsed.filter((mp) => mp !== currentMountPoint);
  }, [config, initialLogicalVolume]);

  const { onSubmitAsync, AlertSubscribe, formSubmitHandler } = useFormSubmit<
    typeof defaultOptions.defaultValues
  >({
    scrollOnSuccess: false,
    onSubmit: async (values) => {
      const payload = buildPayload(values);

      try {
        if (isReassigning(values, usedMountPoints, config)) {
          moveMountPathToLogicalVolume(volumeGroupIndex, payload, initialLogicalVolume?.mountPath);
        } else if (initialLogicalVolume) {
          editLogicalVolume(volumeGroupIndex, initialLogicalVolume.mountPath, payload);
        } else {
          addLogicalVolume(volumeGroupIndex, payload);
        }

        navigate(-1);
        return { patched: true as const };
      } catch (error) {
        return { error: error instanceof Error ? error.message : String(error) };
      }
    },
  });

  const form = useAppForm({
    /* Arriving to reuse a logical volume that is already on the volume group
       starts the form with it chosen. Editing keeps what is stored, and a name
       that cannot be reused is ignored. */
    ...mergeFormDefaults(defaultOptions, {
      ...toFormValues(initialLogicalVolume),
      ...(!initialLogicalVolume && availableLogicalVolumes.some((lv) => lv.name === deviceName)
        ? { target: deviceName }
        : {}),
    }),
    validators: {
      onSubmitAsync: async (ctx) => {
        const fieldErrors = validate(ctx.value, usedMountPoints, config);
        if (fieldErrors) return fieldErrors;

        return onSubmitAsync(ctx, form);
      },
    },
    listeners: {
      // Initial auto-fill of the logical volume name from the mount point.
      onMount: ({ formApi }) => syncLvName(formApi),
    },
  });

  /* What the mount point is already assigned to, if anything, offering to
     assign it to the logical volume being configured. */
  const assignment = (
    <form.Subscribe
      selector={(s) => ({ mountPoint: s.values.committedMountPoint, target: s.values.target })}
    >
      {({ mountPoint, target }) => {
        const holder = mountPointHolder(config, usedMountPoints, mountPoint);
        return (
          holder && (
            <MountPointAssignment
              form={form}
              mountPoint={mountPoint}
              holder={holder}
              label={assignLabel(mountPoint, target)}
            />
          )
        );
      }}
    </form.Subscribe>
  );

  return (
    <form.AppForm>
      <Form onSubmit={formSubmitHandler(form)}>
        {/* Server error alert */}
        <form.Subscribe selector={(s) => s.errorMap.onSubmit?.form}>
          {(serverError) =>
            serverError && (
              <Alert isInline variant="danger" title={_("Logical volume could not be configured")}>
                {serverError}
              </Alert>
            )
          }
        </form.Subscribe>

        {/* Validation error alert, managed by useFormSubmit */}
        <AlertSubscribe form={form} />

        {/* Mount point */}
        <MountPointField form={form} suggestions={unusedMountPoints} />

        {/* Re-sync the logical volume name when the committed mount point changes.
         * Rendered without UI: it only registers the field listener. */}
        <form.AppField name="committedMountPoint" listeners={{ onChange: () => syncLvName(form) }}>
          {() => null}
        </form.AppField>

        {/* Logical volume source (only when the volume group already exists) */}
        <LogicalVolumeSourceFields
          form={form}
          volumeGroup={volumeGroup}
          availableLogicalVolumes={availableLogicalVolumes}
        />

        {/* With an existing volume group, the notice comes after the logical
            volume choice, which it names. */}
        {volumeGroup && assignment}

        {/* Logical volume name (only when creating a new logical volume) */}
        <form.Subscribe selector={(s) => s.values.target}>
          {(target) => !isReusingLogicalVolume(target) && <LogicalVolumeNameField form={form} />}
        </form.Subscribe>

        {/* With a new volume group there is no logical volume to choose: the
            notice comes after the name, so it is not placed right after the
            mount point, where moving on with Tab would skip it. */}
        {!volumeGroup && assignment}

        {/* Size (only when creating a new logical volume) */}
        <form.Subscribe selector={(s) => s.values.target}>
          {(target) =>
            !isReusingLogicalVolume(target) && (
              <SizeFields form={form} useSolvedSizes={useSolvedSizes} />
            )
          }
        </form.Subscribe>

        {/* Filesystem */}
        <FilesystemFields form={form} volumeGroup={volumeGroup} />

        {/* Filesystem additional settings (when checkbox is checked) */}
        <form.Subscribe selector={(s) => s.values.showMoreFilesystemSettings}>
          {(showMore) =>
            showMore && (
              <NestedContent margin="mxLg">
                <FilesystemAdditionalFields form={form} />
              </NestedContent>
            )
          }
        </form.Subscribe>

        <ActionGroup>
          <form.SubmitButton label={_("Accept")} />
          <form.CancelButton />
        </ActionGroup>
      </Form>
    </form.AppForm>
  );
}

/**
 * Memoized, refetch-protected wrapper around {@link LogicalVolumeFormContent}.
 */
const FrozenLogicalVolumeFormContent = withFrozenQuery(
  useLogicalVolumeFormContentQuery,
  LogicalVolumeFormContent,
);

/**
 * Page shell for the logical volume create/edit flow.
 *
 * Owns the breadcrumbs and the volume group null-check (Resource Not Found).
 */
export default function LogicalVolumeForm() {
  const volumeGroupConfig = useVolumeGroupConfig();

  const breadcrumbs: BreadcrumbProps[] = [
    // TRANSLATORS: breadcrumb label for the storage configuration section.
    { label: _("Storage"), path: STORAGE.root },
  ];

  if (volumeGroupConfig) {
    breadcrumbs.push(
      { label: volumeGroupConfig.name ?? volumeGroupConfig.vgName },
      // TRANSLATORS: breadcrumb label for the logical volume create/edit form.
      { label: _("Configure logical volume") },
    );
  } else {
    breadcrumbs.push({ label: _("Configure logical volume") });
  }

  return (
    <Page breadcrumbs={breadcrumbs}>
      <Page.Content>
        {volumeGroupConfig ? (
          <FrozenLogicalVolumeFormContent />
        ) : (
          <ResourceNotFound
            // TRANSLATORS: link text on the volume group not found page.
            linkText={_("Go to storage page")}
            linkPath={STORAGE.root}
          />
        )}
      </Page.Content>
    </Page>
  );
}
