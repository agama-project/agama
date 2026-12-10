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
import { plainRender } from "~/test-utils";
import Interpolate, { markerText } from "./Interpolate";

let consoleErrorSpy: jest.SpyInstance;

describe("Interpolate", () => {
  beforeAll(() => {
    consoleErrorSpy = jest.spyOn(console, "error");
    consoleErrorSpy.mockImplementation();
  });

  afterAll(() => {
    consoleErrorSpy.mockRestore();
  });

  describe("with a printf placeholder", () => {
    it("renders surrounding text for %s", () => {
      const { container } = plainRender(
        <Interpolate sentence="Go to %s page">{() => <strong>settings</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("Go to settings page");
    });

    it("renders surrounding text for %d", () => {
      const { container } = plainRender(
        <Interpolate sentence="There are %d issues">{() => <strong>3</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("There are 3 issues");
    });

    it("calls children with an empty string", () => {
      const received: string[] = [];

      plainRender(
        <Interpolate sentence="Go to %s page">
          {(text) => {
            received.push(text);
            return <strong>{text}</strong>;
          }}
        </Interpolate>,
      );

      expect(received).toEqual([""]);
    });

    it("works when the placeholder is at the start", () => {
      const { container } = plainRender(
        <Interpolate sentence="%s is at the start">{() => <strong>This</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("This is at the start");
    });

    it("works when the placeholder is at the end", () => {
      const { container } = plainRender(
        <Interpolate sentence="At the end: %s">{() => <strong>here</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("At the end: here");
    });

    it("works when the whole sentence is the placeholder", () => {
      const { container } = plainRender(
        <Interpolate sentence="%s">{() => <strong>everything</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("everything");
    });

    it("supports multiple placeholders", () => {
      const { container } = plainRender(
        <Interpolate sentence="First %s and second %d">
          {[() => <strong>one</strong>, () => <strong>two</strong>]}
        </Interpolate>,
      );

      expect(container.textContent).toBe("First one and second two");

      const strongs = container.querySelectorAll("strong");

      expect(strongs).toHaveLength(2);
      expect(strongs[0]).toHaveTextContent("one");
      expect(strongs[1]).toHaveTextContent("two");
    });

    it("logs an error and renders a bold ??? for missing render functions", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const { container } = plainRender(
        <Interpolate sentence="First %s and second %d">{() => <strong>X</strong>}</Interpolate>,
      );

      expect(errorSpy).toHaveBeenCalled();
      expect(container.textContent).toBe("First X and second ???");
      expect(container.querySelectorAll("strong")[1]).toHaveTextContent("???");
      errorSpy.mockRestore();
    });
  });

  describe("with a [marker] placeholder", () => {
    it("renders the surrounding text", () => {
      const { container } = plainRender(
        <Interpolate sentence="Go to [settings] page">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.textContent).toBe("Go to settings page");
    });

    it("passes the extracted text to children", () => {
      const { container } = plainRender(
        <Interpolate sentence="Go to [settings] page">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.querySelector("strong")).toHaveTextContent("settings");
    });

    it("works when the placeholder is at the start", () => {
      const { container } = plainRender(
        <Interpolate sentence="[Start] of the sentence">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.textContent).toBe("Start of the sentence");
      expect(container.querySelector("strong")).toHaveTextContent("Start");
    });

    it("works when the placeholder is at the end", () => {
      const { container } = plainRender(
        <Interpolate sentence="End of the [sentence]">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.textContent).toBe("End of the sentence");
      expect(container.querySelector("strong")).toHaveTextContent("sentence");
    });

    it("works when the whole sentence is the placeholder", () => {
      const { container } = plainRender(
        <Interpolate sentence="[only]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(container.querySelector("strong")).toHaveTextContent("only");
    });

    it("passes an empty string to children when the brackets are empty", () => {
      const { container } = plainRender(
        <Interpolate sentence="Click [] to continue">
          {(text) => <strong aria-label="injected">{text}</strong>}
        </Interpolate>,
      );

      expect(container.querySelector("strong")).toHaveTextContent("");
    });

    it("supports multiple placeholders", () => {
      const { container } = plainRender(
        <Interpolate sentence="Using [jdoe] and [root] accounts">
          {[(text) => <strong>{text}</strong>, (text) => <em>{text}</em>]}
        </Interpolate>,
      );

      expect(container.textContent).toBe("Using jdoe and root accounts");
      expect(container.querySelector("strong")).toHaveTextContent("jdoe");
      expect(container.querySelector("em")).toHaveTextContent("root");
    });

    it("logs an error and renders a bold ??? for missing render functions", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const { container } = plainRender(
        <Interpolate sentence="[first] and [second]">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(errorSpy).toHaveBeenCalled();
      expect(container.textContent).toBe("first and ???");
      expect(container.querySelectorAll("strong")[1]).toHaveTextContent("???");
      errorSpy.mockRestore();
    });

    it("treats unmatched brackets as plain text", () => {
      const { container } = plainRender(
        <Interpolate sentence="[unclosed">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("[unclosed");
      expect(container.querySelector("strong")).toBeNull();
    });
  });

  describe("with an escaped percent", () => {
    it("renders %% as a single % in a sentence without placeholders", () => {
      const { container } = plainRender(
        <Interpolate sentence="100%% done">{() => <strong>X</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("100% done");
      expect(container.querySelector("strong")).toBeNull();
    });

    it("renders %% next to a printf placeholder", () => {
      const { container } = plainRender(
        <Interpolate sentence="%s is 100%% sure">{() => <strong>It</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("It is 100% sure");
      expect(container.querySelectorAll("strong")).toHaveLength(1);
    });

    it("does not take the specifier after %% for a placeholder", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const { container } = plainRender(
        <Interpolate sentence="Write %%s for a string, %s here">
          {() => <strong>this</strong>}
        </Interpolate>,
      );

      expect(container.textContent).toBe("Write %s for a string, this here");
      expect(errorSpy).not.toHaveBeenCalled();
      errorSpy.mockRestore();
    });

    it("does not count %% as a placeholder for the render functions", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const warnSpy = jest.spyOn(console, "warn").mockImplementation();
      plainRender(<Interpolate sentence="50%% of %s">{() => <strong>x</strong>}</Interpolate>);

      expect(errorSpy).not.toHaveBeenCalled();
      expect(warnSpy).not.toHaveBeenCalled();
      errorSpy.mockRestore();
      warnSpy.mockRestore();
    });

    it("reads %%%s as an escaped percent followed by a placeholder", () => {
      const { container } = plainRender(
        <Interpolate sentence="%%%s">{() => <strong>5</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("%5");
      expect(container.querySelector("strong")).toHaveTextContent("5");
    });

    it("reduces several %% in the same sentence", () => {
      const { container } = plainRender(
        <Interpolate sentence="%% and %% and %s">{() => <strong>%</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("% and % and %");
    });

    it("renders %% next to numbered placeholders", () => {
      const { container } = plainRender(
        <Interpolate sentence="%2$s is 100%% of %1$s">
          {[() => <strong>system</strong>, () => <em>vdd</em>]}
        </Interpolate>,
      );

      expect(container.textContent).toBe("vdd is 100% of system");
    });

    it("renders %% in the text around a [marker]", () => {
      const { container } = plainRender(
        <Interpolate sentence="100%% of [this]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("100% of this");
      expect(container.querySelector("strong")).toHaveTextContent("this");
    });

    it("renders %% inside a [marker]", () => {
      const { container } = plainRender(
        <Interpolate sentence="Use [100%%] of it">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("Use 100% of it");
    });

    it("does not report %% as mixed with a [marker]", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      plainRender(
        <Interpolate sentence="100%% [done]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(errorSpy).not.toHaveBeenCalled();
      errorSpy.mockRestore();
    });

    it("keeps a lone % as plain text", () => {
      const { container } = plainRender(
        <Interpolate sentence="50% of %s">{() => <strong>it</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("50% of it");
    });
  });

  describe("mixed placeholder styles", () => {
    let errorSpy: jest.SpyInstance;

    beforeEach(() => {
      errorSpy = jest.spyOn(console, "error").mockImplementation();
    });

    afterEach(() => {
      errorSpy.mockRestore();
    });

    it("logs an error and uses the markers when the render function accepts an argument", () => {
      const { container } = plainRender(
        <Interpolate sentence="Hello %s [world]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(errorSpy).toHaveBeenCalled();
      expect(container.textContent).toBe("Hello %s world");
      expect(container.querySelector("strong")).toHaveTextContent("world");
    });

    it("logs an error and uses printf style when the render function takes no argument", () => {
      const { container } = plainRender(
        <Interpolate sentence="Hello [%s]">{() => <strong>world</strong>}</Interpolate>,
      );

      expect(errorSpy).toHaveBeenCalled();
      expect(container.textContent).toBe("Hello [world]");
    });

    it("ignores extra render functions", () => {
      const warnSpy = jest.spyOn(console, "warn").mockImplementation();
      const { container } = plainRender(
        <Interpolate sentence="Hello %s [world]">
          {[() => <strong>A</strong>, () => <strong>B</strong>]}
        </Interpolate>,
      );

      expect(container.textContent).toBe("Hello A [world]");
      warnSpy.mockRestore();
    });
  });

  describe("without a placeholder", () => {
    it("renders the sentence as plain text", () => {
      const { container } = plainRender(
        <Interpolate sentence="No placeholder here">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.textContent).toBe("No placeholder here");
    });

    it("does not render any injected content", () => {
      const { container } = plainRender(
        <Interpolate sentence="No placeholder here">
          {(text) => <strong>{text}</strong>}
        </Interpolate>,
      );

      expect(container.querySelector("strong")).toBeNull();
    });

    it("treats malformed markers as plain text", () => {
      const { container } = plainRender(
        <Interpolate sentence="Hello [world">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("Hello [world");
      expect(container.querySelector("strong")).toBeNull();
    });
  });

  describe("with numbered placeholders", () => {
    const sentence = (text: string) => (
      <Interpolate sentence={text}>
        {[() => <strong>system</strong>, () => <em>vdd</em>]}
      </Interpolate>
    );

    it("fills each placeholder from the render function its number names", () => {
      const { container } = plainRender(sentence("Create %1$s on top of %2$s"));

      expect(container.textContent).toBe("Create system on top of vdd");
      expect(container.querySelector("strong")).toHaveTextContent("system");
      expect(container.querySelector("em")).toHaveTextContent("vdd");
    });

    it("keeps each value wrapped in its own content when the order is reversed", () => {
      const { container } = plainRender(sentence("%2$s holds %1$s"));

      expect(container.textContent).toBe("vdd holds system");
      expect(container.querySelector("em")).toHaveTextContent("vdd");
      expect(container.querySelector("strong")).toHaveTextContent("system");
    });

    it("fills a repeated number from the same render function", () => {
      const { container } = plainRender(
        <Interpolate sentence="%1$s and %1$s again">{() => <strong>system</strong>}</Interpolate>,
      );

      expect(container.textContent).toBe("system and system again");
      expect(container.querySelectorAll("strong")).toHaveLength(2);
    });

    it("logs an error and renders a bold ??? for a number with no render function", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const { container } = plainRender(sentence("Create %3$s on top of %1$s"));

      expect(container.textContent).toBe("Create ??? on top of system");
      expect(errorSpy).toHaveBeenCalled();
      errorSpy.mockRestore();
    });

    it("logs an error and takes them in order when only some are numbered", () => {
      const errorSpy = jest.spyOn(console, "error").mockImplementation();
      const { container } = plainRender(sentence("Create %1$s on top of %s"));

      expect(container.textContent).toBe("Create system on top of vdd");
      expect(errorSpy).toHaveBeenCalled();
      errorSpy.mockRestore();
    });
  });

  describe("when children returns null", () => {
    it("renders the surrounding text without the injected node", () => {
      const { container } = plainRender(
        <Interpolate sentence="Before [marker] after">{() => null}</Interpolate>,
      );

      expect(container.textContent).toBe("Before  after");
      expect(container.querySelector("strong")).toBeNull();
    });
  });

  describe("across multiple renders", () => {
    it("renders correctly across renders", () => {
      const first = plainRender(
        <Interpolate sentence="[one]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(first.container.textContent).toBe("one");

      const second = plainRender(
        <Interpolate sentence="[two]">{(text) => <strong>{text}</strong>}</Interpolate>,
      );

      expect(second.container.textContent).toBe("two");
    });

    it("renders printf placeholders correctly across renders", () => {
      const first = plainRender(
        <Interpolate sentence="first %s">{() => <strong>one</strong>}</Interpolate>,
      );

      expect(first.container.textContent).toBe("first one");

      const second = plainRender(
        <Interpolate sentence="second %1$s">{() => <strong>two</strong>}</Interpolate>,
      );

      expect(second.container.textContent).toBe("second two");
    });
  });
});

describe("markerText", () => {
  it("keeps each marker's text and drops its brackets, as rendering does", () => {
    expect(markerText("[3 partitions]: all will be deleted.")).toBe(
      "3 partitions: all will be deleted.",
    );
  });

  it("leaves a sentence with no marker as it is", () => {
    expect(markerText("Nothing to mark.")).toBe("Nothing to mark.");
  });
});
