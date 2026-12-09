import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import type { ChildProcessHandle, ClockPage, ProcessSpec } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import { EVAL_BUILD_COMMAND } from "./gateway-env.ts"
import { acknowledging, simClock } from "./clock.ts"
import { createControl, readAck } from "./control.ts"
import { systemProcesses } from "./process.ts"
import { realTimer } from "./time.ts"

const fixture =
  process.env.NESSA_EVAL_FIXTURE ??
  join(repoRoot, "target/eval-binary/debug/eval-clock-fixture")

if (process.env.NESSA_EVAL_FIXTURE !== undefined && !existsSync(fixture))
  throw new Error(`NESSA_EVAL_FIXTURE names ${fixture}, which does not exist`)

const skip =
  process.platform === "win32"
    ? "the world runs on Linux and macOS"
    : !existsSync(fixture) && `no fixture at ${fixture} (${EVAL_BUILD_COMMAND})`

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-clock-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

const timer = realTimer()
const processes = systemProcesses()
const spawned: ChildProcessHandle[] = []
after(() => {
  for (const child of spawned)
    if (child.exitStatus() === undefined) processes.signal(child.pid, "SIGKILL")
})

async function until(child: ChildProcessHandle, line: RegExp, ms = 10_000) {
  const started = timer.now()
  while (!line.test(child.output())) {
    if (child.exitStatus() !== undefined)
      throw new Error(`the fixture exited:\n${child.output()}`)
    if (timer.now() - started > ms)
      throw new Error(`never printed ${line}:\n${child.output()}`)
    await timer.sleep(10)
  }
}

function fixtureSpec(): ProcessSpec {
  return {
    name: "fixture",
    needs: [],
    command: fixture,
    args: [],
    env: {},
    ready: (child) => until(child, /^ready$/m),
  }
}

async function start(spec: ProcessSpec) {
  const child = processes.spawn({
    command: spec.command,
    args: spec.args,
    env: { ...spec.env, PATH: process.env.PATH ?? "" },
    tag: "eval-clock-test",
  })
  spawned.push(child)
  await spec.ready(child, new AbortController().signal)
  return child
}

async function stop(child: ChildProcessHandle) {
  processes.signal(child.pid, "SIGKILL")
  await child.exited
}

describe("sim clock through the control folder", { skip }, () => {
  test("[EVALWORLD-007|test|warp-wakes-fixture-sleeper] a warp wakes the fixture's sleeper and skips its interval ticks; a wall warp moves both; a bridged page follows", async () => {
    const control = createControl(join(scratch, "warps"), timer, 10_000)
    const clock = simClock(control)
    const child = await start(acknowledging(fixtureSpec(), control, ["sim-clock"]))
    try {
      assert.equal(readAck(control.dir, "fixture")?.pid, child.pid)
      assert.doesNotMatch(child.output(), /woke/)

      await clock.warp("monotonic", 3_600_000)
      await until(child, /^woke 3600$/m)
      await until(child, /^tick 3600 wall 0$/m)

      const forwarded: number[] = []
      const page: ClockPage = {
        clock: {
          fastForward: async (ticks) => {
            forwarded.push(Number(ticks))
          },
        },
      }
      await clock.bridge(page)
      assert.deepEqual(forwarded, [3_600_000])

      await clock.warp("wall", 10_800_000)
      await until(child, /^tick 7200 wall 10800$/m)
      await timer.sleep(200)
      assert.deepEqual(child.output().match(/^tick .*$/gm), [
        "tick 3600 wall 0",
        "tick 7200 wall 10800",
      ])
      assert.deepEqual(forwarded, [3_600_000, 10_800_000])
      assert.equal(child.output().match(/^woke /gm)?.length, 1)
    } finally {
      await stop(child)
    }
  })

  test("[EVALWORLD-007|test|restarted-fixture-catches-up] a restarted fixture catches up with every warp before it counts as up", async () => {
    const control = createControl(join(scratch, "restart"), timer, 10_000)
    const clock = simClock(control)
    const spec = acknowledging(fixtureSpec(), control, ["sim-clock"])
    const first = await start(spec)
    await clock.warp("monotonic", 3_600_000)
    await clock.warp("wall", 60_000)
    await stop(first)
    const second = await start(spec)
    try {
      const ack = readAck(control.dir, "fixture")
      assert.equal(ack?.pid, second.pid)
      assert.equal(ack?.clock, 2)
      await clock.warp("monotonic", 3_600_000)
      await until(second, /^woke 3600$/m)
    } finally {
      await stop(second)
    }
  })

  test("[EVALWORLD-007|test|eval-feature-missing-could-not-start] a process without a feature the world needs could not start", async () => {
    const control = createControl(join(scratch, "features"), timer, 10_000)
    await assert.rejects(
      start(acknowledging(fixtureSpec(), control, ["sim-clock", "teleport"])),
      /fixture was built without teleport/,
    )
    for (const child of spawned) if (child.exitStatus() === undefined) await stop(child)
    assert.deepEqual(control.participants(), [])
  })
})

