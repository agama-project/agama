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

const { createElement } = require("react");
const { render } = require("@testing-library/react");
const ts = require("typescript");
const svgComponentLoader = require("./svg-component-loader");

const load = (source) => svgComponentLoader.call({ resourcePath: "/icons/test.svg" }, source);

// Runs the module that the loader emits and returns its default export
const component = (source) => {
  const { outputText } = ts.transpileModule(load(source), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  });
  const exports = {};
  new Function("require", "exports", outputText)(require, exports);
  return exports.default;
};

const icon = (content) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 -960 960 960">${content}</svg>`;

const ICON = icon('<path d="M450-450H200Z"/>');

describe("svgComponentLoader", () => {
  it("renders the icon at the size of the text around it", () => {
    const Icon = component(ICON);
    const { container } = render(createElement(Icon));
    const svg = container.querySelector("svg");

    expect(svg).toHaveAttribute("width", "1.2em");
    expect(svg).toHaveAttribute("height", "1.2em");
    expect(svg).toHaveAttribute("viewBox", "0 -960 960 960");
    expect(svg.querySelector("path")).toHaveAttribute("d", "M450-450H200Z");
  });

  it("passes the given props to the root element, overriding the ones from the file", () => {
    const Icon = component(ICON);
    const { container } = render(
      createElement(Icon, { "aria-hidden": "true", className: "big", width: "2em" }),
    );
    const svg = container.querySelector("svg");

    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg).toHaveClass("big");
    expect(svg).toHaveAttribute("width", "2em");
  });

  it.each([
    ["no path", icon("")],
    ["more than one path", icon('<path d="M0 0"/><path d="M1 1"/>')],
    ["other elements", icon('<circle r="5"/>')],
    ["other attributes", icon('<path style="fill:red" d="M0 0"/>')],
    ["an XML declaration", `<?xml version="1.0"?>${ICON}`],
  ])("fails on a file with %s", (_, source) => {
    expect(() => load(source)).toThrow("/icons/test.svg is not a Material Symbols icon");
  });
});
