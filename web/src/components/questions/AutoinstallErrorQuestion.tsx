import React, { useMemo } from "react";
import { Alert, Content, List, ListItem, Stack } from "@patternfly/react-core";
import { Icon } from "~/components/layout";
import ExpandableTechnicalSection from "~/components/questions/ExpandableTechnicalSection";
import QuestionDialog from "~/components/questions/QuestionDialog";
import { _ } from "~/i18n";
import type { AnswerCallback, Question } from "~/model/question";

interface PendingIssue {
  class: string;
  description: string;
  details?: string;
}

export default function AutoinstallErrorQuestion({
  question,
  answerCallback,
}: {
  question: Question;
  answerCallback: AnswerCallback;
}): React.ReactNode {
  const issues: PendingIssue[] = useMemo(() => {
    if (!question.data?.issues) return [];
    try {
      const parsed = JSON.parse(question.data.issues);
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }, [question.data?.issues]);

  const rawDetails = question.data?.details || question.data?.error;

  return (
    <QuestionDialog
      question={question}
      answerCallback={answerCallback}
      title={question.text}
      titleIconVariant={() => <Icon name="error" />}
      variant="medium"
    >
      <Stack hasGutter>
        <Alert
          variant="danger"
          isInline
          title={_("Installation could not be started due to pending issues.")}
        />

        {/* Structured rendering if JSON issues are present */}
        {issues.length > 0 ? (
          <List isPlain>
            {issues.map((issue, idx) => (
              <ListItem key={idx}>
                <strong>{issue.description}</strong>
                {issue.details && (
                  <Content
                    component="small"
                    className="pf-v6-u-color-200"
                    style={{ display: "block" }}
                  >
                    {issue.details}
                  </Content>
                )}
              </ListItem>
            ))}
          </List>
        ) : (
          /* Fallback to raw text if no JSON issues */
          rawDetails && <Content style={{ whiteSpace: "pre-line" }}>{rawDetails}</Content>
        )}

        {/* Optional: provide collapsible raw error details */}
        {question.data?.error && issues.length > 0 && (
          <ExpandableTechnicalSection text={question.data.error} />
        )}
      </Stack>
    </QuestionDialog>
  );
}
