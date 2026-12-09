import assert from "node:assert/strict"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { story, systemProcesses } from "../../src/index.ts"

const PINNED = process.platform !== "win32"

function unserved(stderr: string): boolean {
  return stderr.includes("no tested opencode release this machine can run")
}

function unreachable(stderr: string): boolean {
  return stderr.includes("could not reach the release archive")
}

function withoutAvx2(
  processes: ReturnType<typeof systemProcesses>,
  tag: string,
): boolean {
  if (process.arch !== "x64" && process.arch !== "ia32") return false
  try {
    if (process.platform === "linux") {
      return !/^flags\s*:.*\bavx2\b/m.test(readFileSync("/proc/cpuinfo", "utf8"))
    }
    if (process.platform === "darwin") {
      const probe = processes.run(
        "/usr/sbin/sysctl",
        ["-n", "machdep.cpu.leaf7_features"],
        process.env as Record<string, string>,
        tag,
      )
      return probe.status === 0 && !/\bAVX2\b/.test(probe.stdout)
    }
  } catch {
    return false
  }
  return false
}

const REFUSALS: readonly (readonly [string, boolean, boolean])[] = [
  [
    "could not reach the release archive: connection reset; nothing was installed, try again",
    true,
    false,
  ],
  [
    "could not store the release archive: No space left on device; nothing was installed, try again",
    false,
    false,
  ],
  [
    "the release archive was refused with status 404; the pinned release may have been withdrawn (404)",
    false,
    false,
  ],
  [
    "the archive is not the pinned one; nothing was installed and this is not worth retrying",
    false,
    false,
  ],
  [
    "nessa has no tested opencode release this machine can run: it is linux-x86_64 with gnu and no avx2, and the opencode builds for linux-x86_64 need gnu and avx2, or musl and avx2",
    false,
    true,
  ],
  [
    "no tested release for linux-x86_64 with gnu and no avx2; nothing was installed, and nothing will be until nessa ships a build this machine can run",
    false,
    false,
  ],
]

type InstallReport = {
  readonly agent: string
  readonly version: string
  readonly executable: string
  readonly downloaded: boolean
}

function parseReport(run: {
  readonly status: number | null
  readonly stdout: string
  readonly stderr: string
}): InstallReport {
  assert.equal(run.status, 0, `install failed: ${run.stderr}`)
  assert.ok(
    run.stdout.endsWith("\n"),
    `the report is not a line: ${JSON.stringify(run.stdout)}`,
  )
  assert.equal(
    run.stdout.trimEnd().split("\n").length,
    1,
    `stdout is more than the report: ${JSON.stringify(run.stdout)}`,
  )
  return JSON.parse(run.stdout) as InstallReport
}

function resolveNessaBinary(): string {
  const withExe = (candidate: string) =>
    process.platform === "win32" && !candidate.endsWith(".exe")
      ? `${candidate}.exe`
      : candidate
  const stress = withExe(gatewayExecutable(undefined, process.env, repoRoot, "stress"))
  if (existsSync(stress)) return stress
  const evalBinary = withExe(gatewayExecutable(undefined, process.env, repoRoot, "eval"))
  if (existsSync(evalBinary)) return evalBinary
  throw new Error("nessa binary not built; run cargo build -p nessa-server")
}

export default story(
  {
    rule: "AGENTSEL-010",
    scenario: "install-agent-cli-contract",
    needs: ["world.local"],
    world: {},
  },
  async ({ world, abort }) => {
    for (const [message, registry, machine] of REFUSALS) {
      assert.equal(
        unreachable(message),
        registry,
        `${registry ? "must" : "must not"} be treated as an unreachable registry: ${message}`,
      )
      assert.equal(
        unserved(message),
        machine,
        `${machine ? "must" : "must not"} be treated as a machine nothing is pinned for: ${message}`,
      )
    }

    const binary = resolveNessaBinary()
    const processes = systemProcesses()
    const directory = mkdtempSync(join(tmpdir(), "nessa-install-eval-"))
    const dataDir = join(directory, "data")
    const env: Record<string, string> = {
      ...(process.env as Record<string, string>),
      NESSA_DATA_DIR: dataDir,
      NESSA_INSTANCE: "install-eval",
      NESSA_STAGE: "ci",
    }
    const install = (...args: string[]) =>
      processes.runUntil(
        {
          command: binary,
          args: ["install-agent", ...args],
          cwd: repoRoot,
          env,
          tag: `install-agent-${world.id}`,
        },
        abort,
      )

    try {
      const unknown = await install("gemini")
      assert.equal(unknown.status, 25, `expected the agent exit code: ${unknown.stderr}`)
      assert.equal(unknown.stdout, "", `a refusal wrote to stdout: ${unknown.stdout}`)
      assert.match(unknown.stderr, /gemini is not an agent nessa installs/)

      const missing = await install()
      assert.notEqual(missing.status, 0)
      assert.equal(
        missing.stdout,
        "",
        `a usage refusal wrote to stdout: ${missing.stdout}`,
      )
      assert.match(missing.stderr, /install-agent takes one agent name/)

      const hostile = await install("../opencode")
      assert.notEqual(hostile.status, 0)
      assert.equal(
        hostile.stdout,
        "",
        `a rejected name wrote to stdout: ${hostile.stdout}`,
      )

      const installed = await install("opencode")
      if (!PINNED) {
        assert.notEqual(installed.status, 0, `opencode installed on ${process.platform}`)
        assert.match(installed.stderr, /no tested opencode release/)
        assert.equal(
          installed.stdout,
          "",
          `a refusal wrote to stdout: ${installed.stdout}`,
        )
      } else if (installed.status !== 0 && unserved(installed.stderr)) {
        assert.ok(
          withoutAvx2(processes, `avx2-probe-${world.id}`),
          `install-agent refused a machine nothing here found a reason to refuse: ${installed.stderr.trim()}`,
        )
        assert.equal(
          installed.status,
          25,
          `expected the agent exit code: ${installed.stderr}`,
        )
        assert.equal(
          installed.stdout,
          "",
          `a refusal wrote to stdout: ${installed.stdout}`,
        )
      } else if (installed.status !== 0 && unreachable(installed.stderr)) {
        assert.equal(
          installed.stdout,
          "",
          `a refusal wrote to stdout: ${installed.stdout}`,
        )
      } else {
        const first = parseReport(installed)
        assert.equal(first.agent, "opencode")
        assert.match(first.version, /^\d+\.\d+\.\d+/)
        assert.ok(first.executable.startsWith(dataDir), first.executable)
        assert.equal(first.downloaded, true)

        const second = parseReport(await install("opencode"))
        assert.deepEqual(second, { ...first, downloaded: false })
      }
    } finally {
      rmSync(directory, { recursive: true, force: true })
    }
  },
)