describe("acknowledgements racing warps", () => {
  test("[EVALWORLD-007|test|warp-during-start-waits-for-starter] a warp written while a process is still starting is acknowledged by it before either counts as done", async () => {
    const control = createControl(join(scratch, "race"), timer, 10_000)
    const clock = simClock(control)
    const exited = new Promise<never>(() => {})
    const child: ChildProcessHandle = {
      pid: 4242,
      exited,
      exitStatus: () => undefined,
      output: () => "",
    }
    const ack = (seen: number) =>
      writeFileSync(
        join(control.dir, "seen", "fixture.json"),
        JSON.stringify({
          pid: 4242,
          features: ["sim-clock"],
          clock: seen,
          faults: 0,
          refused: [],
        }),
      )
    const spec = acknowledging({ ...fixtureSpec(), ready: async () => {} }, control, [
      "sim-clock",
    ])
    let up = false
    const starting = spec.ready(child, new AbortController().signal).then(() => {
      up = true
    })
    await timer.sleep(30)
    let warped = false
    const warping = clock.warp("monotonic", 1_000).then(() => {
      warped = true
    })
    ack(0)
    await timer.sleep(60)
    assert.equal(up, false)
    assert.equal(warped, false)
    ack(1)
    await Promise.all([starting, warping])
    assert.ok(up && warped)
  })
})

describe("window clock bridge", () => {
  const recording = () => {
    const forwarded: number[] = []
    const page: ClockPage = {
      clock: {
        fastForward: async (ticks) => {
          forwarded.push(Number(ticks))
        },
      },
    }
    return { page, forwarded }
  }

  const participant = (control: ReturnType<typeof createControl>) => {
    const child: ChildProcessHandle = {
      pid: 4242,
      exited: new Promise(() => {}),
      exitStatus: () => undefined,
      output: () => "",
    }
    control.register({ name: "gateway", child })
    return (clock: number) =>
      writeFileSync(
        join(control.dir, "seen", "gateway.json"),
        JSON.stringify({ pid: 4242, features: [], clock, faults: 0, refused: [] }),
      )
  }

  test("[EVALWORLD-014|test|bridged-page-follows-warp] each warp fast-forwards a bridged page by its amount, after every participant applied it", async () => {
    const control = createControl(join(scratch, "bridge"), timer, 10_000)
    const ack = participant(control)
    const clock = simClock(control)
    const { page, forwarded } = recording()
    await clock.bridge(page)
    assert.deepEqual(forwarded, [])
    const warping = clock.warp("monotonic", 5_000)
    await timer.sleep(100)
    assert.deepEqual(forwarded, [])
    ack(1)
    await warping
    assert.deepEqual(forwarded, [5_000])
    ack(2)
    await clock.warp("wall", 60_000)
    assert.deepEqual(forwarded, [5_000, 60_000])
  })

  test("[EVALWORLD-014|test|late-bridge-catches-up] a page bridged after warps first jumps by all of them at once, then follows", async () => {
    const control = createControl(join(scratch, "late-bridge"), timer, 10_000)
    participant(control)(3)
    const clock = simClock(control)
    await clock.warp("monotonic", 5_000)
    await clock.warp("wall", 60_000)
    const { page, forwarded } = recording()
    await clock.bridge(page)
    assert.deepEqual(forwarded, [65_000])
    await clock.warp("monotonic", 1_000)
    assert.deepEqual(forwarded, [65_000, 1_000])
  })

  test("a page that cannot follow a warp is unbridged after the others moved, and later warps go on", async () => {
    const control = createControl(join(scratch, "closed-page"), timer, 10_000)
    participant(control)(3)
    const clock = simClock(control)
    const { page, forwarded } = recording()
    const closed: ClockPage = {
      clock: {
        fastForward: async () => {
          throw new Error("page closed")
        },
      },
    }
    await clock.bridge(closed)
    await clock.bridge(page)
    await assert.rejects(clock.warp("monotonic", 1_000), /was applied, .*page closed/)
    assert.deepEqual(forwarded, [1_000])
    await clock.warp("monotonic", 2_000)
    assert.deepEqual(forwarded, [1_000, 2_000])
  })

  test("a change with no process reading the control folder is refused, not reported as applied", async () => {
    const control = createControl(join(scratch, "nobody"), timer, 10_000)
    await assert.rejects(
      simClock(control).warp("monotonic", 1_000),
      /nothing would apply/,
    )
  })

  test("simClock wallNow reads the injected timer plus applied wall warps", async () => {
    const control = createControl(join(scratch, "wall-now"), timer, 10_000)
    participant(control)(2)
    let epoch = 1_700_000_000_000
    const clock = simClock(control, {
      now: () => 0,
      wallNow: () => epoch,
      sleep: async () => {},
    })
    assert.equal(clock.wallNow(), 1_700_000_000_000)
    await clock.warp("monotonic", 5_000)
    assert.equal(clock.wallNow(), 1_700_000_000_000)
    await clock.warp("wall", 12_000)
    assert.equal(clock.wallNow(), 1_700_000_012_000)
    epoch += 500
    assert.equal(clock.wallNow(), 1_700_000_012_500)
  })
})
