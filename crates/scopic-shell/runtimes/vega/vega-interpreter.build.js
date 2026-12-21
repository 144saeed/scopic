// Build input for `vega-interpreter.iife.js` (see runtimes.toml). vega-interpreter is
// published as ES module only; its three `vega-util` imports are taken from the
// `vega` global, which the Vega runtime defines just before this file.
const v = globalThis.vega;
export const ascending = v.ascending;
export const isString = v.isString;
export const DisallowedObjectProperties = v.DisallowedObjectProperties;
