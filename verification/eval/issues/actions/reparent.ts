import type { Action } from "../../src/api.ts"
import { asOwner, endpoint, everyIssue, refusal } from "../client.ts"

const TREE_REFUSALS = new Set([
  "issue_parent_cycle",
  "issue_parent_too_deep",
  "issue_own_parent",
  "issue_unchanged",
])

export const reparent: Action = {
  name: "reparent",
  async run({ world }, random) {
    await asOwner(endpoint(world), async (client) => {
      const all = await everyIssue(client)
      if (all.length < 2) return
      const card = random.pick(all)
      const parent = random.next() < 0.25 ? null : random.pick(all).issueId
      const refused = await refusal(
        client.issues.update({ issue: card.issueId, version: card.version, parent }),
      )
      if (refused !== undefined && !TREE_REFUSALS.has(refused.code))
        throw new Error(
          `moving #${card.number} under another issue answered ${refused.code}`,
        )
    })
  },
}
