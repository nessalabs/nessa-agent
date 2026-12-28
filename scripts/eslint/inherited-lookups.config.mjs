import { clientEntrance } from "./client-entrance.mjs"
import { inheritedLookups } from "./inherited-lookups.mjs"

export default [
  {
    files: ["**/*.{mjs,js,cjs}"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
    },
    plugins: {
      nessa: {
        rules: {
          "client-entrance": clientEntrance,
          "inherited-lookups": inheritedLookups,
        },
      },
    },
    rules: { "nessa/client-entrance": "error", "nessa/inherited-lookups": "error" },
  },
  {
    files: ["**/*.cjs"],
    languageOptions: { sourceType: "commonjs" },
  },
]
