import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { fdTargetsAnswer, readFdTargets } from "./fd-targets.mjs"

test(
  "reading a process that opens and closes fds never fails",
  { skip: process.platform !== "linux" },
  async () => {
    const churn = spawn(process.execPath, [
      "-e",
      `const fs = require("node:fs"); const end = Date.now() + 8000
       while (Date.now() < end) { const fds = []; for (let i = 0; i < 200; i++) fds.push(fs.openSync("/dev/null", "r")); for (const fd of fds) fs.closeSync(fd) }`,
    ])
    await new Promise((resolve) => setTimeout(resolve, 300))
    try {
      const fds = `/proc/${churn.pid}/fd`
      for (let attempt = 0; attempt < 200; attempt += 1)
        assert.ok(Array.isArray(readFdTargets(fds)))
    } finally {
      churn.kill()
    }
  },
)

test("a folder that cannot be read is a typed failure, not an empty list", () => {
  const root = mkdtempSync(join(tmpdir(), "fd-targets-"))
  try {
    assert.equal(fdTargetsAnswer(join(root, "gone")).error.code, "ENOENT")
    assert.throws(() => readFdTargets(join(root, "gone")), { code: "ENOENT" })
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test(
  "an fd link that cannot be read for another reason still fails",
  { skip: process.platform !== "linux" || process.getuid?.() === 0 },
  () => {
    assert.throws(() => readFdTargets("/proc/1/fd"), { code: "EACCES" })
  },
)
