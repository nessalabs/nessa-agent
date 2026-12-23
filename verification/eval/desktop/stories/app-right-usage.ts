import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { PersonClient } from "../../src/api.ts"
import { story } from "../../src/index.ts"
import { appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

const DAY_MS = 86_400_000
const MONTHLY_MICROS = 5_000_000

export default story(
  {
    rule: "APPRIGHT-007",
    scenario: "usage-read-changes-nothing",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const day = (at: number) => new Date(at).toISOString().slice(0, 10)
    const now = world.clock.wallNow()
    const window = {
      from: day(now),
      to: day(now + DAY_MS),
      by: "organization" as const,
    }
    const set = async (by: PersonClient) =>
      by.calls.account.setBudget(
        {
          revision: (await by.calls.account.listBudgets()).revision,
          scope: { kind: "organization" },
          period: "month",
          limitMicros: MONTHLY_MICROS,
        },
        { requestId: randomUUID() },
      )
    const { app: none } = await installedApp(world, owner, "none", ["chats.read"])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "usage.read.everywhere",
    ])
    const { app: writer } = await installedApp(world, owner, "writer", [
      "usage.change.everywhere",
    ])
    try {
      assert.equal(await refusal(none.calls.account.getUsageSummary(window)), "forbidden")
      assert.deepEqual(
        (await reader.calls.account.getUsageSummary(window)).total,
        (await owner.calls.account.getUsageSummary(window)).total,
        "a plugin reads what the person reads",
      )
      const before = await reader.calls.account.listBudgets()
      assert.equal(await refusal(set(reader)), "forbidden")
      assert.deepEqual((await owner.calls.account.listBudgets()).limits, before.limits)

      await set(writer)
      const kept = (await owner.calls.account.listBudgets()).limits
      assert.equal(kept.length, 1)
      assert.equal(kept[0]?.limitMicros, MONTHLY_MICROS)
      assert.match(
        kept[0]?.setBy ?? "",
        /^app:/,
        "the limit names the plugin that set it",
      )
    } finally {
      none.close()
      reader.close()
      writer.close()
    }
  },
)
