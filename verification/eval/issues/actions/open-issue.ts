import type { Action } from "../../src/api.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { CLOSED } from "../invariants/cards.ts"
import { acknowledge } from "../records/acknowledged.ts"

const PROJECTS = ["default"]

export const openIssue: Action = {
  name: "open-issue",
  async run(context, random) {
    await asOwner(context.people, async (client) => {
      const open = (await everyIssue(client)).filter((card) => !CLOSED.has(card.status))
      const parent =
        open.length > 0 && random.next() < 0.6 ? random.pick(open) : undefined
      const opening = client.issues
        .create({
          projectId: parent?.projectId ?? random.pick(PROJECTS),
          title: `Opened ${random.int(1_000_000)}`,
          ...(parent === undefined ? {} : { parentIssueId: parent.issueId }),
        })
        .then(({ issue }) => issue)
      const refused = await refusal(opening)
      if (refused === undefined) acknowledge(context, await opening)
      else if (refused.code !== "issue_parent_too_deep")
        throw new Error(`opening an issue was refused ${refused.code}`)
    })
  },
}
