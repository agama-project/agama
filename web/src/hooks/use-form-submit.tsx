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

import React, { useEffect, useRef } from "react";
import { Alert } from "@patternfly/react-core";
import { _, N_ } from "~/i18n";

// Strings reserved for the translation freeze (unsaved-changes guard).
// eslint-disable-next-line @typescript-eslint/no-unused-vars
const FUTURE_TRANSLATIONS = {
  title: N_("Unsaved changes"),
  message: N_("There are unsaved changes. If you leave now, your changes will be lost."),
  keepEditing: N_("Keep editing"),
  discardChanges: N_("Discard changes"),
};

// Minimal interface describing the form instance methods and state that
// useFormSubmit actually uses.
type FormInstance = {
  setErrorMap: (errorMap: Record<string, unknown>) => void;
  handleSubmit: () => Promise<void>;
  state: { isSubmitSuccessful: boolean };
  Subscribe: <TSelected>(props: {
    selector: (state: { isDirty: boolean; isValid: boolean }) => TSelected;
    children: (selected: TSelected) => React.ReactNode;
  }) => React.ReactNode;
};

type FieldMeta = Record<string, { isDefaultValue?: boolean }>;

/**
 * Result returned by the onSubmit callback.
 *
 * - `{ patched: true }`: the config is updated
 * - `{ noChanges: true }`: the submit succeeds but there is nothing to change
 * - `{ error: string }`: a server or API error happens
 */
export type SubmitResult = { patched: true } | { noChanges: true } | { error: string };

type OnSubmitAsyncCtx<TValues> = {
  value: TValues;
  formApi: { state: { fieldMeta: FieldMeta } };
};

type Options<TValues> = {
  /**
   * Business logic for the submit.
   *
   * Called after field validators have already passed (the caller composes
   * this into useAppForm's validators.onSubmitAsync after running validate()).
   * Responsible for building the patch and calling the API. Should NOT perform
   * field validation nor leave the page: that belongs to `onSuccess`.
   */
  onSubmit: (values: TValues, fieldMeta: FieldMeta) => Promise<SubmitResult>;

  /**
   * Called once the form finishes a submit without errors, including one with
   * nothing to change. The place to leave the page.
   */
  onSuccess?: () => void;

  /** Alert title shown when form has validation errors. Defaults to a generic message. */
  errorTitle?: string;
};

/**
 * Scrolls its content into view once, when it first appears.
 *
 * Wraps the post-submit alert so the page moves to the alert itself instead of
 * jumping to the very top. On pages with content above the form (e.g. an intro),
 * scrolling to the top can leave the alert below the fold on small viewports.
 */
function ScrollIntoView({ children }: React.PropsWithChildren) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // Defer to the next tick so the alert is laid out before scrolling. The
    // scroll is a progressive enhancement, so scrollIntoView is optional-chained
    // to stay a safe no-op where it is unavailable.
    const id = window.setTimeout(() => {
      ref.current?.scrollIntoView?.({ block: "start", behavior: "smooth" });
    }, 0);
    return () => window.clearTimeout(id);
  }, []);

  return <div ref={ref}>{children}</div>;
}

