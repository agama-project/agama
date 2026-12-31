/*
 * Copyright (c) [2022-2024] SUSE LLC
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

/* eslint-disable i18next/no-literal-string */

/**
 * A module for providing utility functions for testing
 *
 * @module test-utils
 */

import React from "react";
import { MemoryRouter, useParams } from "react-router";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import userEvent from "@testing-library/user-event";
import { act, render, renderHook, within } from "@testing-library/react";
import { isObject, noop } from "radashi";
import { createClient } from "~/client/index";
import { TerminalProvider } from "~/context/terminal";
import { AppearanceProvider } from "~/context/appearance";
import { AnnouncerProvider } from "~/context/announcer";
import { DummyWSClient } from "~/client/ws";
import { Status } from "~/model/status";
import { Question } from "~/model/question";
import type { Product, System } from "~/model/system";
import type { Config as ProductConfig } from "~/model/config/product";

/**
 * Internal mock for manipulating routes, using ["/"] by default
 */
const initialRoutes = jest.fn().mockReturnValue(["/"]);

/**
 * Internal mock for manipulating params
 */
let paramsMock: ReturnType<typeof useParams> = {};

/**
 * Allows checking when react-router-dom navigate function  was
 * called with certain path
 *
 * @example
 *   expect(mockNavigateFn).toHaveBeenCalledWith("/")
 */
const mockNavigateFn = jest.fn();

/**
 * Allows checking when the useRevalidator function has been called
 *
 * @example
 *   expect(mockUseRevalidator).toHaveBeenCalled()
 */
const mockUseRevalidator = jest.fn();

/**
 * Allows manipulating MemoryRouter routes for testing purpose
 *
 * NOTE: on purpose, it will take effect only once.
 *
 * @example
 *   mockRoutes("/products", "/storage");
 *
 * @param {...string} routes
 */
const mockRoutes = (...routes) => initialRoutes.mockReturnValueOnce(routes);

/**
 * Removes the mocked routes.
 */
const unmockRoutes = () => initialRoutes.mockReset();

/**
 * Allows mocking useParams react-router-dom hook for testing purpose
 *
 * @example
 *   mockParams({ id: "vda" });
 */
const mockParams = (params: ReturnType<typeof useParams>) => (paramsMock = params);

/**
 * Allows mocking the error returned by useRouteError for testing error boundaries
 *
 * @example
 *   mockRouteError(new Error("Something exploded"));
 *   mockRouteError({ __isRouteError: true, status: 404, statusText: "Not Found", data: null });
 */
const mockRouteErrorFn = jest.fn();
const mockRouteError = (error: unknown) => mockRouteErrorFn.mockReturnValue(error);

// Centralize the react-router mock here
jest.mock("react-router", () => ({
  ...jest.requireActual("react-router"),
  useHref: (to) => to,
  useNavigate: () => mockNavigateFn,
  useMatches: () => [],
  useParams: () => paramsMock,
  Navigate: ({ to: route }) => <>Navigating to {route}</>,
  Outlet: () => <>Outlet Content</>,
  useRevalidator: () => mockUseRevalidator,
  useLinkClickHandler:
    (to, options) => (event: React.MouseEvent<HTMLAnchorElement, MouseEvent>) => {
      event.preventDefault();
      mockNavigateFn(to, options);
    },
  useRouteError: () => mockRouteErrorFn(),
  isRouteErrorResponse: (e: unknown) => e instanceof Object && "__isRouteError" in e,
}));

/**
 * Internal mock for manipulating progresses
 */
const progressesMock = jest.fn().mockReturnValue([]);

/**
 * Internal mock for manipulating stage
 */
const stageMock = jest.fn().mockReturnValue("configuring");

/**
 * Internal mock for manipulating tasks
 */
const tasksMock = jest.fn().mockReturnValue([]);

/**
 * Allows mocking useStatus#progresses for testing purpose
 *
 * @example
 *   mockProgresses(
 *     [
 *       {
 *         "scope": "software",
 *         "size": 3,
 *         "steps": [
 *             "Updating the list of repositories",
 *             "Refreshing metadata from the repositories",
 *             "Calculating the software proposal"
 *         ],
 *         "step": "Refreshing metadata from the repositories",
 *         "index": 2
 *       }
 *     ]
 *  )
 */
const mockProgresses = (progresses: Status["progresses"]) =>
  progressesMock.mockReturnValue(progresses);

/**
 * Allows mocking useStatus#stage for testing purpose
 *
 * @example
 *   mockStage("configuring");
 */
const mockStage = (stage: Status["stage"]) => stageMock.mockReturnValue(stage);

