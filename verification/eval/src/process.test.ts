import assert from "node:assert/strict"
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import {
  EVAL_LOG_VARIABLE,
  killTrackedGroup,
  psGroupMembers,
  statGroup,
  systemProcesses,
  trackedGroupMembers,
  trackedLeft,
  trackProcess,
  type TrackedProcess,
  workingFolders,
} from "./process.ts"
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

test("trackedLeft returns live tagged or rooted processes and prunes exited ones", () => {
  const tracked = new Map<number, TrackedProcess>([
    [101, { pid: 101, tag: "world-a", command: "nessa gateway" }],
    [
      102,
      {
        pid: 102,
        tag: "other",
        command: "node worker.js",
        cwd: "C:\\eval\\world-a\\sub",
      },
    ],
    [103, { pid: 103, tag: "world-a", command: "exited-worker" }],
    [104, { pid: 104, tag: "world-b", command: "unrelated", cwd: "C:\\other" }],
  ])
  const live = new Set([101, 102, 104])
  const found = trackedLeft(
    tracked,
    { tag: "world-a", root: "C:\\eval\\world-a" },
    (pid) => live.has(pid),
  )
  assert.deepEqual(found, [
    { pid: 101, command: "nessa gateway" },
    { pid: 102, command: "node worker.js" },
  ])
  assert.equal(tracked.has(103), false)
  assert.equal(tracked.has(104), true)
})

test("trackProcess untrack deletes only its own entry when a PID is reused", () => {
  const tracked = new Map<number, TrackedProcess>()
  const untrackFirst = trackProcess(
    tracked,
    { pid: 404 },
    { tag: "world-1", command: "node", args: ["first.js"] },
  )
  const untrackSecond = trackProcess(
    tracked,
    { pid: 404 },
    { tag: "world-2", command: "node", args: ["second.js"] },
  )
  untrackFirst()
  assert.equal(tracked.get(404)?.tag, "world-2")
  untrackSecond()
  assert.equal(tracked.has(404), false)
})