/**
 * Hook that encapsulates the submit lifecycle of a form.
 *
 * The caller provides the business logic in `onSubmit` and, optionally, what
 * to do after a submit without errors in `onSuccess`. The hook returns:
 *
 *  - `onSubmitAsync` to compose into useAppForm's validators.onSubmitAsync. It
 *    turns an `{ error }` result into a form-level error.
 *  - `AlertSubscribe`, a component that renders the validation error alert;
 *    receives the form as a prop.
 *  - `formSubmitHandler`, a factory that returns the onSubmit handler for
 *    <Form>; receives the form.
 *
 * useFormSubmit is initialized BEFORE useAppForm so that onSubmitAsync can be
 * passed directly into useAppForm's validators option without mutation. The
 * form instance does not exist yet when the hook runs, so AlertSubscribe and
 * formSubmitHandler receive it at render or call time instead.
 *
 * @example
 * ```tsx
 * // 1. Initialize useFormSubmit first
 * const goBack = useGoBack();
 * const { onSubmitAsync, AlertSubscribe, formSubmitHandler } = useFormSubmit({
 *   onSubmit: async (values, fieldMeta) => {
 *     const patch = buildPatch(values, fieldMeta);
 *     if (!patch) return { noChanges: true };
 *     return updateConfig(patch)
 *       .then(() => ({ patched: true as const }))
 *       .catch(({ message }) => ({ error: message }));
 *   },
 *   onSuccess: goBack,
 * });
 *
 * // 2. Pass onSubmitAsync into useAppForm validators
 * const form = useAppForm({
 *   ...defaultOptions,
 *   defaultValues: buildFormValues(data),
 *   validators: {
 *     onSubmitAsync: async (ctx) => {
 *       const fieldErrors = validate(ctx.value); // field validation first
 *       if (fieldErrors) return fieldErrors;
 *       return onSubmitAsync(ctx, form);          // business logic second
 *     },
 *   },
 * });
 *
 * // 3. Use AlertSubscribe and formSubmitHandler in JSX
 * return (
 *   <form.AppForm>
 *     <Form onSubmit={formSubmitHandler(form)}>
 *       <AlertSubscribe form={form} />
 *       ...
 *     </Form>
 *   </form.AppForm>
 * );
 * ```
 */
export function useFormSubmit<TValues>({
  onSubmit,
  onSuccess,
  errorTitle = _("Fix the errors below and try again"),
}: Options<TValues>) {
  /**
   * Whether the user tried to submit, so the validation error alert can show.
   * A ref, not state, to avoid extra re-renders from inside form.Subscribe.
   */
  const submitAttempted = useRef(false);

  /**
   * Previous dirty state, to detect clean to dirty transitions. The error
   * alert hides when the user starts editing a form that was clean when
   * submitted.
   */
  const previousIsDirty = useRef(false);

  /**
   * To be composed into useAppForm's validators.onSubmitAsync.
   *
   * Runs the caller's business logic and returns a server error, if any, as a
   * form-level error.
   *
   * The second argument is unused. Callers still pass the form: referring to
   * the form inside its own useAppForm options makes TypeScript type it as
   * `any`, and some storage forms depend on that to type-check against the
   * shared storage fields. It goes away once those field types are fixed.
   */
  const onSubmitAsync = async (
    { value, formApi }: OnSubmitAsyncCtx<TValues>,
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    form: FormInstance,
  ) => {
    submitAttempted.current = false;

    const result = await onSubmit(value, formApi.state.fieldMeta);

    if ("error" in result) {
      return { form: result.error };
    }

    return undefined;
  };

  /**
   * Renders the validation error alert after a submit attempt.
   *
   * Subscribes to isDirty and isValid. The alert scrolls itself into view when
   * it appears (see ScrollIntoView) and hides on a clean to dirty transition.
   */
  function AlertSubscribe({ form }: { form: FormInstance }) {
    return (
      <form.Subscribe selector={(s) => ({ isDirty: s.isDirty, isValid: s.isValid })}>
        {({ isDirty, isValid }) => {
          if (!previousIsDirty.current && isDirty) {
            submitAttempted.current = false;
          }
          previousIsDirty.current = isDirty;

          if (submitAttempted.current && !isValid) {
            return (
              <ScrollIntoView>
                <Alert isInline variant="danger" title={errorTitle} />
              </ScrollIntoView>
            );
          }
        }}
      </form.Subscribe>
    );
  }

  /**
   * Returns an onSubmit handler for the <Form> element.
   *
   * Clears previous server errors, sets the flag checked by AlertSubscribe,
   * triggers TanStack Form submission and calls `onSuccess` once it ends
   * without errors.
   *
   * Receives the form instance at call time since it is created after this hook.
   */
  function formSubmitHandler(form: FormInstance) {
    return async (e: React.FormEvent) => {
      e.preventDefault();
      form.setErrorMap({ onSubmit: { fields: {} } });
      submitAttempted.current = true;
      await form.handleSubmit();
      if (form.state.isSubmitSuccessful) onSuccess?.();
    };
  }

  return { onSubmitAsync, AlertSubscribe, formSubmitHandler };
}