/**
 * Allows mocking useStatus#tasks for testing purpose
 *
 * @example
 *   mockTasks([{ id: 1, name: "software-proposal", description: "Calculating...", scope: "software" }]);
 */
const mockTasks = (tasks: Status["tasks"]) => tasksMock.mockReturnValue(tasks);

jest.mock("~/hooks/model/status", () => ({
  useStatus: () => ({
    progresses: progressesMock(),
    stage: stageMock(),
    tasks: tasksMock(),
  }),
  // No-op: nothing in tests emits the events it would subscribe to.
  useStatusChanges: () => {},
}));

/**
 * Internal mock for manipulating product info
 */
const mockUseProductInfo: jest.Mock<Product> = jest.fn().mockReturnValue({
  id: "Tumbleweed",
  name: "openSUSE Tumbleweed",
  icon: "tumbleweed.svg",
  description: "Tumbleweed description...",
  registration: false,
});

const mockUseProduct = jest.fn().mockReturnValue(null);
const mockUseExtendedProduct = jest.fn().mockReturnValue(null);

/**
 * Allows mocking useProductInfo for testing purpose
 *
 * @example
 *   mockProductInfo({
 *     id: "Tumbleweed",
 *     name: "openSUSE Tumbleweed",
 *     icon: "tumbleweed.svg",
 *     description: "Tumbleweed description...",
 *     registration: false,
 *   })
 */
const mockProduct = (product: Product) => mockUseProductInfo.mockReturnValue(product);

/**
 * Allows mocking useProduct and useExtendedProduct for testing purpose.
 *
 * By default, both hooks are mocked to return the same value. Use
 * `mockExtendedProductConfig` if a test needs the extended (computed)
 * configuration to differ from the plain, user-set one (e.g., to simulate a
 * value coming from a boot argument such as `inst.register_url`).
 */
const mockProductConfig = (product: ProductConfig | null) => {
  mockUseProduct.mockReturnValue(product);
  mockUseExtendedProduct.mockReturnValue(product);
};

/**
 * Allows mocking useExtendedProduct independently of useProduct.
 */
const mockExtendedProductConfig = (product: ProductConfig | null) =>
  mockUseExtendedProduct.mockReturnValue(product);

jest.mock("~/hooks/model/config/product", () => ({
  useProductInfo: () => mockUseProductInfo(),
  useProduct: () => mockUseProduct(),
  useExtendedProduct: () => mockUseExtendedProduct(),
}));

/**
 * Internal mock for manipulating the system query (useSystem)
 */
const mockUseSystemFn: jest.Mock<System> = jest.fn().mockReturnValue({
  products: [],
  l10n: { locales: [], keymaps: [] },
});

/** Recursively optional version of a type, handy for partial test fixtures. */
type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends Array<infer U> ? Array<DeepPartial<U>> : DeepPartial<T[K]>;
};

/**
 * Allows mocking useSystem for testing purpose.
 *
 * It returns a minimal, empty system by default so components present on every
 * page (e.g. the header localization selector) do not suspend in tests that do
 * not provide system data. Override it when a test needs specific data, passing
 * only the fields under test.
 *
 * @example
 *   mockSystem({ products: [tumbleweed], l10n: { locales, keymaps } });
 */
const mockSystem = (system: DeepPartial<System>) =>
  mockUseSystemFn.mockReturnValue(system as System);

jest.mock("~/hooks/model/system", () => ({
  ...jest.requireActual("~/hooks/model/system"),
  useSystem: () => mockUseSystemFn(),
}));

/**
 * Internal mock for manipulating installer L10n
 */
const mockChangeUIKeymap = jest.fn().mockResolvedValue(true);
const mockChangeUILanguage = jest.fn().mockResolvedValue(true);

const mockUseInstallerL10n = jest.fn().mockReturnValue({
  keymap: "us",
  language: "en-US",
  changeKeymap: mockChangeUIKeymap,
  changeLanguage: mockChangeUILanguage,
});

/**
 * Allows mocking useInstallerL10n for testing purpose.
 * Merges with current mock values, so you only need to override what changes.
 *
 * @example
 *   mockL10n({ language: "de-DE" })
 */
const mockL10n = (l10n: {
  keymap?: string;
  language?: string;
  changeKeymap?: jest.Mock;
  changeLanguage?: jest.Mock;
  changeL10n?: jest.Mock;
}) => {
  const current = mockUseInstallerL10n.getMockImplementation()?.() || mockUseInstallerL10n();
  mockUseInstallerL10n.mockReturnValue({ ...current, ...l10n });
};

