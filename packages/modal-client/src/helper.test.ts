import { spawnSync } from "node:child_process"
import process from "node:process"

import { expect, it } from "vitest"

it("[COMPUTE-015|test|the-shipped-client-is-this-source] ships the client this source builds", () => {
  const checked = spawnSync(
    process.execPath,
    ["packages/modal-client/build.mjs", "--check"],
    {
      encoding: "utf8",
    },
  )
  expect(checked.stderr).toBe("")
  expect(checked.status).toBe(0)
})
