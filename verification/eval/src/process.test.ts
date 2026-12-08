import assert from "node:assert/strict"
import { test } from "node:test"
import { psGroupMembers, statGroup, systemProcesses, workingFolders } from "./process.ts"
import { realTimer } from "./time.ts"
import { waitFor } from "./wait.ts"

test("lsof's field output gives each process its working folder", () => {
  const listing = ["p101", "fcwd", "n/tmp/world/agent", "p202", "fcwd", "n/", ""].join(
    "\n",
  )
  assert.deepEqual(
    [...workingFolders(listing)],
    [
      [101, "/tmp/world/agent"],
      [202, "/"],
    ],
  )
  assert.equal(workingFolders("").size, 0)
})

test("a process's stat line names its state and group, even with spaces in its name", () => {
  assert.deepEqual(statGroup("4242 (my (odd) name) S 1 4240 4240 0 -1"), {
    state: "S",
    group: 4240,
  })
  assert.equal(statGroup(""), undefined)
})

test("ps lists a group's members and leaves out the exited ones", () => {
  const listing = [
    "  10    10 Ss",
    "  11    10 Z",
    "  12    10 S+",
    "  13    99 S",
    "",
  ].join("\n")
  assert.deepEqual(psGroupMembers(listing, 10), [10, 12])
  assert.deepEqual(psGroupMembers(listing, 7), [])
})

test(
  "a group whose only process left is unreaped reads as ended",
  { skip: process.platform === "win32" },
  async () => {
    const processes = systemProcesses()
    const child = processes.spawn({
      command: "sh",
      args: ["-c", "sleep 0 & exec sleep 30"],
      env: { PATH: process.env.PATH ?? "" },
      tag: "process-test",
    })
    const abort = AbortSignal.timeout(10_000)
    try {
      const members = await waitFor(
        () => processes.groupMembers(child.pid),
        (found) => found.length === 1,
        abort,
        "the unreaped child to exit",
      )
      assert.deepEqual(members, [child.pid])
      processes.signal(child.pid, "SIGKILL")
      await child.exited
      assert.deepEqual(processes.groupMembers(child.pid), [])
    } finally {
      processes.signalGroup(child.pid, "SIGKILL")
    }
  },
)

test("waiting stops at the abort and says what it last read", async () => {
  const abort = new AbortController()
  let reads = 0
  const waited = waitFor(
    () => {
      reads += 1
      if (reads === 3) abort.abort()
      return reads
    },
    () => false,
    abort.signal,
    "never",
    realTimer(),
  )
  await assert.rejects(waited, /stopped waiting for never; last read 3/)
  assert.equal(
    await waitFor(
      () => 5,
      (value) => value === 5,
      abort.signal,
      "five",
    ),
    5,
  )
})
