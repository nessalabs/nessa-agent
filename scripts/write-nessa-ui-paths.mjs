#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

import { writeTsconfigPaths } from "./nessa-ui-paths.mjs"

const file = fileURLToPath(new URL("../tsconfig.json", import.meta.url))
const result = writeTsconfigPaths(file, {
  read: (path) => readFileSync(path),
  write: (path, text) => writeFileSync(path, text),
})
if ("refused" in result) {
  console.error(result.refused)
  process.exit(1)
}
