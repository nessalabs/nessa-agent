import { strict as assert } from "node:assert"
import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, describe, test } from "node:test"
import { systemProcesses } from "../src/process.ts"
import { realTimer } from "../src/time.ts"
import { casesOf, type Invocation } from "./cases.ts"
import {
  invocationTag,
  parseLegacyArgs,
  runInvocation,
  runnerArgs,
  type LegacyDeps,
} from "./run.ts"

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-legacy-run-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

const deps = (interrupt?: AbortSignal): LegacyDeps => ({
  processes: systemProcesses(),
  timer: realTimer(),
  env: { PATH: process.env.PATH ?? "" },
  repoRoot: scratch,
  evalRoot: scratch,
  interrupt,
})

const check = (script: string): Invocation => ({
  suite: "LEGACY-checks",
  names: ["a-check"],
  command: process.execPath,
  args: ["-e", script],
  writesReport: false,
  takesEvidence: false,
})

let runs = 0
const run = (
  script: string,
  options: { timeoutMs?: number; interrupt?: AbortSignal } = {},
) => {
  runs += 1
  return runInvocation(
    check(script),
    join(scratch, `run-${runs}.json`),
    deps(options.interrupt),
    {
      tag: invocationTag("turns", runs),
      timeoutMs: options.timeoutMs ?? 30_000,
    },
  )
}

function alive(pid: number): boolean {
  const state = spawnSync("ps", ["-o", "stat=", "-p", String(pid)], { encoding: "utf8" })
  const text = state.stdout.trim()
  return state.status === 0 && text.length > 0 && !text.startsWith("Z")
}

const resultOf = async (outcome: ReturnType<typeof run>, invocation = check("")) =>
  casesOf("turns", invocation, await outcome)[0].result

describe(
  "legacy invocations run under the supervisor",
  { skip: process.platform === "win32" && "the world runs on Linux and macOS" },
  () => {
    test("a runner that takes --evidence gets a folder beside its report, outside its temporary root", async () => {
      const argv = join(scratch, "argv.json")
      const runner = join(scratch, "runner.cjs")
      writeFileSync(
        runner,
        `require("fs").writeFileSync(${JSON.stringify(argv)}, JSON.stringify(process.argv.slice(2)))`,
      )
      const invocation: Invocation = {
        ...check(""),
        args: [runner],
        writesReport: true,
        takesEvidence: true,
      }
      const reportPath = join(scratch, "turns-LEGACY-stress-0.json")
      assert.deepEqual(runnerArgs(invocation, reportPath).slice(1), [
        "--out",
        reportPath,
        "--evidence",
        join(scratch, "turns-LEGACY-stress-0"),
      ])
      await runInvocation(invocation, reportPath, deps(), {
        tag: invocationTag("turns", 99),
        timeoutMs: 30_000,
      })
      assert.deepEqual(JSON.parse(readFileSync(argv, "utf8")), [
        "--out",
        reportPath,
        "--evidence",
        join(scratch, "turns-LEGACY-stress-0"),
      ])
      assert.deepEqual(runnerArgs(check(""), reportPath), ["-e", ""])
    })

    test("each invocation's tag is unique", () => {
      assert.notEqual(invocationTag("turns", 0), invocationTag("turns", 0))
    })

    test("--timeout takes minutes, 90 by default", () => {
      assert.equal(parseLegacyArgs([]).timeoutMinutes, 90)
      assert.equal(parseLegacyArgs(["--timeout", "5"]).timeoutMinutes, 5)
      assert.throws(
        () => parseLegacyArgs(["--timeout", "soon"]),
        /--timeout takes minutes/,
      )
    })

    test("negative control: a runner that exits by itself is read from its exit", async () => {
      assert.deepEqual(await resultOf(run("process.exit(0)")), { status: "passed" })
      assert.equal((await resultOf(run("process.exit(1)"))).status, "failed")
    })

    test("a runner past its timeout is stopped and its cases fail", async () => {
      const result = await resultOf(run("setInterval(() => {}, 1e6)", { timeoutMs: 200 }))
      assert.equal(result.status, "failed")
      assert.match(result.status === "failed" ? result.message : "", /^timed out after/)
    })

    test("a runner that leaves a process outside its group fails, and the process is killed", async () => {
      const pidFile = join(scratch, "leaked.pid")
      const script = `
        const child = require("child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1e6)"], { detached: true, stdio: "ignore" })
        child.unref()
        require("fs").writeFileSync(${JSON.stringify(pidFile)}, String(child.pid))
      `
      const result = await resultOf(run(script))
      assert.equal(result.status, "failed")
      assert.match(
        result.status === "failed" ? result.message : "",
        /^the runner left processes running:\nleft running: pid \d+ /,
      )
      assert.ok(!alive(Number(readFileSync(pidFile, "utf8"))))
    })

    test("a runner that leaves an untagged process in its temporary folder fails, and the process is killed", async () => {
      const pidFile = join(scratch, "untagged.pid")
      const script = `
        const child = require("child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1e6)"], { detached: true, stdio: "ignore", env: {}, cwd: process.env.TMPDIR })
        child.unref()
        require("fs").writeFileSync(${JSON.stringify(pidFile)}, String(child.pid))
      `
      const result = await resultOf(run(script))
      assert.equal(result.status, "failed")
      assert.match(
        result.status === "failed" ? result.message : "",
        /^the runner left processes running:\nleft running: pid \d+ /,
      )
      assert.ok(!alive(Number(readFileSync(pidFile, "utf8"))))
    })

    test("a runner that names its temporary folder in an untagged child's arguments fails, and the child is killed", async () => {
      const pidFile = join(scratch, "argv.pid")
      const script = `
        const child = require("child_process").spawn(process.execPath, ["-e", "setInterval(() => {}, 1e6)", require("path").join(process.env.TMPDIR, "gateway")], { detached: true, stdio: "ignore", env: {}, cwd: "/" })
        child.unref()
        require("fs").writeFileSync(${JSON.stringify(pidFile)}, String(child.pid))
      `
      const result = await resultOf(run(script))
      assert.equal(result.status, "failed")
      assert.ok(!alive(Number(readFileSync(pidFile, "utf8"))))
    })

    test("each invocation's temporary folder is removed after it runs", async () => {
      const seen = join(scratch, "tmpdir.txt")
      await resultOf(
        run(`require("fs").writeFileSync(${JSON.stringify(seen)}, process.env.TMPDIR)`),
      )
      const folder = readFileSync(seen, "utf8")
      assert.match(folder, /nessa-eval-legacy-turns-/)
      assert.ok(!existsSync(folder))
    })

    test("an interrupt stops the runner and fails its cases", async () => {
      const interrupt = new AbortController()
      const outcome = run("setInterval(() => {}, 1e6)", { interrupt: interrupt.signal })
      setTimeout(() => interrupt.abort("SIGINT"), 100)
      const result = await resultOf(outcome)
      assert.equal(result.status, "failed")
      assert.match(result.status === "failed" ? result.message : "", /^interrupted/)
    })
  },
)
