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

import { get, patch, post, put } from "~/http";
import { TranslatedString } from "~/i18n";
import type { ConfigModel } from "~/model/storage/config-model";
import type { Config } from "~/model/config";
import type { Issue } from "~/model/issue";
import type { Proposal } from "~/model/proposal";
import type { Question } from "~/model/question";
import type { Status } from "~/model/status";
import type { System, LicenseContent } from "~/model/system";
import type { Action, L10nSystemConfig, DiscoverISCSIConfig } from "~/model/action";
import type { Scope } from "~/model/status";
import type { AxiosResponse } from "axios";

type Response = Promise<AxiosResponse>;

const getStatus = (): Promise<Status | null> => get("/api/status");

const getConfig = (): Promise<Config | null> => get("/api/config");

const getExtendedConfig = (): Promise<Config | null> => get("/api/extended_config");

const getSystem = (): Promise<System | null> => get("/api/system");

const getLicense = (id: string): Promise<LicenseContent> => get(`/api/licenses/${id}`);

const getProposal = (): Promise<Proposal | null> => get("/api/proposal");

const getIssues = (): Promise<Issue[]> => get("/api/issues");

const getQuestions = (): Promise<Question[]> => get("/api/questions");

const getStorageModel = (): Promise<ConfigModel.Config | null> => get("/api/private/storage_model");

const solveStorageModel = (model: ConfigModel.Config): Promise<ConfigModel.Config | null> => {
  const json = encodeURIComponent(JSON.stringify(model));
  return get(`/api/private/solve_storage_model?model=${json}`);
};

const putConfig = (config: Config): Response => put("/api/config", config);

/**
 * Validates a configuration against the schema on the server.
 *
 * @param config - the configuration to check
 * @throws if the configuration is not valid, the error contains the details
 */
const validateConfig = async (config: Config): Promise<void> => {
  await post("/api/private/profile/validate", { profile: JSON.stringify(config) });
};

/**
 * Evaluates a Jsonnet profile on the server.
 *
 * @param profile - the Jsonnet source code
 * @returns the resulting configuration
 */
const evaluateJsonnet = async (profile: string): Promise<Config> => {
  const { data } = await post("/api/private/profile/evaluate", { profile });
  // the server returns the JSON as a text, it might be already parsed
  return typeof data === "string" ? JSON.parse(data) : data;
};

const putStorageModel = (model: ConfigModel.Config) => put("/api/private/storage_model", model);

const patchConfig = (config: Config) => patch("/api/config", { update: config });

const patchQuestion = (question: Question): Response => {
  const {
    id,
    answer: { action, value },
  } = question;
  return patch(`/api/questions`, { answer: { id, action, value } });
};

/** @todo Inform the user when the action fails. */
const postAction = (action: Action) => post("/api/action", action).catch(console.error);

const configureL10nAction = (config: L10nSystemConfig) => postAction({ configureL10n: config });

const activateStorageAction = () => postAction({ activateStorage: null });

const probeAction = (only?: Scope[]) => postAction({ probe: { only } });

const discoverISCSIAction = (config: DiscoverISCSIConfig) => postAction({ discoverISCSI: config });

const startInstallation = () => postAction({ install: null });

const rebootAction = () => postAction({ finish: "reboot" });

const shutdownAction = () => postAction({ finish: "poweroff" });

type PasswordCheckResult = {
  success?: number;
  failure?: TranslatedString;
};

const passwordCheck = async (password: string): Promise<PasswordCheckResult> => {
  const response: AxiosResponse<PasswordCheckResult> = await post("/api/private/password_check", {
    password,
  });
  return response.data;
};

export {
  getStatus,
  getConfig,
  getExtendedConfig,
  getSystem,
  getLicense,
  getProposal,
  getIssues,
  getQuestions,
  getStorageModel,
  solveStorageModel,
  putConfig,
  evaluateJsonnet,
  validateConfig,
  putStorageModel,
  patchConfig,
  patchQuestion,
  configureL10nAction,
  activateStorageAction,
  probeAction,
  discoverISCSIAction,
  startInstallation,
  rebootAction,
  shutdownAction,
  passwordCheck,
  postAction,
};

export type { Response, PasswordCheckResult };
