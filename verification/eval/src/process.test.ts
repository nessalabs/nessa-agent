import assert from "node:assert/strict"
import { test } from "node:test"
import { psGroupMembers, statGroup, systemProcesses, workingFolders } from "./process.ts"
import { readdirSync, readFileSync } from "node:fs"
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

function unreapedIn(group: number): number {
  let count = 0
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue
    let stat: string
    try {
      stat = readFileSync(`/proc/${name}/stat`, "utf8")
    } catch {
      continue
    }
    const read = statGroup(stat)
    if (read?.group === group && read.state === "Z") count += 1
  }
  return count
}

test(
  "an unreaped process is not counted as a member of its group",
  { skip: process.platform !== "linux" },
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
      await waitFor(
        () => unreapedIn(child.pid),
        (count) => count === 1,
        abort,
        "the unreaped child to exit",
      )
      assert.deepEqual(processes.groupMembers(child.pid), [child.pid])
      processes.signal(child.pid, "SIGKILL")
      await child.exited
      assert.deepEqual(processes.groupMembers(child.pid), [])
    } finally {
      processes.signalGroup(child.pid, "SIGKILL")
    }
  },
)
