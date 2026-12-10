import assert from "node:assert/strict"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { story } from "../../src/index.ts"

const STORE_NAMES = [
  "agent-releases.json",
  "installation-delivery/agent-install",
  "ManagedRuntimes",
  "InstallAgentRuntime",
]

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

function sourcesNaming(directory: string, extensions: RegExp): string[] {
  return readdirSync(join(repoRoot, directory), { recursive: true, encoding: "utf8" })
    .filter((file) => extensions.test(file))
    .map((file) => join(directory, file))
    .filter((file) => {
      const text = readFileSync(join(repoRoot, file), "utf8")
      return STORE_NAMES.some((name) => text.includes(name))
    })
}

export default story(
  {
    rule: "HOSTRT-029",
    scenario: "nothing-downloads",
    needs: ["world.local"],
    world: {},
  },
  async () => {
    assert.doesNotMatch(
      readFileSync(join(repoRoot, "Cargo.toml"), "utf8"),
      /nessa-agent-install/,
      "the workspace still builds the agent installer",
    )
    assert.deepEqual(
      [...sourcesNaming("crates", /\.rs$/), ...sourcesNaming("src", /\.(ts|tsx)$/)],
      [],
      "a source still names the managed agent store",
    )
    const binary = readFileSync(nessaBinary())
    for (const name of STORE_NAMES)
      assert.equal(binary.includes(name), false, `the nessa binary still carries ${name}`)
  },
)
