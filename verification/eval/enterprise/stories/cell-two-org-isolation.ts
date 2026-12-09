import assert from "node:assert/strict"
import { story, systemProcesses, waitFor } from "../../src/index.ts"
import { startTenantCell } from "../tenant-cell.ts"

const ORGS = ["acme", "bolt"] as const

export default story(
  {
    rule: "CELLCHILD-004",
    scenario: "two-org-isolation-and-process-replace",
    needs: ["world.local"],
  },
  async ({ abort }) => {
    const cell = await startTenantCell({ deployments: ORGS, abort })
    try {
      for (const [index, org] of ORGS.entries()) {
        const written = await cell.put(org, "serving", index + 2)
        assert.equal(
          written.status,
          0,
          `the row of ${org} was not written: ${written.text}`,
        )
      }
      assert.equal(
        (await cell.gateways()).length,
        0,
        "a gateway process ran before any request asked for its organization",
      )

      const owner: Record<string, number> = {}
      for (const org of ORGS) {
        const health = await cell.send(org, "/health")
        assert.equal(
          health.status,
          200,
          `${org} answered /health with ${health.status}\n${cell.log()}`,
        )
        const pid = (await cell.gateways()).find(
          (candidate) => !Object.values(owner).includes(candidate),
        )
        assert.ok(pid !== undefined, `gateway pid recorded for ${org}`)
        owner[org] = pid
      }
      const started = await cell.gateways()
      assert.equal(
        started.length,
        2,
        `${started.length} gateway processes serve two organizations`,
      )

      const answers: Record<string, number | undefined> = {}
      for (const at of ORGS) {
        for (const holder of ORGS) {
          answers[`${holder}@${at}`] = (await cell.login(at, holder)).status
        }
      }
      for (const org of ORGS) {
        assert.equal(
          answers[`${org}@${org}`],
          204,
          `${org}'s own credential was answered ${answers[`${org}@${org}`]} at its host`,
        )
      }
      assert.equal(answers["acme@bolt"], 401, "acme credential refused 401 at bolt")
      assert.equal(answers["bolt@acme"], 401, "bolt credential refused 401 at acme")

      const unknown = await cell.send("core", "/")
      assert.equal(unknown.status, 421, "unknown host answered 421")
      assert.equal(unknown.headers["nessa-placement-epoch"], "1")

      const victim = owner.acme!
      systemProcesses().signal(victim, "SIGKILL")
      const other = await cell.send("bolt", "/health")
      assert.equal(
        other.status,
        200,
        `killing one gateway disturbed the other: bolt answered ${other.status}`,
      )

      await waitFor(
        async () =>
          cell.send("acme", "/health").then(
            (answer) => answer.status === 200,
            () => false,
          ),
        (ready) => ready,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "killed acme gateway to come back on request",
      )

      await waitFor(
        async () => {
          const now = await cell.gateways()
          return now.length === 2 && !now.includes(victim)
        },
        (replaced) => replaced,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "killed gateway to be replaced by one new process",
      )
      assert.ok(
        (await cell.gateways()).includes(owner.bolt!),
        "the other organization's gateway kept running",
      )

      const { stopped, left } = await cell.shutdown(90_000)
      assert.equal(stopped, true, "the cell stopped on SIGTERM")
      assert.deepEqual(left, [], `gateway processes outlived the cell: ${left}`)
    } finally {
      await cell.close()
    }
  },
)
