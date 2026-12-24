import type { Action } from "../../src/api.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { acknowledge } from "../records/acknowledged.ts"

const TREE_REFUSALS = new Set([
  "issue_parent_cycle",
  "issue_parent_too_deep",
  "issue_own_parent",
  "issue_unchanged",
])

export const reparent: Action = {
  name: "reparent",
  async run(context, random) {
    await asOwner(context.people, async (client) => {
      const all = await everyIssue(client)
      if (all.length < 2) return
      const card = random.pick(all)
      const parent = random.next() < 0.25 ? null : random.pick(all).issueId
      const moving = client.issues
        .update({
          issueId: card.issueId,
          ifRevision: card.revision,
          parentIssueId: parent,
        })
        .then(({ issue }) => issue)
      const refused = await refusal(moving)
      if (refused === undefined) acknowledge(context, await moving)
      else if (!TREE_REFUSALS.has(refused.code))
        throw new Error(
          `moving #${card.number} under another issue answered ${refused.code}`,
        )
    })
  },
}
