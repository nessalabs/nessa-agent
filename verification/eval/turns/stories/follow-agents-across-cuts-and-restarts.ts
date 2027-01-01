import assert from "node:assert/strict"
import { gateway, mock, seededRandom, story, waitFor } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModelOverride,
  writeOverride,
} from "../pages/catalog-override.ts"
import { ownerConnection } from "../../issues/client.ts"
import type { PersonClient } from "../../src/index.ts"

type Listed = Awaited<ReturnType<PersonClient["agents"]["list"]>>

const STEPS = 12
const RECONNECT = { maxAttempts: 60 }

export default story(
  {
    rule: "FOLLOW-022",
    scenario: "agents-across-cuts-and-restarts",
    needs: ["world.local", "agent.mock", "fault.kill", "fault.proxy"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  ({ world, seed, abort }) => {
    const { clientUrl, ...direct } = world.gateway!
    return ownerConnection(
      { ...direct, url: clientUrl },
      "follow-agents",
      async (client) => {
        const { namespace } = direct
        const random = seededRandom(seed)
        const told: Listed[] = []
        const states: string[] = []
        const statesBefore: number[] = []
        const stopping = new AbortController()
        const following = (async () => {
          const { signal } = stopping
          const onState = (state: string) => states.push(state)
          for await (const { changes } of client.agents.follow({ signal, onState }))
            for (const change of changes) {
              told.push(change)
              statesBefore.push(states.length)
            }
        })()
        const shown = (listed: Listed) =>
          listed.items
            .flatMap(({ models }) => models)
            .find(({ modelId }) => modelId === ADDED_MODEL)?.displayName
        const reaches = (name: string) =>
          Promise.race([
            following,
            waitFor(
              () => told.at(-1),
              (listed) => listed !== undefined && shown(listed) === name,
              abort,
              `the agents with ${name}`,
            ),
          ])
        const faults = {
          cut: async () => {
            await world.faults.proxy.drop()
            await world.faults.proxy.heal()
          },
          stall: async () => {
            await world.faults.proxy.stall()
            change()
            await world.faults.proxy.heal()
          },
          restart: async () => {
            await world.faults.kill("gateway", "SIGKILL")
            change()
            await world.faults.restart("gateway")
          },
          nothing: async () => {},
        }
        let changes = 0
        const name = () => `Followed ${changes}`
        const change = () => {
          changes += 1
          const document = addedModelOverride()
          document.models[0].displayName = name()
          writeOverride(namespace, document)
        }
        change()
        await reaches(name())
        const quiet = told.length
        await faults.cut()
        await waitFor(
          () => told.length,
          (length) => length > quiet,
          abort,
          "the unchanged agents after a cut",
        )
        const plan = [faults.cut, faults.stall, faults.restart]
        for (let step = 0; step < STEPS; step++) {
          const fault = plan[step] ?? random.pick(Object.values(faults))
          const before = random.int(2) === 0
          if (before) change()
          await fault()
          if (!before) change()
          if (random.int(2) === 0) await reaches(name())
        }
        await reaches(name())
        const listed = await client.agents.list()
        assert.deepEqual(told.at(-1), listed)
        for (const [at, later] of told.entries()) {
          const earlier = told[at - 1]
          if (earlier?.gatewayEpoch !== later.gatewayEpoch) continue
          assert.ok(earlier.snapshotId <= later.snapshotId, "never told an older answer")
          if (statesBefore[at - 1] === statesBefore[at])
            assert.notDeepEqual(earlier, later)
        }
        assert.ok(new Set(told.map(({ gatewayEpoch }) => gatewayEpoch)).size > 1)
        assert.ok(states.includes("waiting"), "a cut connection shows")
        assert.equal(states.at(-1), "live")
        stopping.abort()
        await following
      },
      RECONNECT,
    )
  },
)
