import assert from "node:assert/strict"
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"

type Readiness = { readonly id: string; readonly readiness: string }

export default story(
  {
    rule: "AGENT-038",
    scenario: "registry-standard-agent-sign-in",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")
    const { ControlFile } = await import("@nessalabs/mock-agents")
    const quokka = await standInProgram(world.controlDir, QUOKKA)
    const signedOut = join(quokka.control, ControlFile.SessionNew)
    const launches = () => {
      const file = join(quokka.control, ControlFile.Launches)
      return existsSync(file)
        ? readFileSync(file, "utf8").split("\n").filter((line) => line.trim() !== "").length
        : 0
    }
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()
    const offered = await waitFor(
      async () =>
        (await client.agents.describe()).agents.find((agent) => agent.name === QUOKKA),
      (agent) => agent !== undefined,
      abort,
      "the catalog's quokka to be described",
    )
    await client.agents.setEnabled(
      QUOKKA,
      { enabled: true, launchDigest: offered?.launch?.launchDigest ?? "" },
      "enable-quokka",
    )

    const route = new URL("/onboarding/agents", served.url).href
    const onRoute = async () => {
      const response = await fetch(route, { headers: { accept: "application/json" } })
      if (response.status !== 200) return undefined
      const body = (await response.json()) as { agents: readonly Readiness[] }
      return body.agents.find((each) => each.id === QUOKKA)?.readiness
    }
    const recheck = async (requestId: string) =>
      await waitFor(
        async () => {
          try {
            return await client.agents.recheckRuntimes(requestId, QUOKKA)
          } catch {
            return undefined
          }
        },
        (answer) => answer !== undefined,
        abort,
        `Re-check ${requestId} to be accepted`,
      )

    await waitFor(
      onRoute,
      (readiness) => readiness === "needs-authentication",
      abort,
      "the enabled quokka to be listed as not known to be signed in",
    )
    assert.equal(launches(), 0, "reading setup starts nothing")
    for (let read = 0; read < 3; read += 1) await onRoute()
    assert.equal(launches(), 0, "reading setup again starts nothing")

    writeFileSync(signedOut, "")
    await recheck("recheck-signed-out")
    await waitFor(
      async () => launches(),
      (count) => count >= 1,
      abort,
      "the Re-check to open one session on quokka",
    )
    await waitFor(
      onRoute,
      (readiness) => readiness === "needs-authentication",
      abort,
      "a signed-out quokka to need signing in",
    )

    rmSync(signedOut, { force: true })
    const before = launches()
    await recheck("recheck-signed-in")
    await waitFor(
      onRoute,
      (readiness) => readiness === "ready",
      abort,
      "a quokka that opened a session to be ready",
    )
    assert.ok(launches() > before, "readiness came from a new session")

    const settled = launches()
    await client.agents.runtimeStatus()
    await client.agents.runtimeStatus()
    await new Promise((resolve) => setTimeout(resolve, 500))
    assert.equal(launches(), settled, "a status read does not ask a ready agent again")
    assert.equal(await onRoute(), "ready")
  },
)
