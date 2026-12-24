import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { renameSync, writeFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { withModelProvider } from "../fake-model-probe.ts"

const DAY_MS = 86_400_000
const RECONCILE_TIMEOUT_MS = 30_000
const dayOf = (at: number) => new Date(at).toISOString().slice(0, 10)

export default story(
  {
    rule: "USESUM-005",
    scenario: "unattributed-cost-and-the-day-reconciled-through",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed, abort }) => {
    await withModelProvider(world, async (provider) => {
      const admin = await people.owner.client()
      const tag = `reconcile-${seed}-${randomUUID()}`
      const now = world.clock.wallNow()
      const yesterday = dayOf(now - DAY_MS)
      const today = dayOf(now)
      const range = { from: yesterday, to: today, by: "organization" as const }
      const scope = `wrkspc-${tag}`

      const writeAccounts = (accounts: readonly Record<string, unknown>[]) => {
        const next = `${provider.reportAccountsPath}.${randomUUID()}`
        writeFileSync(
          next,
          `${JSON.stringify({ everyMs: 300, finalAfterMs: 0, accounts })}\n`,
          { mode: 0o600 },
        )
        renameSync(next, provider.reportAccountsPath)
      }

      try {
        const before = await admin.calls.account.getUsageSummary(range)
        assert.ok(
          Number.isSafeInteger(before.unattributedMicros),
          "usage.summary by organization carries integer unattributedMicros",
        )

        provider.reportCosts("anthropic", scope, { [yesterday]: "12345.5" })
        writeAccounts([
          {
            payerKind: "team",
            payerGroup: `grp-${tag}`,
            provider: "anthropic",
            adminKey: provider.key(`${tag}-report`),
            scope,
          },
        ])

        const expected = (before.unattributedMicros ?? 0) + 123_455_000
        const after = await waitFor(
          () => admin.calls.account.getUsageSummary(range),
          (found) => (found.unattributedMicros ?? 0) >= expected,
          AbortSignal.any([abort, AbortSignal.timeout(RECONCILE_TIMEOUT_MS)]),
          "reconciliation job to record provider unattributed cost",
        )
        assert.equal(after.unattributedMicros, expected)
        assert.ok(
          after.reconciledThrough === yesterday ||
            after.reconciledThrough === dayOf(world.clock.wallNow() - DAY_MS),
          `reconciledThrough names ${yesterday}, got ${after.reconciledThrough}`,
        )
        assert.equal(
          after.total.costMicros,
          before.total.costMicros,
          "unattributed cost is not added to ledger cost total",
        )

        const settled = await admin.calls.account.getUsageSummary(range)
        assert.equal(settled.unattributedMicros, after.unattributedMicros)

        const byTeam = await admin.calls.account.getUsageSummary({ ...range, by: "team" })
        assert.equal(
          byTeam.unattributedMicros,
          settled.unattributedMicros,
          "unattributed cost agrees between groupings of one window",
        )

        writeAccounts([])
        const removed = await admin.calls.account.getUsageSummary(range)
        assert.equal(
          removed.reconciledThrough,
          null,
          "with no report account left, reconciledThrough is null",
        )
        assert.equal(
          removed.unattributedMicros,
          settled.unattributedMicros,
          "removing the report account keeps written unattributed cost",
        )
      } finally {
        writeAccounts([])
      }
    })
  },
)
