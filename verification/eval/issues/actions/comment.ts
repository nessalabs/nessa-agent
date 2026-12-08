import type { Action } from "../../src/api.ts"
import { asOwner, endpoint, everyIssue } from "../client.ts"

export const comment: Action = {
  name: "comment",
  async run({ world }, random) {
    await asOwner(endpoint(world), async (client) => {
      const all = await everyIssue(client)
      if (all.length === 0) return
      const issue = random.pick(all)
      const size = random.pick([16, 600, 9000])
      await client.issues.comment({ issue: issue.issueId, body: "c".repeat(size) })
    })
  },
}
