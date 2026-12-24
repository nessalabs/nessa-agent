import assert from "node:assert/strict"
import { gateway, mock, story, type PersonClient } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  writeOverride,
} from "../pages/catalog-override.ts"
import { waitFor } from "../../src/index.ts"

type Listed = Awaited<ReturnType<PersonClient["agents"]["list"]>>

export default story(
  {
    rule: "CATALOG-011",
    scenario: "list-carries-catalog-status",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const frames: Listed[] = []
    const stopping = new AbortController()
    const following = (async () => {
      const { signal } = stopping
      for await (const { changes } of client.agents.follow({ signal }))
        frames.push(...changes)
    })()
    try {
      const first = await waitFor(
        () => frames.at(-1),
        (frame) => frame !== undefined,
        abort,
        "the agents as they are",
      )
      assert.ok(first)
      assert.equal(first.catalog.source, "baseline")
      assert.ok(first.catalog.revision >= 2)
      assert.equal(first.catalog.overrideState, "none")
      assert.equal(first.catalog.overrideProblem, undefined)

      writeOverride(world.gateway.namespace, addedModelOverride())
      const pushed = await waitFor(
        () => frames.at(-1),
        (frame) => frame !== undefined && addedModel(frame) !== undefined,
        abort,
        "the agents after the override",
      )
      assert.ok(pushed)
      assert.ok(pushed.snapshotId > first.snapshotId)
      assert.equal(pushed.catalog.overrideState, "applied")
      const model = addedModel(pushed)?.model
      assert.deepEqual(
        model?.effortLevels,
        ["low", "high"],
        `${ADDED_MODEL} effort levels`,
      )
      assert.equal(model?.fastMode, true)
      const listed = await client.calls.agents.list()
      assert.equal(
        listed.snapshotId,
        pushed.snapshotId,
        "agents.list answers the same snapshot",
      )
    } finally {
      stopping.abort()
      await following
    }
  },
)
