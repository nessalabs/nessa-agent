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
