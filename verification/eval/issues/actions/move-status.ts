import type { Action } from "../../src/api.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { acknowledge } from "../records/acknowledged.ts"

type Move = "close" | "cancel" | "reopen" | "park" | "unpark"

const MOVES: Readonly<Record<string, readonly Move[]>> = {
  todo: ["close", "cancel", "park"],
  backlog: ["close", "cancel", "unpark"],
  working: ["close", "cancel"],
  review: ["close", "cancel"],
  done: ["reopen"],
  canceled: ["reopen"],
}

export const moveStatus: Action = {
  name: "move-status",
  async run(context, random) {
    await asOwner(context.people, async (client) => {
      const all = await everyIssue(client)
      if (all.length === 0) return
      const card = random.pick(all)
      const stale = random.next() < 0.2
      const moving = client.issues
        .setStatus({
          issueId: card.issueId,
          ifRevision: stale ? card.revision + 1 : card.revision,
          action: random.pick(
            Object.hasOwn(MOVES, card.status) ? MOVES[card.status] : ["close"],
          ),
        })
        .then(({ issue }) => issue)
      const refused = await refusal(moving)
      if (refused === undefined) acknowledge(context, await moving)
      const expected = stale ? "revision_moved" : undefined
      if (refused?.code !== expected)
        throw new Error(
          `moving #${card.number} (${card.status}, ${stale ? "stale" : "current"}) answered ${refused?.code ?? "taken"}`,
        )
    })
  },
}
