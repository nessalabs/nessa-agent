import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import { setTimeout as wait } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import type { ChildProcessHandle, ProcessSpec } from "./api.ts"
import { systemProcesses } from "./process.ts"
import { createSupervisor, stopLimit, type Supervisor } from "./supervisor.ts"
import { realTimer } from "./time.ts"

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-supervisor-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

const processes = systemProcesses()
let worlds = 0

function newSupervisor(
  options: {
    graceMs?: number
    killWaitMs?: number
    startTimeoutMs?: number
    stopLimitMs?: number
    root?: string
  } = {},
): Supervisor {
  worlds += 1
  return createSupervisor({
    root: options.root,
    worldId: `test-${process.pid}-${worlds}`,
    processes,
    timer: realTimer(),
    graceMs: options.graceMs ?? 2_000,
    killWaitMs: options.killWaitMs ?? 2_000,
    stopLimitMs: options.stopLimitMs,
    startTimeoutMs: options.startTimeoutMs ?? 10_000,
  })
}

async function printed(child: ChildProcessHandle, text: string, abort: AbortSignal) {
  while (!abort.aborted && !child.output().includes(text)) {
    try {
      await wait(10, undefined, { signal: abort })
    } catch {
      return
    }
  }
}

const OBEDIENT = `
process.on("SIGTERM", () => {
  require("fs").appendFileSync(process.env.STOP_FILE, process.env.NAME + "\\n")
  process.exit(0)
})
console.log("ready")
setInterval(() => {}, 1e6)
`

const STUBBORN = `
process.on("SIGTERM", () => {})
console.log("ready")
setInterval(() => {}, 1e6)
`

const ESCAPER = `
const grandchild = require("child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1e6)"], {
  detached: process.env.DETACH === "yes",
  stdio: "ignore",
})
grandchild.unref()
require("fs").writeFileSync(process.env.PID_FILE, String(grandchild.pid))
process.on("SIGTERM", () => process.exit(0))
console.log("ready")
setInterval(() => {}, 1e6)
`

const ROOTED = `
const { spawn } = require("child_process")
const grandchild = spawn("env", ["-i", process.execPath, "-e", "setInterval(() => {}, 1e6)"], {
  cwd: process.env.ROOTED_CWD,
  detached: true,
  stdio: "ignore",
})
grandchild.unref()
require("fs").writeFileSync(process.env.PID_FILE, String(grandchild.pid))
process.on("SIGTERM", () => process.exit(0))
console.log("ready")
setInterval(() => {}, 1e6)
`

const NEVER_READY = `
process.on("SIGTERM", () => process.exit(0))
setInterval(() => {}, 1e6)
`

function node(
  name: string,
  script: string,
  env: Record<string, string> = {},
  needs: string[] = [],
  plannedCodes?: readonly number[],
): ProcessSpec {
  return {
    name,
    needs,
    command: process.execPath,
    args: ["-e", script],
    env: { PATH: process.env.PATH ?? "", NAME: name, ...env },
    plannedCodes,
    ready: (child, abort) => printed(child, "ready", abort),
  }
}

function environOf(pid: number): string {
  return readFileSync(`/proc/${pid}/environ`, "utf8")
}

async function waitFor(condition: () => boolean) {
  for (let tries = 0; tries < 200 && !condition(); tries += 1) await wait(10)
  assert.ok(condition())
}

function stateOf(pid: number): string {
  return spawnSync("ps", ["-o", "stat=", "-p", String(pid)], {
    encoding: "utf8",
  }).stdout.trim()
}

function alive(pid: number): boolean {
  const state = spawnSync("ps", ["-o", "stat=", "-p", String(pid)], { encoding: "utf8" })
  const text = state.stdout.trim()
  return state.status === 0 && text.length > 0 && !text.startsWith("Z")
}

function nothingLeft(supervisor: Supervisor) {
  assert.deepEqual(processes.left({ tag: supervisor.worldId }), [])
}

