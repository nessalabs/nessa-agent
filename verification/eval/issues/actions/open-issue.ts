import type { Action } from "../../src/api.ts"
import { asOwner, endpoint, everyIssue, refusal } from "../client.ts"
import { CLOSED } from "../invariants/cards.ts"

const PROJECTS = ["default"]

export const openIssue: Action = {
  name: "open-issue",
  async run({ world }, random) {
    await asOwner(endpoint(world), async (client) => {
      const open = (await everyIssue(client)).filter((card) => !CLOSED.has(card.status))
      const parent =
        open.length > 0 && random.next() < 0.6 ? random.pick(open) : undefined
      const opened = await refusal(
        client.issues.create({
          projectId: parent?.projectId ?? random.pick(PROJECTS),
          title: `Opened ${random.int(1_000_000)}`,
          ...(parent === undefined ? {} : { parent: parent.issueId }),
        }),
      )
      if (opened !== undefined && opened.code !== "issue_parent_too_deep")
        throw new Error(`opening an issue was refused ${opened.code}`)
    })
  },
}
