import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import test from "node:test"

import { fdTargetsFrom, findFdTargets } from "./fd-targets.mjs"

test("an fd that closes while find walks the folder is not a failure", () => {
  for (const quote of [
    ["'", "'"],
    ["\u2018", "\u2019"],
  ])
    assert.deepEqual(
      fdTargetsFrom({
        status: 1,
        stdout: "/dev/null\n/tmp/a (deleted)\n",
        stderr: `find: ${quote[0]}/proc/50700/fd/41${quote[1]}: No such file or directory\n`,
      }),
      { targets: ["/dev/null", "/tmp/a (deleted)"] },
    )
})

test("any other find failure still fails", () => {
  for (const listed of [
    {
      status: 1,
      stdout: "",
      stderr: "find: \u2018/proc/1/fd\u2019: Permission denied\n",
    },
    { status: 1, stdout: "", stderr: "" },
    { status: 1, stdout: "", stderr: "sudo: a password is required\n" },
    {
      status: 2,
      stdout: "",
      stderr: "find: \u2018/proc/1/fd/4\u2019: No such file or directory\n",
    },
  ])
    assert.ok(fdTargetsFrom(listed).error !== undefined, JSON.stringify(listed))
})

test(
  "listing a process that opens and closes fds never fails",
  { skip: process.platform !== "linux" },
  async () => {
    const churn = spawn(process.execPath, [
      "-e",
      `const fs = require("node:fs"); const end = Date.now() + 8000
       while (Date.now() < end) { const fds = []; for (let i = 0; i < 200; i++) fds.push(fs.openSync("/dev/null", "r")); for (const fd of fds) fs.closeSync(fd) }`,
    ])
    await new Promise((resolve) => setTimeout(resolve, 300))
    try {
      let raced = 0
      for (let attempt = 0; attempt < 200; attempt += 1) {
        const [command, ...args] = findFdTargets(`/proc/${churn.pid}/fd`)
        const listed = spawnSync(command, args, { encoding: "utf8" })
        if (listed.status !== 0) raced += 1
        const read = fdTargetsFrom(listed)
        assert.equal(read.error, undefined, read.error)
      }
      assert.ok(raced > 0, "the walk must reach an fd closing mid-walk")
    } finally {
      churn.kill()
    }
  },
)