describe("the whole-stop limit", () => {
  const spec = (name: string, needs: string[] = [], graceMs?: number): ProcessSpec => ({
    ...node(name, OBEDIENT, {}, needs),
    ...(graceMs === undefined ? {} : { graceMs }),
  })

  test("one process waits one grace and one kill wait", () => {
    assert.equal(stopLimit([spec("gateway")], 1_000, 500), 1_500)
    assert.equal(stopLimit([], 1_000, 500), 1_500)
  })

  test("two tiers wait twice, each tier as long as its slowest process", () => {
    assert.equal(
      stopLimit(
        [spec("store", [], 3_000), spec("gateway", ["store"]), spec("agent", ["store"])],
        1_000,
        500,
      ),
      3_500 + 1_500,
    )
    assert.equal(
      stopLimit(
        [spec("store"), spec("gateway", ["store"]), spec("agent", ["gateway"])],
        1_000,
        500,
      ),
      3 * 1_500,
    )
  })

  test("negative control: side-by-side processes are one tier", () => {
    assert.equal(stopLimit([spec("one"), spec("two")], 1_000, 500), 1_500)
  })
})

describe(
  "EvalWorld rules over real child processes",
  { skip: process.platform === "win32" && "the world runs on Linux and macOS" },
  () => {
    test("StopsDependentsFirst: dependents stop before what they need", async () => {
      const stops = join(scratch, "order")
      const supervisor = newSupervisor()
      const env = { STOP_FILE: stops }
      assert.equal(
        await supervisor.start([
          node("agent", OBEDIENT, env, ["gateway"]),
          node("window", OBEDIENT, env, ["agent"]),
          node("postgres", OBEDIENT, env),
          node("gateway", OBEDIENT, env, ["postgres"]),
        ]),
        true,
      )
      const started = supervisor
        .events()
        .flatMap((event) => (event.kind === "started" ? [event.name] : []))
      assert.deepEqual(started, ["postgres", "gateway", "agent", "window"])
      const report = await supervisor.stop()
      assert.deepEqual(report, { verdict: "pass", problems: [] })
      assert.deepEqual(readFileSync(stops, "utf8").trim().split("\n"), [
        "window",
        "agent",
        "gateway",
        "postgres",
      ])
      nothingLeft(supervisor)
    })

    test("a stop that hangs is killed hard after the grace period, and that is planned", async () => {
      const supervisor = newSupervisor({ graceMs: 200 })
      await supervisor.start([node("gateway", STUBBORN)])
      const report = await supervisor.stop()
      assert.equal(report.verdict, "pass")
      const exit = supervisor.events().find((event) => event.kind === "exited")
      assert.deepEqual(exit, {
        kind: "exited",
        name: "gateway",
        status: { code: null, signal: "SIGKILL" },
        planned: true,
      })
      assert.ok(supervisor.events().some((event) => event.kind === "escalated"))
      nothingLeft(supervisor)
    })

    test("negative control: a process that obeys SIGTERM is not escalated", async () => {
      const supervisor = newSupervisor({ graceMs: 2_000 })
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "obedient") }),
      ])
      assert.equal((await supervisor.stop()).verdict, "pass")
      assert.ok(!supervisor.events().some((event) => event.kind === "escalated"))
    })

    test("a stop that outlasts its limit kills every process at once and fails the world", async () => {
      const supervisor = newSupervisor({ graceMs: 10_000, stopLimitMs: 500 })
      await supervisor.start([
        node("store", STUBBORN),
        node("gateway", STUBBORN, {}, ["store"]),
      ])
      const pids = ["store", "gateway"].map((name) => supervisor.child(name)?.pid)
      const began = performance.now()
      const report = await supervisor.stop()
      assert.ok(performance.now() - began < 5_000)
      assert.equal(report.verdict, "fail")
      assert.deepEqual(report.problems, [
        "the world did not stop within 500 ms; killed every process it owns",
      ])
      assert.ok(pids.every((pid) => pid !== undefined && !alive(pid)))
      assert.ok(
        supervisor
          .events()
          .filter((event) => event.kind === "exited")
          .every((event) => event.kind === "exited" && event.planned),
      )
      nothingLeft(supervisor)
    })

    test("the whole-stop limit grows with each round of the dependency order", async () => {
      const supervisor = newSupervisor({ graceMs: 1_000, killWaitMs: 600 })
      await supervisor.start([
        node("store", STUBBORN),
        node("gateway", STUBBORN, {}, ["store"]),
      ])
      const report = await supervisor.stop()
      assert.deepEqual(report, { verdict: "pass", problems: [] })
      assert.deepEqual(
        supervisor
          .events()
          .filter((event) => event.kind === "escalated")
          .map((event) => event.kind === "escalated" && event.name),
        ["gateway", "store"],
      )
      nothingLeft(supervisor)
    })

    test("negative control: a stop inside its limit is not cut short", async () => {
      const supervisor = newSupervisor({ stopLimitMs: 5_000 })
      await supervisor.start([
        node("store", OBEDIENT, { STOP_FILE: join(scratch, "bounded") }),
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "bounded") }, ["store"]),
      ])
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
    })

    test("LeakFails: a setsid grandchild that escaped the group is found by the sweep, killed, and fails the run", async () => {
      const pidFile = join(scratch, "escaped.pid")
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", ESCAPER, { DETACH: "yes", PID_FILE: pidFile }),
      ])
      const grandchild = Number(readFileSync(pidFile, "utf8"))
      assert.ok(alive(grandchild))
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(
        report.problems.join("\n"),
        new RegExp(`left running after the world stopped: pid ${grandchild} `),
      )
      assert.ok(!alive(grandchild))
      nothingLeft(supervisor)
    })

    test("a process the gateway keeps on purpose and records is ended with it, not reported as a leak", async () => {
      const pidFile = join(scratch, "kept.pid")
      const supervisor = newSupervisor()
      const gateway = node("gateway", ESCAPER, { DETACH: "yes", PID_FILE: pidFile })
      await supervisor.start([
        { ...gateway, leaves: () => [Number(readFileSync(pidFile, "utf8"))] },
      ])
      const kept = Number(readFileSync(pidFile, "utf8"))
      assert.ok(alive(kept))
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      assert.ok(!alive(kept))
      nothingLeft(supervisor)
    })

    test(
      "LeakFails: a grandchild with an empty environment in its own session is found by its cwd under the world root",
      { skip: process.platform !== "linux" && "cwd is read from /proc on Linux only" },
      async () => {
        const root = realpathSync(mkdtempSync(join(scratch, "world-")))
        mkdirSync(join(root, "data"))
        const pidFile = join(scratch, "rooted.pid")
        const env = { PID_FILE: pidFile, ROOTED_CWD: join(root, "data") }
        const supervisor = newSupervisor({ root })
        await supervisor.start([node("gateway", ROOTED, env)])
        const grandchild = Number(readFileSync(pidFile, "utf8"))
        await waitFor(() => alive(grandchild) && !environOf(grandchild).includes("NESSA"))
        assert.equal(environOf(grandchild), "")
        const report = await supervisor.stop()
        assert.equal(report.verdict, "fail")
        assert.match(
          report.problems.join("\n"),
          new RegExp(`left running after the world stopped: pid ${grandchild} `),
        )
        assert.ok(!alive(grandchild))

        const unseen = newSupervisor()
        await unseen.start([node("gateway", ROOTED, env)])
        const missed = Number(readFileSync(pidFile, "utf8"))
        await waitFor(() => alive(missed))
        try {
          assert.deepEqual(await unseen.stop(), { verdict: "pass", problems: [] })
          assert.ok(alive(missed))
        } finally {
          process.kill(missed, "SIGKILL")
        }
      },
    )

    test("negative control: a grandchild inside the group goes with the group kill and the run passes", async () => {
      const pidFile = join(scratch, "grouped.pid")
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", ESCAPER, { DETACH: "no", PID_FILE: pidFile }),
      ])
      const grandchild = Number(readFileSync(pidFile, "utf8"))
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      assert.ok(!alive(grandchild))
      nothingLeft(supervisor)
    })

    test("CrashFails: a process that exits by itself fails the run", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", 'console.log("ready"); setTimeout(() => process.exit(3), 100)'),
      ])
      await supervisor.child("gateway")?.exited
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(report.problems[0], /^unplanned exit of gateway \(exit status 3\)/)
    })

    test("CrashFails: a kill the world did not ask for fails the run", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "unasked") }),
      ])
      const child = supervisor.child("gateway")
      assert.ok(child)
      process.kill(child.pid, "SIGKILL")
      await child.exited
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(report.problems[0], /^unplanned exit of gateway \(signal SIGKILL\)/)
    })

    test("CrashFails: an exit after a stop request is unplanned unless it is by the signal sent or a clean exit", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node(
          "gateway",
          'process.on("SIGTERM", () => process.exit(2)); console.log("ready"); setInterval(() => {}, 1e6)',
        ),
      ])
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(report.problems[0], /^unplanned exit of gateway \(exit status 2\)/)
      nothingLeft(supervisor)
    })

    test("negative control: a kill the world asked for is planned, and a restart brings the process back", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "planned") }),
      ])
      const first = supervisor.child("gateway")?.pid
      assert.deepEqual(await supervisor.kill("gateway", "SIGKILL"), {
        code: null,
        signal: "SIGKILL",
      })
      await supervisor.restart("gateway")
      assert.notEqual(supervisor.child("gateway")?.pid, first)
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      nothingLeft(supervisor)
    })

    test("StartFailureFails and CheckOnlyOnAWholeWorld: a death during start ends the run as could not start, no check runs, and what started is stopped", async () => {
      const stops = join(scratch, "start-failure")
      const supervisor = newSupervisor()
      const started = await supervisor.start([
        node("postgres", OBEDIENT, { STOP_FILE: stops }),
        node("gateway", "process.exit(4)", {}, ["postgres"]),
        node("agent", OBEDIENT, { STOP_FILE: stops }, ["gateway"]),
      ])
      assert.equal(started, false)
      assert.equal(supervisor.child("agent"), undefined)
      assert.equal(supervisor.phase(), "starting")
      await assert.rejects(supervisor.kill("postgres"), /not running in a checking world/)
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(
        report.problems[0],
        /^could not start: gateway exited \(exit status 4\)/,
      )
      assert.deepEqual(readFileSync(stops, "utf8").trim().split("\n"), ["postgres"])
      nothingLeft(supervisor)
    })

    test("[EVALWORLD-017|test|death-during-start-could-not-start] a replica's planned stop code during start is still could not start", async () => {
      const supervisor = newSupervisor()
      const started = await supervisor.start([
        node("replica-a", "process.exit(75)", {}, [], [75]),
      ])
      assert.equal(started, false)
      const report = await supervisor.stop()
      assert.equal(report.verdict, "fail")
      assert.match(
        report.problems[0],
        /^could not start: replica-a exited \(exit status 75\)/,
      )
      nothingLeft(supervisor)
    })

    test("[EVALWORLD-017|test|deposed-exit-is-planned] exit 75 is planned only after that replica's store link was cut", async () => {
      const open = newSupervisor()
      await open.start([
        node(
          "replica-a",
          'console.log("ready"); setTimeout(() => process.exit(75), 50)',
          {},
          [],
          [75],
        ),
      ])
      await waitFor(() => open.events().some((event) => event.kind === "exited"))
      const unplanned = await open.stop()
      assert.equal(unplanned.verdict, "fail")
      assert.match(
        unplanned.problems[0],
        /^unplanned exit of replica-a \(exit status 75\)/,
      )
      nothingLeft(open)

      const go = join(scratch, "lease-cut")
      const cut = newSupervisor()
      await cut.start([
        node("link-a", 'console.log("ready"); setInterval(() => {}, 1e6)'),
        node(
          "replica-a",
          'console.log("ready"); const wait = () => { if (require("fs").existsSync(process.env.GO)) process.exit(75); else setTimeout(wait, 20) }; wait()',
          { GO: go },
          ["link-a"],
          [75],
        ),
      ])
      await cut.kill("link-a")
      writeFileSync(go, "1")
      await waitFor(() =>
        cut
          .events()
          .some((event) => event.kind === "exited" && event.name === "replica-a"),
      )
      assert.deepEqual(await cut.stop(), { verdict: "pass", problems: [] })
      nothingLeft(cut)

      const crashed = newSupervisor()
      await crashed.start([
        node("replica-b", 'console.log("ready"); setTimeout(() => process.exit(1), 50)'),
      ])
      await waitFor(() => crashed.events().some((event) => event.kind === "exited"))
      const report = await crashed.stop()
      assert.equal(report.verdict, "fail")
      assert.match(report.problems[0], /^unplanned exit of replica-b \(exit status 1\)/)
      nothingLeft(crashed)
    })

    test("[EVALWORLD-017|test|paused-lease-exit-is-planned] a paused replica's lease exit after it resumes is planned; without the pause it is a crash", async () => {
      const go = join(scratch, "paused-lease")
      const lease =
        'console.log("ready"); const wait = () => { if (require("fs").existsSync(process.env.GO)) process.exit(75); else setTimeout(wait, 20) }; wait()'
      const paused = newSupervisor()
      await paused.start([node("replica-a", lease, { GO: go }, [], [75])])
      const pid = paused.child("replica-a")?.pid as number
      paused.pause("replica-a")
      await waitFor(() => stateOf(pid).startsWith("T"))
      assert.throws(() => paused.pause("replica-a"), /not running unpaused/)
      writeFileSync(go, "1")
      const exit = paused.exited("replica-a", new AbortController().signal)
      paused.resume("replica-a")
      assert.throws(() => paused.resume("replica-a"), /not paused/)
      assert.deepEqual(await exit, { status: { code: 75, signal: null }, planned: true })
      assert.deepEqual(
        await paused.exited("replica-a", new AbortController().signal),
        { status: { code: 75, signal: null }, planned: true },
        "a process that already exited answers with that exit",
      )
      assert.throws(() => paused.resume("replica-a"), /not paused/)
      assert.deepEqual(
        paused
          .events()
          .map((event) => event.kind)
          .filter((kind) => kind === "paused" || kind === "resumed"),
        ["paused", "resumed"],
      )
      assert.deepEqual(await paused.stop(), { verdict: "pass", problems: [] })
      nothingLeft(paused)

      const never = join(scratch, "unpaused-lease")
      const unpaused = newSupervisor()
      await unpaused.start([node("replica-a", lease, { GO: never }, [], [75])])
      writeFileSync(never, "1")
      assert.deepEqual(await unpaused.exited("replica-a", new AbortController().signal), {
        status: { code: 75, signal: null },
        planned: false,
      })
      const report = await unpaused.stop()
      assert.equal(report.verdict, "fail")
      assert.match(report.problems[0], /^unplanned exit of replica-a \(exit status 75\)/)
      nothingLeft(unpaused)
    })

    test("waiting for a running process to exit stops with the abort and names the process", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "exit-abort") }),
      ])
      const abort = new AbortController()
      const waiting = supervisor.exited("gateway", abort.signal)
      abort.abort()
      await assert.rejects(waiting, /stopped waiting for gateway to exit/)
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      nothingLeft(supervisor)
    })

    test("[EVALWORLD-017|test|a-paused-process-is-woken-to-stop] stopping a paused process wakes it, so it stops on its own signal without escalation", async () => {
      const supervisor = newSupervisor({ graceMs: 5_000 })
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "paused-stop") }),
      ])
      supervisor.pause("gateway")
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      assert.ok(!supervisor.events().some((event) => event.kind === "escalated"))
      assert.ok(supervisor.events().some((event) => event.kind === "resumed"))
      nothingLeft(supervisor)
    })

    test("[EVALWORLD-017|test|a-paused-process-is-woken-to-stop] killing a paused process with SIGTERM wakes it to take the signal", async () => {
      const supervisor = newSupervisor({ graceMs: 5_000 })
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "paused-kill") }),
      ])
      supervisor.pause("gateway")
      assert.deepEqual(await supervisor.kill("gateway", "SIGTERM"), {
        code: 0,
        signal: null,
      })
      assert.ok(!supervisor.events().some((event) => event.kind === "escalated"))
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      nothingLeft(supervisor)
    })

    test("a pending kill is merged into the stop's request, so its exit stays planned", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "merged") }),
      ])
      const killed = supervisor.kill("gateway", "SIGKILL")
      const report = await supervisor.stop()
      assert.deepEqual(await killed, { code: null, signal: "SIGKILL" })
      assert.deepEqual(report, { verdict: "pass", problems: [] })
      nothingLeft(supervisor)
    })

    test("a kill the process ignores is escalated to SIGKILL after the grace period, and is planned", async () => {
      const supervisor = newSupervisor({ graceMs: 200 })
      await supervisor.start([node("gateway", STUBBORN)])
      assert.deepEqual(await supervisor.kill("gateway", "SIGTERM"), {
        code: null,
        signal: "SIGKILL",
      })
      assert.ok(supervisor.events().some((event) => event.kind === "escalated"))
      assert.deepEqual(await supervisor.stop(), { verdict: "pass", problems: [] })
      nothingLeft(supervisor)
    })

    test("a stop during start ends the start: nothing more is launched and start reports false", async () => {
      const supervisor = newSupervisor({ startTimeoutMs: 30_000 })
      const starting = supervisor.start([
        node("postgres", NEVER_READY),
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "never") }, ["postgres"]),
      ])
      await waitFor(() => supervisor.child("postgres") !== undefined)
      const report = await supervisor.stop()
      assert.equal(await starting, false)
      assert.equal(supervisor.child("gateway"), undefined)
      assert.equal(supervisor.phase(), "done")
      assert.equal(report.verdict, "pass")
      nothingLeft(supervisor)
    })

    test("StartFailureFails: a process never ready in time ends the run as could not start", async () => {
      const supervisor = newSupervisor({ startTimeoutMs: 200 })
      assert.equal(
        await supervisor.start([node("gateway", "setInterval(() => {}, 1e6)")]),
        false,
      )
      const report = await supervisor.stop()
      assert.match(report.problems[0], /^could not start: gateway was not ready in time/)
      nothingLeft(supervisor)
    })

    test("a restart is refused while the process still runs", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([
        node("gateway", OBEDIENT, { STOP_FILE: join(scratch, "refused") }),
      ])
      await assert.rejects(supervisor.restart("gateway"), /only after it exited/)
      assert.equal((await supervisor.stop()).verdict, "pass")
    })

    test("a failed check fails the run while the world itself was clean", async () => {
      const supervisor = newSupervisor()
      await supervisor.start([])
      supervisor.fail("the check failed")
      assert.deepEqual(await supervisor.stop(), {
        verdict: "fail",
        problems: ["the check failed"],
      })
    })

    test("a SIGINT to the runner stops every world and leaves nothing running", async () => {
      const stops = join(scratch, "interrupted")
      const world = new URL("./world.ts", import.meta.url).href
      const script = `
      import { startWorld, stopWorldsOnInterrupt } from ${JSON.stringify(world)}
      stopWorldsOnInterrupt()
      const ready = async (child, abort) => {
        while (!abort.aborted && !child.output().includes("ready")) await new Promise((done) => setTimeout(done, 10))
      }
      const variant = {
        name: "local",
        provides: [],
        capabilities: { hasPage: false, hasSimClock: false, needsRoot: false, hasPostgres: false },
        prepare: async () => ({
          gateway: { url: "http://127.0.0.1:1", ownerTokenFile: "/dev/null", directory: "/tmp" },
          records: { records: [], rows: async () => [] },
          dispose: async () => {},
          processes: [{
            name: "gateway",
            needs: [],
            command: process.execPath,
            args: ["-e", ${JSON.stringify(OBEDIENT)}],
            env: { PATH: process.env.PATH, NAME: "gateway", STOP_FILE: ${JSON.stringify(stops)} },
            ready,
          }],
        }),
      }
      const world = await startWorld({ needs: [], gateway: variant })
      console.log("up " + world.id)
      setInterval(() => {}, 1e6)
    `
      const runner = spawn(process.execPath, ["--input-type=module", "-e", script], {
        cwd: fileURLToPath(new URL(".", import.meta.url)),
        stdio: ["ignore", "pipe", "pipe"],
      })
      let output = ""
      runner.stdout.on("data", (chunk) => (output += chunk))
      runner.stderr.on("data", (chunk) => (output += chunk))
      while (!/up (\S+)/.test(output)) {
        if (runner.exitCode !== null) assert.fail(output)
        await wait(20)
      }
      const id = /up (\S+)/.exec(output)?.[1] ?? ""
      assert.equal(processes.left({ tag: id }).length, 1)
      runner.kill("SIGINT")
      const code = await new Promise<number | null>((done) =>
        runner.once("exit", (exitCode) => done(exitCode)),
      )
      assert.equal(code, 130, output)
      assert.deepEqual(readFileSync(stops, "utf8").trim().split("\n"), ["gateway"])
      assert.deepEqual(processes.left({ tag: id }), [])
    })
  },
)