jest.mock("~/context/installerL10n", () => ({
  ...jest.requireActual("~/context/installerL10n"),
  useInstallerL10n: () => mockUseInstallerL10n(),
}));

/**
 * Internal mock for manipulating questions
 */
const mockUseQuestions: jest.Mock<Question[]> = jest.fn().mockReturnValue([]);

/**
 * Allows mocking useQuestions for testing purpose
 *
 * @example
 *   mockProductInfo([{
 *     id: 1,
 *     class: "generic",
 *     text: "Do you write unit tests?",
 *     field: { type: FieldType.None },
 *     actions: [
 *       { id: "always", label: "Always" },
 *       { id: "sometimes", label: "Sometimes" },
 *       { id: "never", label: "Never" },
 *     ],
 *     defaultAction: "sometimes",
 *   }])
 */
const mockQuestions = (questions: Question[]) => mockUseQuestions.mockReturnValue(questions);

jest.mock("~/hooks/model/question", () => ({
  ...jest.requireActual("~/hooks/model/question"),
  useQuestions: () => mockUseQuestions(),
}));

/**
 * Loads actual UI translation files for testing.
 *
 * Extracts the language code from the locale and loads the corresponding PO
 * file.
 *
 * @param locale - RFC 5646 language tag (e.g., "de-DE", "es-ES") or language
 *   code (e.g., "de", "es")
 *
 * @example
 *   await loadTranslations("de-DE");
 *   await loadTranslations("es");
 */
const loadTranslations = async (locale: string) => {
  const [language] = locale.split("-");

  try {
    const agama = await import("~/agama");
    const po = await import(`~/po/po.${language}.js`);
    agama.default.locale(po.default);
  } catch (error) {
    console.error(
      `Failed to load translations for locale "${locale}" (language: ${language}):`,
      error,
    );
  }
};

const Providers = ({ children }) => {
  const ws = new DummyWSClient();
  const client = createClient(new URL("https://localhost"), ws);

  if (!client.onConnect) {
    client.onConnect = noop;
  }

  // FIXME: workaround to fix the tests. We should inject
  // the client instead of mocking `createClient`.
  if (!client.onClose) {
    client.onClose = noop;
  }

  return (
    <AppearanceProvider>
      <AnnouncerProvider>
        <TerminalProvider>{children}</TerminalProvider>
      </AnnouncerProvider>
    </AppearanceProvider>
  );
};

/**
 * Wrapper around react-testing-library#render for rendering components within
 * installer providers.
 *
 * @see #plainRender for rendering without installer providers
 */
const installerRender = (ui: React.ReactNode, options = {}) => {
  const queryClient = new QueryClient({});
  const { userEventOptions } = options as {
    userEventOptions?: Parameters<typeof userEvent.setup>[0];
  };

  const Wrapper = ({ children }) => (
    <QueryClientProvider client={queryClient}>
      <Providers>
        <MemoryRouter initialEntries={initialRoutes()}>{children}</MemoryRouter>
      </Providers>
    </QueryClientProvider>
  );

  return {
    user: userEvent.setup(userEventOptions),
    ...render(ui, { wrapper: Wrapper, ...options }),
  };
};

/**
 * Wrapper around react-testing-library#renderHook for testing custom Tanstack Query based hooks
 */
const installerRenderHook: typeof renderHook = (hook, options) => {
  const queryClient = new QueryClient({});

  return renderHook(hook, {
    ...options,
    wrapper: ({ children }) => (
      <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
    ),
  });
};

/**
 * Wrapper around react-testing-library#render for rendering components without
 * installer providers.
 *
 * @see #installerRender for using installer providers
 *
 * @note Rendering a page brings its whole shell along, and the header includes
 * elements that read installer data and navigate, like the localization
 * selector or the installer options. Render a page with #installerRender, or
 * mock those parts away.
 */
const plainRender = (ui, options = {}) => {
  const queryClient = new QueryClient({});
  const { userEventOptions } = options as {
    userEventOptions?: Parameters<typeof userEvent.setup>[0];
  };

  const Wrapper = ({ children }) => (
    <QueryClientProvider client={queryClient}>
      <AppearanceProvider>
        <AnnouncerProvider>
          <TerminalProvider>{children}</TerminalProvider>
        </AnnouncerProvider>
      </AppearanceProvider>
    </QueryClientProvider>
  );
  return {
    user: userEvent.setup(userEventOptions),
    ...render(ui, { wrapper: Wrapper, ...options }),
  };
};

