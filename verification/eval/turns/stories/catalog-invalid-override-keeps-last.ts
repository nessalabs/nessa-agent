import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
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
    const log = readFileSync(join(namespace, "logs", "runs.log"), "utf8")
    const told = log
      .trimEnd()
      .split("\n")
      .map((line) => JSON.parse(line) as Line)
      .filter(({ details }) => details?.cause === "override_file_changed")
    assert.deepEqual(
      told.map(({ by, event }) => [by, event]),
      [
        ["catalog_check", "catalog.change_accepted"],
        ["catalog_check", "catalog.change_refused"],
      ],
    )
    assert.doesNotMatch(log, /approvalModes/)

    await world.server.restart()
    const restarted = await (await people.owner.connect({ app: true })).agents.list()
    assert.equal(restarted.catalog.overrideState, "invalid")
    assert.ok(addedModel(restarted), "the last accepted override holds across a restart")
  },
)
