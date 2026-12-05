/**
 * The same `nessa/inherited-lookups` rule, pointed at `scripts/`.
 *
 * `eslint.config.js` ignores `scripts` with no `files` glob, and that kind of
 * ignore applies to every later block, so the app config cannot turn one rule
 * back on for these files. `pnpm lint` runs this config after the app lint.
 * `verification/` is not ignored; the rule is turned on for it in
 * `eslint.config.js`.
 */
import { inheritedLookups } from "./inherited-lookups.mjs"

export default [
  {
    files: ["**/*.{mjs,js,cjs}"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
    },
    plugins: {
      nessa: { rules: { "inherited-lookups": inheritedLookups } },
    },
    rules: { "nessa/inherited-lookups": "error" },
  },
  {
    files: ["**/*.cjs"],
    languageOptions: { sourceType: "commonjs" },
  },
]
