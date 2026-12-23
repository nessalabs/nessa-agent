import assert from "node:assert/strict"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"

type Readiness = { readonly id: string; readonly readiness: string }

export default story(
  {
    rule: "AGENT-038",
    scenario: "registry-standard-agent-sign-in",
    needs: ["world.local", "catalog.agents", "agent.mock"],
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
        ? readFileSync(file, "utf8")
            .split("\n")
            .filter((line) => line.trim() !== "").length
        : 0
    }
    const processes = systemProcesses()
    const checking = () =>
      processes
        .left({ tag: `standard-sign-in-${world.id}`, root: dirname(quokka.control) })
        .some((found) => found.command.includes(quokka.control))
    const checked = async (what: string) => {
      await waitFor(
        async () => checking(),
        (running) => !running,
        abort,
        what,
      )
      await new Promise((resolve) => setTimeout(resolve, 500))
    }
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()
    const offered = await waitFor(
      async () =>
        (await client.calls.agents.listDetails()).agents.find(
          (agent) => agent.name === QUOKKA,
        ),
      (agent) => agent !== undefined,
      abort,
      "the catalog's quokka to be described",
    )
    await client.calls.agents.setEnabled(
      { agent: QUOKKA, enabled: true, launchDigest: offered?.launch?.launchDigest ?? "" },
      { requestId: "enable-quokka" },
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
            return await client.calls.agents.checkRuntimes(
              { agent: QUOKKA },
              { requestId },
            )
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

    await recheck("recheck-signed-in")
    await waitFor(
      onRoute,
      (readiness) => readiness === "ready",
      abort,
      "a quokka that opened a session to be ready",
    )
    assert.ok(launches() >= 1, "readiness came from a session on quokka")

    writeFileSync(signedOut, "")
    const before = launches()
    await recheck("recheck-signed-out")
    await waitFor(
      async () => launches(),
      (count) => count > before,
      abort,
      "the Re-check to open a new session on quokka",
    )
    await checked("the signed-out check to end its session")
    assert.equal(
      await onRoute(),
      "needs-authentication",
      "the same quokka, now refusing sessions for sign-in, is no longer ready",
    )

    const settled = launches()
    await client.calls.agents.listRuntimes()
    await client.calls.agents.listRuntimes()
    await new Promise((resolve) => setTimeout(resolve, 2_000))
    assert.equal(
      launches(),
      settled,
      "status reads do not ask again for a launch already answered",
    )
    assert.equal(await onRoute(), "needs-authentication")
  },
)
