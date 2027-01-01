import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, seededRandom, story, waitFor } from "../../src/index.ts"
import { ownerConnection } from "../../issues/client.ts"
import { sameAsk } from "../../src/client-steps.ts"

const STEPS = 12
const RECONNECT = { maxAttempts: 60 }

export default story(
  {
    rule: "ARTSTORE-028",
    scenario: "an-artifact-across-cuts-and-restarts",
    needs: ["world.local", "agent.mock", "fault.kill", "fault.proxy", "artifacts.list"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  ({ world, seed, abort }) => {
    const { clientUrl, ...direct } = world.gateway!
    return ownerConnection(
      { ...direct, url: clientUrl },
      "follow-artifact",
      async (client) => {
        const random = seededRandom(seed)
        const told: number[] = []
        const states: string[] = []
        const statesBefore: number[] = []
        const answered = <T>(call: () => Promise<T>, what: string) =>
          waitFor(() => call().catch(() => undefined), Boolean, abort, what) as Promise<T>
        let named = 0
        const name = () => `plan ${named}.md`
        const made = { requestId: randomUUID(), name: name(), place: {} }
        const { artifactId, revision: first } = await client.artifacts.createBlank(
          ...sameAsk(made),
        )
        const following = (async () => {
          const onState = (state: string) => states.push(state)
          for await (const { changes } of client.artifacts.follow(artifactId, {
            onState,
          }))
            for (const { revision: change } of changes) {
              told.push(change)
              statesBefore.push(states.length)
            }
        })()
        let newest = first
        const reached = () =>
          Promise.race([
            following,
            waitFor(
              () => told.at(-1),
              (change) => change === newest,
              abort,
              `the artifact at change ${newest}`,
            ),
          ])
        const change = async () => {
          const expectedName = name()
          named += 1
          const ask = {
            requestId: randomUUID(),
            artifactId,
            ifName: expectedName,
            name: name(),
          }
          const placed = await answered(
            () => client.artifacts.rename(...sameAsk(ask)),
            "a rename",
          )
          assert.ok(placed.revision > newest)
          newest = placed.revision
        }
        const cut = async () => {
          await world.faults.proxy.drop()
          await world.faults.proxy.heal()
        }
        const stall = async () => {
          await world.faults.proxy.stall()
          const changing = change()
          await world.faults.proxy.heal()
          await changing
        }
        const restart = async () => {
          await world.faults.kill("gateway", "SIGKILL")
          await world.faults.restart("gateway")
        }
        const faults = [cut, stall, restart, async () => {}]
        await reached()
        for (let step = 0; step < STEPS; step++) {
          const fault = faults[step] ?? random.pick(faults)
          const before = random.int(2) === 0
          if (before) await change()
          await fault()
          if (!before) await change()
          if (random.int(2) === 0) await reached()
        }
        await reached()
        for (const [at, later] of told.entries()) {
          const earlier = told[at - 1]
          if (earlier === undefined) continue
          assert.ok(earlier <= later, "never told an older change")
          if (statesBefore[at - 1] === statesBefore[at]) assert.notEqual(earlier, later)
        }
        assert.ok(states.includes("waiting"), "a cut connection shows")
        assert.equal(states.at(-1), "live")
        const gone = { requestId: randomUUID(), artifactId }
        await answered(
          () => client.artifacts.delete(...sameAsk(gone)),
          "the artifact's removal",
        )
        await assert.rejects(following, { code: "artifact_not_found" })
      },
      RECONNECT,
    )
  },
)
