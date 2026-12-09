import assert from "node:assert/strict"
import {
  CELL_TENANCY_RECORD,
  cellHostOf,
  gateway,
  story,
  type CellTenancyRow,
} from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-021",
    scenario: "cell-tenancy-and-routing",
    needs: ["world.cells", "records.read"],
    world: { gateway: gateway.cells({ deployments: ["alpha", "beta"] }) },
  },
  async ({ world }) => {
    const health = await world.records.last<{ status: number }>("gateway.health")
    assert.equal(health?.value.status, 200)

    const put = await world.server.run([
      "cell",
      "tenancy",
      "put",
      "alpha",
      "--organization",
      "org_alpha",
      "--state",
      "active",
      "--placement-epoch",
      "1",
    ])
    assert.equal(put.status, 0, `cell tenancy put failed: ${put.stderr}`)

    const rows = await world.records.read<CellTenancyRow>(CELL_TENANCY_RECORD)
    const alpha = rows.find((row) => row.value.deployment === "alpha")
    assert.ok(alpha, "cell tenancy table lists alpha")
    assert.equal(alpha.value.state, "active")
    assert.equal(alpha.value.placementEpoch, 1)

    const routed = await fetch(`${world.gateway?.url}/health`, {
      headers: { host: cellHostOf("alpha") },
    })
    assert.equal(routed.status, 200)
  },
)