describe("restarts and their listeners", { skip: process.platform === "win32" }, () => {
  test("a watcher sees the gateway exit; a restart with a change starts the first spec plus the change, and a later change replaces it rather than piling up", async () => {
    const supervisor = newSupervisor()
    const seen: string[] = []
    const stopWatching = supervisor.watch((event) => {
      if (event.kind === "exited") seen.push(`${event.name} planned=${event.planned}`)
    })
    const echo = `
console.log("args " + JSON.stringify(process.argv.slice(1)) + " env " + (process.env.EXTRA ?? "none"))
console.log("ready")
process.on("SIGTERM", () => process.exit(0))
setInterval(() => {}, 1e6)
`
    const spec: ProcessSpec = {
      ...node("gateway", echo),
      args: ["-e", echo, "--", "base"],
    }
    try {
      assert.equal(await supervisor.start([spec]), true)
      assert.match(supervisor.child("gateway")?.output() ?? "", /\["base"\] env none/)
      await supervisor.kill("gateway", "SIGTERM")
      await supervisor.restart("gateway", { args: ["--one"], env: { EXTRA: "1" } })
      assert.match(
        supervisor.child("gateway")?.output() ?? "",
        /\["base","--one"\] env 1/,
      )
      await supervisor.kill("gateway", "SIGTERM")
      await supervisor.restart("gateway", { args: ["--two"] })
      assert.match(
        supervisor.child("gateway")?.output() ?? "",
        /\["base","--two"\] env none/,
      )
      await supervisor.kill("gateway", "SIGTERM")
      await supervisor.restart("gateway")
      assert.match(
        supervisor.child("gateway")?.output() ?? "",
        /\["base","--two"\] env none/,
      )
      assert.deepEqual(seen, [
        "gateway planned=true",
        "gateway planned=true",
        "gateway planned=true",
      ])
      stopWatching()
      await supervisor.kill("gateway", "SIGTERM")
      assert.equal(seen.length, 3)
    } finally {
      const report = await supervisor.stop()
      assert.deepEqual(report.problems, [])
      nothingLeft(supervisor)
    }
  })

  test("a one-shot run is killed with its whole group when its abort fires, and leaves nothing behind", async () => {
    const tag = `test-${process.pid}-run-until`
    const abort = new AbortController()
    const running = processes.runUntil(
      {
        command: process.execPath,
        args: [
          "-e",
          `require("child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1e6)"], { stdio: "ignore" }); console.log("started"); setInterval(() => {}, 1e6)`,
        ],
        env: { PATH: process.env.PATH ?? "" },
        tag,
      },
      abort.signal,
    )
    await waitFor(() => processes.left({ tag }).length === 2)
    abort.abort()
    const result = await running
    assert.equal(result.status, null)
    assert.match(result.stdout, /started/)
    await waitFor(() => processes.left({ tag }).length === 0)
  })
})
