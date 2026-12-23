import { randomUUID } from "node:crypto"
import { readFileSync, rmSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { NotReachedError } from "../src/api.ts"
import { waitFor, type PersonClient } from "../src/index.ts"

export const OPENCODE_VERSION: string = JSON.parse(
  readFileSync(join(repoRoot, "catalog/runtimes.json"), "utf8"),
).agents.opencode.bands[0].maxTestedCliVersion

export function foundProgramsFolder(): string {
  return join(repoRoot, "target/eval-found", randomUUID())
}

export async function settledOpencode(client: PersonClient, abort: AbortSignal) {
  await client.calls.agents.checkRuntimes(
    { agent: "opencode" },
    { requestId: randomUUID() },
  )
  const status = await waitFor(
    async () =>
      (await client.calls.agents.listRuntimes()).agents.find(
        (each) => each.agent === "opencode",
      ),
    (each) => each !== undefined && each.state !== "resolving" && !each.provisional,
    abort,
    "OpenCode's status to settle",
  )
  if (status === undefined) throw new Error("runtimeStatus names no OpenCode")
  return status
}

export function refuseWhenFoundElsewhere(path: string | undefined, base: string): void {
  if (path !== undefined && !path.startsWith(base))
    throw new NotReachedError(
      ["world.local"],
      `this computer has its own opencode at ${path}, ahead of the planted one`,
    )
}

export function removeFolder(base: string): void {
  rmSync(base, { recursive: true, force: true })
}
