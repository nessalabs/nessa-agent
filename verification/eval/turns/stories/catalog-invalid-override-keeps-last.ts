import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../pages/catalog-override.ts"

type Line = {
  readonly by?: string
  readonly event: string
  readonly details?: { readonly cause?: string }
}

const runsLog = (namespace: string) =>
  readFileSync(join(namespace, "logs", "runs.log"), "utf8")

function catalogEvents(namespace: string): string[] {
  return runsLog(namespace)
    .split("\n")
    .filter((line) => line.endsWith("}"))
    .map((line) => JSON.parse(line) as Line)
    .filter(({ event }) => event.startsWith("catalog."))
    .map(({ by, event, details }) => `${by} ${event} ${details?.cause}`)
}

const toldWhen = (namespace: string, count: number, abort: AbortSignal) =>
  waitFor(
    async () => catalogEvents(namespace),
    (told) => told.length >= count,
    abort,
    `${count} events of the catalog in the log`,
  )

export default story(
  {
    rule: "CATALOG-005",
    scenario: "invalid-override-keeps-last",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const namespace = world.gateway.namespace
    const client = await people.owner.app()
    writeOverride(namespace, addedModelOverride())
    await listedWhen(
      client,
      (listed) => addedModel(listed) !== undefined,
      abort,
      "the valid override applied",
    )

    writeOverride(namespace, { ...addedModelOverride(), approvalModes: ["full"] })
    const refused = await listedWhen(
      client,
      (listed) => listed.catalog.overrideState === "invalid",
      abort,
      "the invalid override reported",
    )
    assert.match(refused.catalog.overrideProblem ?? "", /approvalModes/)
    assert.ok(addedModel(refused), "the last accepted override still holds")
    const seen = await toldWhen(namespace, 2, abort)
    assert.deepEqual(seen, [
      "catalog_check catalog.change_accepted override_file_changed",
      "catalog_check catalog.change_refused override_file_changed",
    ])

    await world.server.restart()
    const restarted = await (
      await people.owner.connect({ app: true })
    ).calls.agents.list()
    assert.equal(restarted.catalog.overrideState, "invalid")
    assert.ok(addedModel(restarted), "the last accepted override holds across a restart")
    const afterStart = await toldWhen(namespace, 3, abort)
    assert.equal(
      afterStart[2],
      "catalog_start catalog.change_refused gateway_start",
      "what Nessa finds at its start is told too",
    )
    assert.doesNotMatch(runsLog(namespace), /approvalModes/)
  },
)
