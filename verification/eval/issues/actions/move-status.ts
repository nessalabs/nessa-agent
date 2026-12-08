import type { Action } from "../../src/api.ts"
import { asOwner, endpoint, everyIssue, refusal } from "../client.ts"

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
  async run({ world }, random) {
    await asOwner(endpoint(world), async (client) => {
      const all = await everyIssue(client)
      if (all.length === 0) return
      const card = random.pick(all)
      const stale = random.next() < 0.2
      const refused = await refusal(
        client.issues.setStatus({
          issue: card.issueId,
          version: stale ? card.version + 1 : card.version,
          action: random.pick(MOVES[card.status] ?? ["close"]),
        }),
      )
      const expected = stale ? "issue_stale" : undefined
      if (refused?.code !== expected)
        throw new Error(
          `moving #${card.number} (${card.status}, ${stale ? "stale" : "current"}) answered ${refused?.code ?? "taken"}`,
        )
    })
  },
}
