import assert from "node:assert/strict"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { story, systemProcesses } from "../../src/index.ts"

function nessaBinary(): string {
  const withExe = (candidate: string) =>
    process.platform === "win32" && !candidate.endsWith(".exe")
      ? `${candidate}.exe`
      : candidate
  for (const profile of ["stress", "eval"] as const) {
    const built = withExe(gatewayExecutable(undefined, process.env, repoRoot, profile))
    if (existsSync(built)) return built
  }
  throw new Error("nessa binary not built; run cargo build -p nessa-server")
}

const INSTALL_METHOD = /"agents\.install/

function sourcesNaming(directory: string, pattern: RegExp): string[] {
  return readdirSync(join(repoRoot, directory), { recursive: true, encoding: "utf8" })
    .filter((file) => /\.(ts|tsx)$/.test(file))
    .map((file) => join(directory, file))
    .filter((file) => pattern.test(readFileSync(join(repoRoot, file), "utf8")))
}

export default story(
  {
    rule: "RUNUPD-008",
    scenario: "install-methods-gone",
    needs: ["world.local"],
    world: {},
  },
  async ({ world, abort }) => {
    for (const file of [
      "protocol/product/meta.json",
      ...["people", "machines", "sessions", "work", "cloud", "desk"].flatMap((area) => [
        `protocol/product/areas/${area}/manifest.json`,
        `protocol/product/areas/${area}/surface-hints.json`,
      ]),
      "packages/nessa-client/src/generated/product.ts",
    ])
      assert.doesNotMatch(
        readFileSync(join(repoRoot, file), "utf8"),
        INSTALL_METHOD,
        file,
      )

    assert.deepEqual(
      [
        ...sourcesNaming("src", /agents\.install|AgentInstallations/),
        ...sourcesNaming("packages/nessa-client/src", /agents\.install/),
      ],
      [],
      "the desktop and client name no install method",
    )

    const processes = systemProcesses()
    const install = await processes.runUntil(
      {
        command: nessaBinary(),
        args: ["install-agent", "opencode"],
        cwd: repoRoot,
        env: process.env as Record<string, string>,
        tag: `install-agent-${world.id}`,
      },
      abort,
    )
    assert.notEqual(install.status, 0, "install-agent is still a command")
    assert.equal(
      install.stdout,
      "",
      `a refused command wrote to stdout: ${install.stdout}`,
    )
    assert.doesNotMatch(install.stderr, /install-agent/)
  },
)
