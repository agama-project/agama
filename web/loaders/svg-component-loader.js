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

// The shape of every Material Symbols file: an <svg> with a single <path>
const ICON =
  /^\s*<svg xmlns="([^"]+)" width="[^"]+" height="[^"]+" viewBox="([^"]+)"><path d="([^"&]+)"\/><\/svg>\s*$/;

/**
 * Webpack loader that turns a Material Symbols icon into a React component.
 *
 * The component renders the icon at 1.2em, so it takes the size of the text
 * around it unless CSS says otherwise. Any prop given to it lands on the root
 * `<svg>` element, overriding the attributes from the file.
 *
 * Only an `<svg>` with a single `<path>` is supported, as in the Material
 * Symbols files. Anything else fails the build instead of producing a wrong
 * icon.
 *
 * @example
 *   // webpack.config.js
 *   { test: /\.svg$/i, resourceQuery: /component/, loader: "./loaders/svg-component-loader.js" }
 *
 *   // a component
 *   import Add from "@icons/add.svg?component";
 *   <Add aria-hidden="true" />
 */
module.exports = function svgComponentLoader(source) {
  const match = source.match(ICON);
  if (!match) {
    throw new Error(
      `${this.resourcePath} is not a Material Symbols icon: an <svg> with one <path>`,
    );
  }

  const [, xmlns, viewBox, d] = match;
  const props = { xmlns, width: "1.2em", height: "1.2em", viewBox };

  return `import { createElement } from "react";

export default function SvgComponent(props) {
  return createElement("svg", { ...${JSON.stringify(props)}, ...props }, createElement("path", ${JSON.stringify({ d })}));
}
`;
};
