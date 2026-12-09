import assert from "node:assert/strict"
import { request } from "node:http"
import {
  CELL_TENANCY_RECORD,
  cellHostOf,
  gateway,
  story,
  type CellTenancyRow,
} from "../../src/index.ts"

function cellRequest(
  baseUrl: string,
  path: string,
  host: string,
): Promise<{ readonly status: number; readonly body: string }> {
  const target = new URL(path, baseUrl)
  return new Promise((resolve, reject) => {
    const req = request(
      {
        host: target.hostname,
        port: Number(target.port),
        path: target.pathname,
        method: "GET",
        agent: false,
        headers: { host, connection: "close" },
      },
      (res) => {
        let body = ""
        res.setEncoding("utf8")
        res.on("data", (chunk: string) => {
          body += chunk
        })
        res.on("end", () => resolve({ status: res.statusCode ?? 0, body }))
      },
    )
    req.on("error", reject)
    req.end()
  })
}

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
      "serving",
      "--placement-epoch",
      "1",
    ])
    assert.equal(put.status, 0, `cell tenancy put failed: ${put.stderr}`)

    const rows = await world.records.read<CellTenancyRow>(CELL_TENANCY_RECORD)
    const alpha = rows.find((row) => row.value.deployment === "alpha")
    assert.ok(alpha, "cell tenancy table lists alpha")
    assert.equal(alpha.value.state, "serving")
    assert.equal(alpha.value.placementEpoch, 1)

    const baseUrl = world.gateway?.url ?? ""
    const routed = await cellRequest(baseUrl, "/health", cellHostOf("alpha"))
    assert.equal(routed.status, 200)

    const unrouted = await cellRequest(baseUrl, "/health", cellHostOf("beta"))
    assert.notEqual(unrouted.status, 200)
  },
)
