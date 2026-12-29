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

import React from "react";
import { act, screen } from "@testing-library/react";
import { getAnnouncements, plainRender } from "~/test-utils";
import PasswordCheck from "./PasswordCheck";

const mockPasswordCheckFn = jest.fn();

jest.mock("~/api", () => ({
  ...jest.requireActual("~/api"),
  passwordCheck: (password) => mockPasswordCheckFn(password),
}));

describe("when the password is empty", () => {
  it("renders nothing", () => {
    const { container } = plainRender(<PasswordCheck id="password-check" password={""} />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("when the password is not valid", () => {
  beforeEach(() => {
    mockPasswordCheckFn.mockResolvedValueOnce({
      failure: "Shorter than 8 characters",
    });
  });

  it("informs the user", async () => {
    plainRender(<PasswordCheck id="password-check" password={"short"} />);
    await screen.findByText("Shorter than 8 characters");
  });
});

describe("when an invalid password is removed", () => {
  it("removes the warning", async () => {
    mockPasswordCheckFn.mockResolvedValueOnce({ failure: "Shorter than 8 characters" });
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);
    await screen.findByText("Shorter than 8 characters");

    rerender(<PasswordCheck id="password-check" password="" />);

    expect(screen.queryByText("Shorter than 8 characters")).toBeNull();
  });
});

describe("when the answer about an older password comes late", () => {
  it("ignores it", async () => {
    let answerLate: (result: object) => void;
    mockPasswordCheckFn.mockReturnValueOnce(new Promise((resolve) => (answerLate = resolve)));
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);

    mockPasswordCheckFn.mockResolvedValueOnce({ success: 90 });
    rerender(<PasswordCheck id="password-check" password="strong-password" />);
    await act(async () => answerLate({ failure: "Shorter than 8 characters" }));

    expect(screen.queryByText("Shorter than 8 characters")).toBeNull();
  });
});

describe("when the password is weak", () => {
  beforeEach(() => {
    mockPasswordCheckFn.mockResolvedValueOnce({
      success: 30,
    });
  });

  it("informs the user", async () => {
    plainRender(<PasswordCheck id="password-check" password={"weak-password"} />);
    await screen.findByText("The password is weak");
  });
});

describe("when the password has the lowest score", () => {
  it("informs the user that it is weak", async () => {
    mockPasswordCheckFn.mockResolvedValueOnce({ success: 0 });
    plainRender(<PasswordCheck id="password-check" password="rwrkrxtx" />);
    await screen.findByText("The password is weak");
  });
});

describe("when the password is strong", () => {
  beforeEach(() => {
    mockPasswordCheckFn.mockResolvedValueOnce({
      success: 90,
    });
  });

  it("renders nothing", async () => {
    const { container } = plainRender(
      <PasswordCheck id="password-check" password="strong-password" />,
    );
    await act(async () => {});

    expect(mockPasswordCheckFn).toHaveBeenCalledWith("strong-password");
    expect(container).toBeEmptyDOMElement();
  });
});

describe("announcements", () => {
  const wait = (ms: number) => act(() => jest.advanceTimersByTimeAsync(ms));

  beforeEach(() => {
    jest.useFakeTimers();
    mockPasswordCheckFn.mockReset();
    mockPasswordCheckFn.mockResolvedValue({ failure: "Shorter than 8 characters" });
  });

  afterEach(() => {
    jest.useRealTimers();
  });

  it("waits until the user stops typing", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="a" />);
    await wait(400);
    rerender(<PasswordCheck id="password-check" password="ab" />);
    await wait(400);
    expect(getAnnouncements()).toEqual([]);

    await wait(200);
    expect(getAnnouncements()).toEqual(["Shorter than 8 characters"]);
  });

  it("does not announce the problem of an older password while waiting for the answer", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);
    await wait(100);
    screen.getByText("Shorter than 8 characters");

    mockPasswordCheckFn.mockReturnValue(new Promise(() => {}));
    rerender(<PasswordCheck id="password-check" password="strong-password" />);
    await wait(600);

    expect(getAnnouncements()).toEqual([]);
  });

  it("does not repeat a warning that has not changed", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="a" />);
    await wait(600);
    const before = document.body.innerHTML;

    rerender(<PasswordCheck id="password-check" password="ab" />);
    await wait(600);

    expect(document.body.innerHTML).toEqual(before);
  });

  it("announces the new warning when it changes", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);
    await wait(600);

    mockPasswordCheckFn.mockResolvedValue({ success: 30 });
    rerender(<PasswordCheck id="password-check" password="weak-password" />);
    await wait(600);

    expect(getAnnouncements()).toEqual(["The password is weak"]);
  });

  it("tells when the problem is gone", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);
    await wait(600);

    mockPasswordCheckFn.mockResolvedValue({ success: 90 });
    rerender(<PasswordCheck id="password-check" password="strong-password" />);
    await wait(600);

    expect(getAnnouncements()).toEqual(["The password is acceptable now"]);
  });

  it("says nothing when the password is removed after a problem", async () => {
    const { rerender } = plainRender(<PasswordCheck id="password-check" password="short" />);
    await wait(600);

    rerender(<PasswordCheck id="password-check" password="" />);
    await wait(600);

    // Still the previous message: nothing replaced it.
    expect(getAnnouncements()).toEqual(["Shorter than 8 characters"]);
  });

  it("says nothing about a strong password", async () => {
    mockPasswordCheckFn.mockResolvedValue({ success: 90 });
    plainRender(<PasswordCheck id="password-check" password="strong-password" />);
    await wait(600);

    expect(mockPasswordCheckFn).toHaveBeenCalledWith("strong-password");
    expect(getAnnouncements()).toEqual([]);
  });
});
