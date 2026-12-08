import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import { setTimeout as wait } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import type { ChildProcessHandle, ProcessSpec } from "./api.ts"
import { systemProcesses } from "./process.ts"
import { createSupervisor, type Supervisor } from "./supervisor.ts"
import { realTimer } from "./time.ts"

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-supervisor-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

const processes = systemProcesses()
let worlds = 0

function newSupervisor(
  options: { graceMs?: number; startTimeoutMs?: number } = {},
): Supervisor {
  worlds += 1
  return createSupervisor({
    worldId: `test-${process.pid}-${worlds}`,
    processes,
    timer: realTimer(),
    graceMs: options.graceMs ?? 2_000,
    killWaitMs: 2_000,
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

function node(
  name: string,
  script: string,
  env: Record<string, string> = {},
  needs: string[] = [],
): ProcessSpec {
  return {
    name,
    needs,
    command: process.execPath,
    args: ["-e", script],
    env: { PATH: process.env.PATH ?? "", NAME: name, ...env },
    ready: (child, abort) => printed(child, "ready", abort),
  }
}

function alive(pid: number): boolean {
  const state = spawnSync("ps", ["-o", "stat=", "-p", String(pid)], { encoding: "utf8" })
  const text = state.stdout.trim()
  return state.status === 0 && text.length > 0 && !text.startsWith("Z")
}

function nothingLeft(supervisor: Supervisor) {
  assert.deepEqual(processes.tagged(supervisor.worldId), [])
}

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
      assert.equal(processes.tagged(id).length, 1)
      runner.kill("SIGINT")
      const code = await new Promise<number | null>((done) =>
        runner.once("exit", (exitCode) => done(exitCode)),
      )
      assert.equal(code, 130, output)
      assert.deepEqual(readFileSync(stops, "utf8").trim().split("\n"), ["gateway"])
      assert.deepEqual(processes.tagged(id), [])
    })
  },
)