test("trackedGroupMembers and killTrackedGroup refuse untracked PIDs and stop signals", () => {
  const tracked = new Map<number, TrackedProcess>([
    [505, { pid: 505, tag: "world-a", command: "nessa gateway" }],
  ])
  assert.deepEqual(
    trackedGroupMembers(tracked, 505, () => true),
    [505],
  )
  assert.deepEqual(
    trackedGroupMembers(tracked, 505, () => false),
    [],
  )
  assert.deepEqual(
    trackedGroupMembers(tracked, 999, () => true),
    [],
  )

  const killed: Array<[number, NodeJS.Signals]> = []
  const killer = (pid: number, signal: NodeJS.Signals) => {
    killed.push([pid, signal])
    return true
  }
  assert.equal(killTrackedGroup(tracked, 999, "SIGKILL", killer), false)
  assert.equal(killTrackedGroup(tracked, 505, "SIGSTOP", killer), false)
  assert.equal(killTrackedGroup(tracked, 505, "SIGCONT", killer), false)
  assert.deepEqual(killed, [])
  assert.equal(killTrackedGroup(tracked, 505, "SIGTERM", killer), true)
  assert.deepEqual(killed, [[505, "SIGTERM"]])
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

test("a held stdin stays open, and an ignored stdin is the end of the stream", async () => {
  const processes = systemProcesses()
  const script = 'process.exit(require("fs").readSync(0, Buffer.alloc(1)) === 0 ? 0 : 1)'
  const ended = processes.spawn({
    command: process.execPath,
    args: ["-e", script],
    env: { PATH: process.env.PATH ?? "" },
    tag: "stdin-end",
  })
  assert.equal((await ended.exited).code, 0)
  const held = processes.spawn({
    command: process.execPath,
    args: ["-e", script],
    env: { PATH: process.env.PATH ?? "" },
    tag: "stdin-held",
    holdStdin: true,
  })
  try {
    await realTimer().sleep(150)
    assert.equal(held.exitStatus(), undefined)
  } finally {
    processes.signalGroup(held.pid, "SIGKILL")
    await held.exited
  }
})

test("a world log file receives the child's output and the child is not told the path", async () => {
  const processes = systemProcesses()
  const root = mkdtempSync(join(tmpdir(), "nessa-eval-log-"))
  const log = join(root, "replica.log")
  const child = processes.spawn({
    command: process.execPath,
    args: [
      "-e",
      `console.log(process.env.${EVAL_LOG_VARIABLE} ?? "absent"); console.error("err-line")`,
    ],
    env: { PATH: process.env.PATH ?? "", [EVAL_LOG_VARIABLE]: log },
    tag: "process-log",
  })
  try {
    await child.exited
    const text = readFileSync(log, "utf8")
    assert.match(text, /absent/)
    assert.match(text, /err-line/)
  } finally {
    processes.signalGroup(child.pid, "SIGKILL")
    rmSync(root, { recursive: true, force: true })
  }
})

test("alive reports live processes, rejects exited ones, and ignores invalid pids", async () => {
  const processes = systemProcesses()
  assert.equal(processes.alive(0), false)
  assert.equal(processes.alive(-1), false)
  assert.equal(processes.alive(1.5), false)
  assert.equal(processes.alive(process.pid), true)

  const child = processes.spawn({
    command: process.execPath,
    args: ["-e", "setTimeout(() => {}, 5000)"],
    env: { PATH: process.env.PATH ?? "" },
    tag: "process-alive",
  })
  try {
    assert.equal(processes.alive(child.pid), true)
    processes.signalGroup(child.pid, "SIGKILL")
    await child.exited
    assert.equal(processes.alive(child.pid), false)
  } finally {
    processes.signalGroup(child.pid, "SIGKILL")
  }
})

test("onStdoutLine handles chunked lines, CRLF, and trailing lines without newline", async () => {
  const processes = systemProcesses()
  const lines: string[] = []
  const child = processes.spawn({
    command: process.execPath,
    args: [
      "-e",
      'process.stdout.write("hel"); setTimeout(() => { process.stdout.write("lo\\r\\nsecond\\ntrailing"); }, 30)',
    ],
    env: { PATH: process.env.PATH ?? "" },
    tag: "process-stdout-lines",
    onStdoutLine: (line) => lines.push(line),
  })
  const status = await child.exited
  assert.equal(status.code, 0)
  assert.deepEqual(lines, ["hello", "second", "trailing"])
})

test("writeStdin and endStdin exchange lines and remain safe after exit", async () => {
  const processes = systemProcesses()
  const lines: string[] = []
  const child = processes.spawn({
    command: process.execPath,
    args: [
      "-e",
      'const rl = require("readline").createInterface({ input: process.stdin }); rl.on("line", (l) => console.log("echo:" + l));',
    ],
    env: { PATH: process.env.PATH ?? "" },
    tag: "process-interactive-stdin",
    holdStdin: true,
    onStdoutLine: (line) => lines.push(line),
  })
  try {
    child.writeStdin?.("one\ntwo\n")
    child.endStdin?.()
    const status = await child.exited
    assert.equal(status.code, 0)
    assert.deepEqual(lines, ["echo:one", "echo:two"])
    child.writeStdin?.("after-exit\n")
    child.endStdin?.()
  } finally {
    processes.signalGroup(child.pid, "SIGKILL")
  }
})

test("onStdout and onStderr receive all chunks and drain before exited resolves", async () => {
  const processes = systemProcesses()
  const outChunks: Buffer[] = []
  const errChunks: Buffer[] = []
  const child = processes.spawn({
    command: process.execPath,
    args: [
      "-e",
      'process.stdout.write("out-1:" + "a".repeat(32768)); process.stderr.write("err-1:" + "b".repeat(32768));',
    ],
    env: { PATH: process.env.PATH ?? "" },
    tag: "process-stdout-stderr-drain",
    onStdout: (chunk) => outChunks.push(chunk),
    onStderr: (chunk) => errChunks.push(chunk),
  })
  const status = await child.exited
  assert.equal(status.code, 0)
  const out = Buffer.concat(outChunks).toString("utf8")
  const err = Buffer.concat(errChunks).toString("utf8")
  assert.equal(out, `out-1:${"a".repeat(32768)}`)
  assert.equal(err, `err-1:${"b".repeat(32768)}`)
})

test("runUntil gives the command the request's stdin, and none when the request has none", async () => {
  const processes = systemProcesses()
  const env = { PATH: process.env.PATH ?? "" }
  const given = await processes.runUntil(
    { command: "cat", args: [], env, tag: "eval-stdin-given", stdin: "sign-in" },
    AbortSignal.timeout(10_000),
  )
  assert.deepEqual([given.status, given.stdout], [0, "sign-in"])
  const none = await processes.runUntil(
    { command: "cat", args: [], env, tag: "eval-stdin-none" },
    AbortSignal.timeout(10_000),
  )
  assert.deepEqual([none.status, none.stdout], [0, ""])
})
