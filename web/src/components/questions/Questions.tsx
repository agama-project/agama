/*
 * Copyright (c) [2022-2026] SUSE LLC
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
import GenericQuestion from "~/components/questions/GenericQuestion";
import QuestionWithPassword from "~/components/questions/QuestionWithPassword";
import LuksActivationQuestion from "~/components/questions/LuksActivationQuestion";
import PackageErrorQuestion from "~/components/questions/PackageErrorQuestion";
import UnsupportedAutoYaST from "~/components/questions/UnsupportedAutoYaST";
import RegistrationCertificateQuestion from "~/components/questions/RegistrationCertificateQuestion";
import LoadConfigRetryQuestion from "~/components/questions/LoadConfigRetryQuestion";
import StorageCommitErrorQuestion from "~/components/questions/StorageCommitErrorQuestion";
import AutoinstallErrorQuestion from "~/components/questions/AutoinstallErrorQuestion";
import { useQuestions, useQuestionsChanges } from "~/hooks/model/question";
import { patchQuestion } from "~/api";
import { FieldType } from "~/model/question";
import type { AnswerCallback } from "~/model/question";

export default function Questions(): React.ReactNode {
  useQuestionsChanges();
  const allQuestions = useQuestions();

  const pendingQuestions = allQuestions.filter((q) => !q.answer);
  if (pendingQuestions.length === 0) return null;

  const answerQuestion: AnswerCallback = async (answeredQuestion) =>
    await patchQuestion(answeredQuestion);

  // Renders the first pending question
  const [currentQuestion] = pendingQuestions;

  let QuestionComponent = GenericQuestion;

  const questionClass = currentQuestion.class;

  // show specialized popup for question which need password
  if (currentQuestion.field.type === FieldType.Password) {
    QuestionComponent = QuestionWithPassword;
  }

  // show specialized popup for luks activation question
  // more can follow as it will be needed
  if (questionClass === "luksActivation") {
    QuestionComponent = LuksActivationQuestion;
  }

  if (questionClass === "autoyastUnsupported") {
    QuestionComponent = UnsupportedAutoYaST;
  }

  // special popup for package errors (libzypp callbacks)
  if (questionClass === "packageInstallError" || questionClass === "packageProvideError") {
    QuestionComponent = PackageErrorQuestion;
  }

  // special popup for self signed registration certificate
  if (questionClass === "selfSignedRegCert") {
    QuestionComponent = RegistrationCertificateQuestion;
  }

  // special popup for self signed registration certificate
  if (questionClass === "loadConfigError") {
    QuestionComponent = LoadConfigRetryQuestion;
  }

  // special popup for storage commit errors
  if (questionClass === "storageCommitError") {
    QuestionComponent = StorageCommitErrorQuestion;
  }

  // special popup for displaying pending issues blocking start of auto-installation
  if (questionClass === "autoinstallError") {
    QuestionComponent = AutoinstallErrorQuestion;
  }

  return <QuestionComponent question={currentQuestion} answerCallback={answerQuestion} />;
}
