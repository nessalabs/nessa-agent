import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { startTenantCell, type CellResponse } from "../tenant-cell.ts"

const epochOf = (answer: CellResponse) => answer.headers["nessa-placement-epoch"]

export default story(
  {
    rule: "CELLCHILD-003",
    scenario: "org-suspend-resume-and-retire",
    needs: ["world.local"],
  },
  async ({ abort }) => {
    const cell = await startTenantCell({ deployments: ["acme", "bolt"], abort })
    try {
      assert.equal((await cell.put("acme", "serving", 2)).status, 0)
      assert.equal((await cell.put("bolt", "serving", 3)).status, 0)
      for (const org of ["acme", "bolt"]) {
        assert.equal(
          (await cell.send(org, "/health")).status,
          200,
          `${org} did not start\n${cell.log()}`,
        )
      }
      const before = await cell.gateways()

      assert.equal((await cell.put("acme", "suspended", 4)).status, 0)
      await waitFor(
        async () => (await cell.gateways()).length === 1,
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "suspended organization's gateway to stop",
      )
      const [left] = await cell.gateways()
      assert.ok(
        left !== undefined && before.includes(left),
        "suspending one organization did not restart the other",
      )

      const suspended = await cell.send("acme", "/health")
      assert.equal(suspended.status, 421)
      assert.equal(epochOf(suspended), "4")
      assert.equal((await cell.send("bolt", "/health")).status, 200)

      assert.equal((await cell.put("acme", "serving", 4)).status, 0)
      assert.equal(
        (await cell.send("acme", "/health")).status,
        200,
        `resumed organization did not start again\n${cell.log()}`,
      )
      assert.equal(
        (await cell.login("acme", "acme")).status,
        204,
        "resumed organization kept its credentials",
      )
      const resumed = await cell.gateways()
      assert.equal(resumed.length, 2)
      assert.equal(
        resumed.some((pid) => pid !== left && before.includes(pid)),
        false,
        `resumed organization got a fresh process: ${before} then ${resumed}`,
      )

      assert.equal((await cell.put("acme", "gone", 5)).status, 0)
      await waitFor(
        async () => (await cell.gateways()).length === 1,
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "retired organization's gateway to stop",
      )

      const again = await cell.put("acme", "serving", 6)
      assert.notEqual(again.status, 0, "retired organization refused serving")
      assert.match(again.text, /terminal/)

      const retired = await cell.send("acme", "/health")
      assert.equal(retired.status, 421)
      assert.equal(epochOf(retired), "5")

      const remaining = await cell.gateways()
      assert.deepEqual(
        remaining,
        [left],
        "retiring one organization did not disturb the other's gateway",
      )

      const { stopped, left: alive } = await cell.shutdown(90_000)
      assert.equal(stopped, true, "the cell stopped on SIGTERM")
      assert.deepEqual(alive, [], `gateway processes outlived the cell: ${alive}`)
    } finally {
      await cell.close()
    }
  },
)