/**
 * Creates a function to register callbacks
 *
 * It can be useful to mock functions that might receive a callback that you can
 * execute on-demand during the test.
 *
 * @return a tuple with the mocked function and the list of callbacks.
 */
const createCallbackMock = (): [(callback: Function) => () => void, Array<(arg0) => void>] => {
  const callbacks = [];
  const on = (callback: Function) => {
    callbacks.push(callback);
    return () => {
      const position = callbacks.indexOf(callback);
      if (position > -1) callbacks.splice(position, 1);
    };
  };
  return [on, callbacks];
};

/**
 * Helper for clearing window.localStorage and setting an initial state if needed.
 *
 * @param [initialState] - a collection of keys/values as
 *   expected by {@link https://developer.mozilla.org/en-US/docs/Web/API/Storage/setItem Web Storage API setItem method}
 */
const resetLocalStorage = (initialState?: { [key: string]: string }) => {
  window.localStorage.clear();

  if (!isObject(initialState)) return;

  Object.entries(initialState).forEach(([key, value]) => {
    window.localStorage.setItem(key, value);
  });
};

/**
 * Extracts all cell values from a specific column in an HTML table,
 * based on the column's `data-label` attribute.
 *
 * Skips the header row and returns trimmed text content for each matching cell.
 *
 * @param table - The `<table>` element to extract data from.
 * @param columnName - The value of the `data-label` attribute identifying the column (e.g., "Device", "Size").
 * @returns An array of strings containing the text content of each cell in the specified column.
 *
 * @example
 * ```ts
 * const table = screen.getByRole("table");
 * const deviceNames = getColumnValues(table, "Device");
 * expect(deviceNames).toEqual(["/dev/sda", "/dev/sdb", "/dev/sdc"]);
 * ```
 */
const getColumnValues = (table: HTMLElement | HTMLTableElement, columnName: string) =>
  within(table)
    .getAllByRole("row")
    .slice(1) // Skip header
    .map((row) => row.querySelector(`[data-label="${columnName}"]`)?.textContent?.trim());

/**
 * Returns the non-empty messages currently held by ARIA live regions.
 *
 * Use it to assert screen reader announcements without coupling the test to
 * the announcer markup.
 *
 * @example
 * ```ts
 * await user.click(removeButton);
 * expect(getAnnouncements()).toContain("alpha removed.");
 * ```
 */
const getAnnouncements = (): string[] =>
  Array.from(document.body.querySelectorAll("[aria-live]"))
    .map((node) => node.textContent)
    .filter((text) => text !== "");

/**
 * Waits for the messages just sent to reach the live regions.
 *
 * Only needed when nothing else is awaited after sending them, as with a
 * `rerender`: user events already wait. Use it also before checking that
 * nothing was announced.
 *
 * @example
 * ```ts
 * rerender(<Summary />);
 * await waitForAnnouncements();
 * expect(getAnnouncements()).toEqual([]);
 * ```
 */
const waitForAnnouncements = () => act(() => new Promise((resolve) => setTimeout(resolve)));

/**
 * Text query options that leave ARIA live regions out of the search.
 *
 * Use it when the same text is both shown and announced, so a query matches
 * only what is on the page.
 *
 * @example
 * ```ts
 * screen.getByText('"/home" is already assigned to vda2', outsideLiveRegions);
 * ```
 */
const outsideLiveRegions = { ignore: "[aria-live], script, style" };

/**
 * Sets the index of the current entry in the browser's Navigation API history,
 * which jsdom does not provide. An index above 0 means there is an earlier
 * page to go back to; `undefined` removes the API, as in browsers without it.
 *
 * @example
 * ```ts
 * mockHistoryIndex(1);
 * afterEach(() => mockHistoryIndex(undefined));
 * ```
 */
const mockHistoryIndex = (index: number | undefined) => {
  if (index === undefined) {
    delete (window as { navigation?: unknown }).navigation;
    return;
  }

  Object.defineProperty(window, "navigation", {
    value: { currentEntry: { index } },
    configurable: true,
  });
};

export {
  plainRender,
  mockHistoryIndex,
  installerRender,
  installerRenderHook,
  createCallbackMock,
  mockNavigateFn,
  mockParams,
  mockRoutes,
  unmockRoutes,
  mockRouteError,
  mockUseRevalidator,
  resetLocalStorage,
  getColumnValues,
  getAnnouncements,
  waitForAnnouncements,
  outsideLiveRegions,
  mockProgresses,
  mockStage,
  mockTasks,
  mockProduct,
  mockProductConfig,
  mockExtendedProductConfig,
  mockSystem,
  mockL10n,
  loadTranslations,
  mockQuestions,
};
